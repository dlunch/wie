use alloc::{borrow::Cow, boxed::Box, format, string::String, vec, vec::Vec};
use core::{
    fmt::{self, Debug, Formatter},
    mem::{offset_of, size_of},
    ops::{Deref, DerefMut},
};

use jvm::{ClassDefinition, ClassInstance, Field, JavaValue, Jvm, Method, Result as JvmResult};
use jvm_class_proto::JavaClassProto;
use jvm_types::{ClassAccessFlags, FieldAccessFlags, JavaType, MethodAccessFlags};
use wipi_types::ktf::java::{
    JavaClass as RawJavaClass, JavaClassDescriptor as RawJavaClassDescriptor, JavaFieldDefinition as RawJavaField,
    JavaMethodDefinition as RawJavaMethod,
};

use wie_core_arm::{Allocator, ArmCore};
use wie_jvm_support::native::NativeJavaValueCodec;
use wie_util::{
    read_generic, read_null_terminated_string_bytes, read_null_terminated_table, write_generic, write_null_terminated_string_bytes,
    write_null_terminated_table,
};

use crate::runtime::java::JavaSvcFunctions;

use super::{
    KtfJvmSupport, KtfJvmWord, Result, class_instance::JavaClassInstance, field::JavaField, method::JavaMethod, name::JavaFullName,
    value::JavaValueCodec, vtable::JavaVtable,
};

#[derive(Clone)]
pub struct JavaClassDefinition {
    pub ptr_raw: u32,
    core: ArmCore,
}

impl JavaClassDefinition {
    pub fn from_raw(ptr_raw: u32, core: &ArmCore) -> Self {
        Self { ptr_raw, core: core.clone() }
    }

    pub async fn new<C, Context>(
        core: &mut ArmCore,
        jvm: &Jvm,
        proto: JavaClassProto<C>,
        context: Context,
        java_functions: JavaSvcFunctions,
    ) -> Result<Self>
    where
        C: ?Sized + 'static + Send,
        Context: Deref<Target = C> + DerefMut + Clone + 'static + Sync + Send,
    {
        let parent_class = if let Some(x) = proto.parent_class {
            let class = jvm.resolve_class(x).await.unwrap().definition;
            let class = class.as_any().downcast_ref::<JavaClassDefinition>().unwrap().clone();

            Some(class)
        } else {
            None
        };

        let mut interfaces = Vec::with_capacity(proto.interfaces.len());
        for name in proto.interfaces {
            let class = jvm.resolve_class(name).await.unwrap().definition;
            let class = class.as_any().downcast_ref::<JavaClassDefinition>().unwrap();

            interfaces.push(class.ptr_raw);
        }
        let ptr_interfaces = if interfaces.is_empty() {
            0
        } else {
            let ptr_interfaces = Allocator::alloc(core, ((interfaces.len() + 1) * size_of::<u32>()) as u32)?;
            write_null_terminated_table(core, ptr_interfaces, &interfaces)?;
            ptr_interfaces
        };

        let field_offset_base: u32 = if let Some(x) = &parent_class { x.field_size()? as _ } else { 0 };

        let ptr_raw = KtfJvmSupport::alloc_class(core)?;

        let mut methods = Vec::new();
        for method in proto.methods.into_iter() {
            let method = JavaMethod::new(core, jvm, ptr_raw, proto.name, method, context.clone(), java_functions.clone())?;

            methods.push(method.ptr_raw);
        }
        let ptr_methods = Allocator::alloc(core, ((methods.len() + 1) * size_of::<u32>()) as _)?;
        write_null_terminated_table(core, ptr_methods, &methods)?;

        let mut fields = Vec::new();
        let mut field_offset = field_offset_base;
        for field in proto.fields.into_iter() {
            let offset_or_value = if field.access_flags.contains(FieldAccessFlags::STATIC) {
                0
            } else {
                let field_size = if field.descriptor == "J" || field.descriptor == "D" { 8 } else { 4 };

                field_offset += field_size;

                field_offset - field_size
            };

            let field = JavaField::new(core, ptr_raw, field, offset_or_value)?;

            fields.push(field.ptr_raw);
        }
        let ptr_fields = Allocator::alloc(core, ((fields.len() + 1) * size_of::<u32>()) as _)?;
        write_null_terminated_table(core, ptr_fields, &fields)?;

        let ptr_name = Allocator::alloc(core, (proto.name.len() + 1) as u32)?;
        write_null_terminated_string_bytes(core, ptr_name, proto.name.as_bytes())?;

        let ptr_descriptor = Allocator::alloc(core, size_of::<RawJavaClassDescriptor>() as u32)?;
        write_generic(
            core,
            ptr_descriptor,
            RawJavaClassDescriptor {
                ptr_name,
                unk1: 0,
                ptr_parent_class: parent_class.map(|x| x.ptr_raw).unwrap_or(0),
                ptr_methods,
                ptr_interfaces,
                ptr_fields_or_element_type: ptr_fields,
                method_count: methods.len() as u16,
                fields_size: field_offset as u16,
                access_flag: proto.access_flags.bits(),
                interface_count: interfaces.len() as u16,
                unk7: 0,
                unk8: 0,
            },
        )?;

        write_generic(
            core,
            ptr_raw,
            RawJavaClass {
                ptr_next: ptr_raw + 4,
                unk1: 0,
                ptr_descriptor,
                ptr_vtable: 0,
                vtable_count: 0,
                unk_flag: 0,
            },
        )?;

        let result = Self::from_raw(ptr_raw, core);
        result.build_vtable(core)?;

        tracing::trace!("Wrote definition {} at {ptr_raw:#x}", proto.name);

        Ok(result)
    }

