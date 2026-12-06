use alloc::{
    borrow::Cow,
    boxed::Box,
    format,
    string::{String, ToString},
    sync::Arc,
};
use core::{
    fmt::{self, Debug, Formatter},
    mem::size_of,
};

use jvm::{ArrayClassDefinition, ClassInstance, Jvm, Result as JvmResult};
use wipi_types::ktf::java::{JavaClass as RawJavaClass, JavaClassDescriptor as RawJavaClassDescriptor};

use wie_core_arm::{Allocator, ArmCore};
use wie_jvm_support::native::array_element_size_from_tag;
use wie_util::{read_generic, write_generic, write_null_terminated_string_bytes};

use super::{KtfJvmSupport, Result, array_class_instance::JavaArrayClassInstance, class_definition::JavaClassDefinition};

pub struct JavaArrayClassDefinition {
    pub class: JavaClassDefinition,
    core: ArmCore,
}

impl JavaArrayClassDefinition {
    pub fn from_raw(ptr_raw: u32, core: &ArmCore) -> Self {
        Self {
            class: JavaClassDefinition::from_raw(ptr_raw, core),
            core: core.clone(),
        }
    }

    pub async fn new(core: &mut ArmCore, jvm: &Jvm, name: &str) -> Result<Self> {
        let java_lang_object = jvm.resolve_class("java/lang/Object").await.unwrap();
        let java_lang_object_raw = KtfJvmSupport::class_definition_raw(&*java_lang_object.definition)?;

        let java_lang_object_class: RawJavaClass = read_generic(core, java_lang_object_raw)?;

        let ptr_raw = KtfJvmSupport::alloc_class(core)?;

        let element_type_name = &name[1..];
        let element_type_raw = if element_type_name.starts_with('L') {
            let class = jvm.resolve_class(&element_type_name[1..element_type_name.len() - 1]).await.unwrap();

            Some(KtfJvmSupport::class_definition_raw(&*class.definition)?)
        } else if element_type_name.starts_with('[') {
            let class = jvm.resolve_class(element_type_name).await.unwrap();

            Some(KtfJvmSupport::class_definition_raw(&*class.definition)?)
        } else {
            None
        };

        let ptr_name = Allocator::alloc(core, (name.len() + 1) as u32)?;
        write_null_terminated_string_bytes(core, ptr_name, name.as_bytes())?;

        let ptr_descriptor = Allocator::alloc(core, size_of::<RawJavaClassDescriptor>() as u32)?;
        write_generic(
            core,
            ptr_descriptor,
            RawJavaClassDescriptor {
                ptr_name,
                unk1: 0,
                ptr_parent_class: java_lang_object_raw,
                ptr_methods: 0,
                ptr_interfaces: 0,
                ptr_fields_or_element_type: element_type_raw.unwrap_or(0),
                method_count: 0,
                fields_size: 0,
                access_flag: 0x21, // ACC_PUBLIC | ACC_SUPER
                interface_count: 0,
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
                ptr_vtable: java_lang_object_class.ptr_vtable,
                vtable_count: java_lang_object_class.vtable_count,
                unk_flag: 8,
            },
        )?;

        let class = JavaArrayClassDefinition::from_raw(ptr_raw, core);

        Ok(class)
    }

    pub fn element_type_descriptor(&self) -> Result<String> {
        let class_name = self.class.name()?;

        Ok(class_name[1..].to_string())
    }

    pub fn element_size(&self) -> Result<usize> {
        let raw: RawJavaClass = read_generic(&self.core, self.class.ptr_raw)?;
        let descriptor: RawJavaClassDescriptor = read_generic(&self.core, raw.ptr_descriptor)?;
        let tag = read_generic(&self.core, descriptor.ptr_name + 1)?;
        Ok(array_element_size_from_tag(tag))
    }
}

#[async_trait::async_trait]
impl ArrayClassDefinition for JavaArrayClassDefinition {
    fn element_type_name(&self) -> Cow<'_, str> {
        let class_name = self.class.name().unwrap();

        Cow::Owned(class_name[1..].into())
    }

    async fn instantiate_array(self: Arc<Self>, jvm: &Jvm, length: usize) -> JvmResult<Arc<dyn ClassInstance>> {
        Ok(Arc::new(match JavaArrayClassInstance::new(&mut self.core.clone(), &self, length) {
            Ok(x) => x,
            Err(x) => {
                return Err(jvm.exception("net/wie/WieError", &format!("Failed to instantiate array: {x}")).await);
            }
        }))
    }
}

impl Debug for JavaArrayClassDefinition {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("JavaArrayClass").field("class", &self.class).finish()
    }
}