    pub fn build_vtable(&self, core: &mut ArmCore) -> Result<()> {
        let vtable = JavaVtable::new(core, self)?;
        write_generic(core, self.ptr_raw + offset_of!(RawJavaClass, ptr_vtable) as u32, vtable.ptr_raw)?;
        write_generic(core, self.ptr_raw + offset_of!(RawJavaClass, vtable_count) as u32, vtable.len()? as u16)
    }

    pub fn read_class_hierarchy(&self) -> Result<Vec<JavaClassDefinition>> {
        let mut result = vec![];

        let mut current_class = self.ptr_raw;
        loop {
            result.push(JavaClassDefinition::from_raw(current_class, &self.core));

            let raw: RawJavaClass = read_generic(&self.core, current_class)?;
            let descriptor: RawJavaClassDescriptor = read_generic(&self.core, raw.ptr_descriptor)?;

            if descriptor.ptr_parent_class != 0 {
                current_class = descriptor.ptr_parent_class;
            } else {
                break;
            }
        }

        Ok(result)
    }

    pub fn ptr_vtable(&self) -> Result<u32> {
        let raw: RawJavaClass = read_generic(&self.core, self.ptr_raw)?;

        Ok(raw.ptr_vtable)
    }

    pub fn field_size(&self) -> Result<usize> {
        let raw: RawJavaClass = read_generic(&self.core, self.ptr_raw)?;
        let descriptor: RawJavaClassDescriptor = read_generic(&self.core, raw.ptr_descriptor)?;

        Ok(descriptor.fields_size as _)
    }

    pub fn methods(&self) -> Result<impl Iterator<Item = JavaMethod> + '_> {
        let raw: RawJavaClass = read_generic(&self.core, self.ptr_raw)?;
        let descriptor: RawJavaClassDescriptor = read_generic(&self.core, raw.ptr_descriptor)?;

        let ptr_methods = if descriptor.ptr_methods == 0 {
            Vec::new()
        } else {
            read_null_terminated_table(&self.core, descriptor.ptr_methods)?
        };

        Ok(ptr_methods
            .into_iter()
            .map(|ptr| JavaMethod::from_raw(ptr, &self.core))
            .filter(|method| method.ptr_class() == self.ptr_raw))
    }

    pub fn fields(&self) -> Result<impl Iterator<Item = JavaField> + '_> {
        let raw: RawJavaClass = read_generic(&self.core, self.ptr_raw)?;
        let descriptor: RawJavaClassDescriptor = read_generic(&self.core, raw.ptr_descriptor)?;

        let ptr_fields = if descriptor.ptr_fields_or_element_type == 0 || read_generic::<u8, _>(&self.core, descriptor.ptr_name)? == b'[' {
            Vec::new()
        } else {
            read_null_terminated_table(&self.core, descriptor.ptr_fields_or_element_type)?
        };

        Ok(ptr_fields.into_iter().map(|ptr| JavaField::from_raw(ptr, &self.core)))
    }

    pub fn name(&self) -> Result<String> {
        let raw: RawJavaClass = read_generic(&self.core, self.ptr_raw)?;
        let descriptor: RawJavaClassDescriptor = read_generic(&self.core, raw.ptr_descriptor)?;

        let bytes = read_null_terminated_string_bytes(&self.core, descriptor.ptr_name)?;

        Ok(String::from_utf8(bytes).unwrap())
    }

    pub fn is_array(&self) -> Result<bool> {
        let raw: RawJavaClass = read_generic(&self.core, self.ptr_raw)?;
        let descriptor: RawJavaClassDescriptor = read_generic(&self.core, raw.ptr_descriptor)?;

        Ok(read_generic::<u8, _>(&self.core, descriptor.ptr_name)? == b'[')
    }

    pub fn parent_class(&self) -> Result<Option<JavaClassDefinition>> {
        let raw: RawJavaClass = read_generic(&self.core, self.ptr_raw)?;
        let descriptor: RawJavaClassDescriptor = read_generic(&self.core, raw.ptr_descriptor)?;

        if descriptor.ptr_parent_class != 0 {
            Ok(Some(JavaClassDefinition::from_raw(descriptor.ptr_parent_class, &self.core)))
        } else {
            Ok(None)
        }
    }

    pub fn method(&self, name: &str, descriptor: &str, is_static: bool) -> Result<Option<JavaMethod>> {
        let raw: RawJavaClass = read_generic(&self.core, self.ptr_raw)?;
        let class: RawJavaClassDescriptor = read_generic(&self.core, raw.ptr_descriptor)?;
        let mut cursor = class.ptr_methods;
        while cursor != 0 {
            let ptr_method: u32 = read_generic(&self.core, cursor)?;
            if ptr_method == 0 {
                break;
            }
            let raw: RawJavaMethod = read_generic(&self.core, ptr_method)?;
            if raw.ptr_class == self.ptr_raw
                && MethodAccessFlags::from_bits_truncate(raw.access_flags).contains(MethodAccessFlags::STATIC) == is_static
                && JavaFullName::matches(&self.core, raw.ptr_name, name, descriptor)?
            {
                return Ok(Some(JavaMethod::from_raw(ptr_method, &self.core)));
            }
            cursor += 4;
        }

        Ok(None)
    }

    pub fn field(&self, name: &str, descriptor: &str, is_static: bool) -> Result<Option<JavaField>> {
        let raw: RawJavaClass = read_generic(&self.core, self.ptr_raw)?;
        let class: RawJavaClassDescriptor = read_generic(&self.core, raw.ptr_descriptor)?;
        let mut cursor = class.ptr_fields_or_element_type;
        if cursor == 0 || read_generic::<u8, _>(&self.core, class.ptr_name)? == b'[' {
            return Ok(None);
        }
        loop {
            let ptr_field: u32 = read_generic(&self.core, cursor)?;
            if ptr_field == 0 {
                break;
            }
            let raw: RawJavaField = read_generic(&self.core, ptr_field)?;
            if FieldAccessFlags::from_bits_truncate(raw.access_flags as _).contains(FieldAccessFlags::STATIC) == is_static
                && JavaFullName::matches(&self.core, raw.ptr_name, name, descriptor)?
            {
                return Ok(Some(JavaField::from_raw(ptr_field, &self.core)));
            }
            cursor += 4;
        }

        Ok(None)
    }
}

#[async_trait::async_trait]
impl ClassDefinition for JavaClassDefinition {
    fn name(&self) -> Cow<'_, str> {
        self.name().unwrap().into()
    }

    fn super_class_name(&self) -> Option<String> {
        self.parent_class().unwrap().map(|x| x.name().unwrap())
    }

    fn access_flags(&self) -> ClassAccessFlags {
        let raw: RawJavaClass = read_generic(&self.core, self.ptr_raw).unwrap();
        let descriptor: RawJavaClassDescriptor = read_generic(&self.core, raw.ptr_descriptor).unwrap();

        ClassAccessFlags::from_bits_truncate(descriptor.access_flag)
    }

    async fn instantiate(&self, jvm: &Jvm) -> JvmResult<Box<dyn ClassInstance>> {
        match JavaClassInstance::new(&mut self.core.clone(), self) {
            Ok(instance) => Ok(Box::new(instance)),
            Err(e) => Err(jvm.exception("net/wie/WieError", &format!("Failed to instantiate class: {e}")).await),
        }
    }

    fn interface_names(&self) -> Vec<String> {
        let raw: RawJavaClass = read_generic(&self.core, self.ptr_raw).unwrap();
        let descriptor: RawJavaClassDescriptor = read_generic(&self.core, raw.ptr_descriptor).unwrap();

        (0..descriptor.interface_count)
            .map(|index| read_generic(&self.core, descriptor.ptr_interfaces + u32::from(index) * size_of::<u32>() as u32).unwrap())
            .map(|ptr_class| JavaClassDefinition::from_raw(ptr_class, &self.core).name().unwrap())
            .collect()
    }

    async fn prepare(&self, jvm: &Jvm) -> JvmResult<()> {
        match JavaVtable::resolve_overrides(&mut self.core.clone(), self) {
            Ok(()) => Ok(()),
            Err(e) => Err(jvm.exception("net/wie/WieError", &format!("Failed to prepare class: {e}")).await),
        }
    }

    fn method(&self, name: &str, descriptor: &str, is_static: bool) -> Option<Box<dyn Method>> {
        self.method(name, descriptor, is_static).unwrap().map(|x| Box::new(x) as _)
    }

    fn field(&self, name: &str, descriptor: &str, is_static: bool) -> Option<Box<dyn Field>> {
        self.field(name, descriptor, is_static).unwrap().map(|x| Box::new(x) as _)
    }

    fn fields(&self) -> Vec<Box<dyn Field>> {
        self.fields().unwrap().map(|x| Box::new(x) as _).collect()
    }

    fn get_static_field(&self, field: &dyn Field) -> JvmResult<JavaValue> {
        let field = field.as_any().downcast_ref::<JavaField>().unwrap();
        let address = field.static_address().unwrap();
        let codec = JavaValueCodec::new(&self.core);

        let r#type = JavaType::parse(field.name().unwrap().descriptor());
        if matches!(r#type, JavaType::Long | JavaType::Double) {
            let [value, value_high]: [KtfJvmWord; 2] = read_generic(&self.core, address).unwrap();

            Ok(codec.decode_wide(value, value_high, &r#type))
        } else {
            let value: KtfJvmWord = read_generic(&self.core, address).unwrap();

            Ok(codec.decode_word(value, &r#type))
        }
    }

    fn put_static_field(&mut self, field: &dyn Field, value: JavaValue) -> JvmResult<()> {
        let field = field.as_any().downcast_ref::<JavaField>().unwrap();
        let address = field.static_address().unwrap();
        let codec = JavaValueCodec::new(&self.core);

        if matches!(value, JavaValue::Long(_) | JavaValue::Double(_)) {
            let (value, value_high) = codec.encode_wide(&value);

            write_generic(&mut self.core, address, [value, value_high]).unwrap();
        } else {
            write_generic(&mut self.core, address, codec.encode_word(&value)).unwrap();
        }

        Ok(())
    }
}

impl Debug for JavaClassDefinition {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("JavaMethod").field("ptr_raw", &self.ptr_raw).finish()
    }
}
