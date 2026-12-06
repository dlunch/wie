use alloc::{sync::Arc, vec, vec::Vec};
use core::{
    fmt::{self, Debug, Formatter},
    hash::{Hash, Hasher},
    iter,
    mem::size_of,
};

use jvm::{ClassDefinition, ClassInstance, Field, JavaValue, Result as JvmResult};
use jvm_types::{FieldAccessFlags, JavaType};
use wipi_types::ktf::java::{JavaClassInstance as RawJavaClassInstance, JavaFieldDefinition as RawJavaField};

use wie_core_arm::{Allocator, ArmCore};
use wie_jvm_support::native::NativeJavaValueCodec;
use wie_util::{ByteRead, ByteWrite, read_generic, write_generic};

use crate::runtime::java::jvm_support::{KtfJvmSupportContext, SUPPORT_CONTEXT_BASE};

use super::{KtfJvmWord, Result, class_definition::JavaClassDefinition, field::JavaField, value::JavaValueCodec};

pub struct JavaClassInstance {
    pub ptr_raw: u32,
    core: ArmCore,
}

impl JavaClassInstance {
    pub fn from_raw(ptr_raw: u32, core: &ArmCore) -> Self {
        Self { ptr_raw, core: core.clone() }
    }

    pub fn new(core: &mut ArmCore, class: &JavaClassDefinition) -> Result<Self> {
        let field_size = class.field_size()?;

        let instance = Self::instantiate(core, class, field_size)?;

        tracing::trace!("Instantiated {} at {:#x}", class.name()?, instance.ptr_raw);

        Ok(instance)
    }

    pub fn destroy(&self, field_size: KtfJvmWord) -> Result<()> {
        let mut core = self.core.clone();
        let raw = self.read_raw()?;

        tracing::trace!("Destroying instance at {:#x}", self.ptr_raw);

        Allocator::free(&mut core, raw.ptr_fields, (field_size + 4) as _)?;
        Allocator::free(&mut core, self.ptr_raw, size_of::<RawJavaClassInstance>() as _)?;

        Ok(())
    }

    pub fn class(&self) -> Result<JavaClassDefinition> {
        let raw = self.read_raw()?;

        Ok(JavaClassDefinition::from_raw(raw.ptr_class, &self.core))
    }

    pub(super) fn field_address(&self, offset: u32) -> Result<u32> {
        let raw = self.read_raw()?;

        Ok(raw.ptr_fields + offset + 4)
    }

    pub(super) fn instantiate(core: &mut ArmCore, class: &JavaClassDefinition, field_size: usize) -> Result<Self> {
        let ptr_raw = Allocator::alloc(core, size_of::<RawJavaClassInstance>() as _)?;
        let ptr_fields = Allocator::alloc(core, (field_size + 4) as _)?;

        let zero = iter::repeat_n(0, (field_size + 4) as _).collect::<Vec<_>>();
        core.write_bytes(ptr_fields, &zero)?;

        let support: KtfJvmSupportContext = read_generic(core, SUPPORT_CONTEXT_BASE)?;

        write_generic(
            core,
            ptr_raw,
            RawJavaClassInstance {
                ptr_fields,
                ptr_class: class.ptr_raw,
            },
        )?;
        // AOT code locates the class at the class base plus this header shifted right by 5.
        write_generic(core, ptr_fields, class.ptr_raw.wrapping_sub(support.ptr_class_base) << 5)?;

        tracing::trace!("Instantiate {} at {ptr_raw:#x}", class.name()?);

        Ok(Self::from_raw(ptr_raw, core))
    }

    fn read_raw(&self) -> Result<RawJavaClassInstance> {
        let instance: RawJavaClassInstance = read_generic(&self.core, self.ptr_raw as _)?;

        Ok(instance)
    }
}

#[async_trait::async_trait]
impl ClassInstance for JavaClassInstance {
    fn destroy(&self) {
        let field_size = self.class().unwrap().field_size().unwrap();

        self.destroy(field_size as _).unwrap()
    }

    fn identity(&self) -> usize {
        self.ptr_raw as _
    }

    fn shallow_clone(&self) -> JvmResult<Arc<dyn ClassInstance>> {
        let mut core = self.core.clone();
        let class = self.class().unwrap();
        let field_size = class.field_size().unwrap();

        let instance = Self::instantiate(&mut core, &class, field_size).unwrap();

        let mut fields = vec![0; field_size];
        core.read_bytes(self.field_address(0).unwrap(), &mut fields).unwrap();
        core.write_bytes(instance.field_address(0).unwrap(), &fields).unwrap();

        Ok(Arc::new(instance))
    }

    fn class_definition(&self) -> Arc<dyn ClassDefinition> {
        Arc::new(self.class().unwrap())
    }

    fn equals(&self, other: &dyn ClassInstance) -> JvmResult<bool> {
        let other = other.as_any().downcast_ref::<JavaClassInstance>();
        if other.is_none() {
            return Ok(false);
        }

        Ok(self.ptr_raw == other.unwrap().ptr_raw)
    }

    fn get_field(&self, field: &dyn Field) -> JvmResult<JavaValue> {
        let field = field.as_any().downcast_ref::<JavaField>().unwrap();
        let raw: RawJavaField = read_generic(&self.core, field.ptr_raw).unwrap();
        assert!(!FieldAccessFlags::from_bits_truncate(raw.access_flags as _).contains(FieldAccessFlags::STATIC));
        let address = self.field_address(raw.offset_or_value).unwrap();
        let codec = JavaValueCodec::new(&self.core);
        let descriptor: u8 = read_generic(&self.core, raw.ptr_name + 1).unwrap();

        // Reference conversion needs the stored object, not its declared class name.
        if matches!(descriptor, b'L' | b'[') {
            let value: KtfJvmWord = read_generic(&self.core, address).unwrap();
            return Ok(JavaValue::Object((value != 0).then(|| codec.object_from_raw(value))));
        }
        let descriptor = [descriptor];
        let field_type = JavaType::parse(core::str::from_utf8(&descriptor).unwrap());

        if matches!(field_type, JavaType::Long | JavaType::Double) {
            let value: KtfJvmWord = read_generic(&self.core, address).unwrap();
            let value_high: KtfJvmWord = read_generic(&self.core, address + 4).unwrap();

            Ok(codec.decode_wide(value, value_high, &field_type))
        } else {
            let value: KtfJvmWord = read_generic(&self.core, address).unwrap();

            Ok(codec.decode_word(value, &field_type))
        }
    }

    fn put_field(&self, field: &dyn Field, value: JavaValue) -> JvmResult<()> {
        let mut core = self.core.clone();
        let field = field.as_any().downcast_ref::<JavaField>().unwrap();

        assert!(!field.access_flags().contains(FieldAccessFlags::STATIC));

        let offset = field.offset().unwrap();
        let address = self.field_address(offset).unwrap();
        let codec = JavaValueCodec::new(&self.core);

        if matches!(value, JavaValue::Long(_) | JavaValue::Double(_)) {
            let (value, value_high) = codec.encode_wide(&value);

            write_generic(&mut core, address, value).unwrap();
            write_generic(&mut core, address + 4, value_high).unwrap();
        } else {
            write_generic(&mut core, address, codec.encode_word(&value)).unwrap();
        }

        Ok(())
    }
}

impl Debug for JavaClassInstance {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{:#x}", self.ptr_raw)
    }
}

impl Hash for JavaClassInstance {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.ptr_raw.hash(state)
    }
}

#[cfg(test)]
mod tests {
    use alloc::format;

    use super::*;
    use crate::runtime::java::jvm_support::name::JavaFullName;

    #[test]
    fn field_reads_observe_guest_types_offsets_and_values() -> Result<()> {
        let mut core = ArmCore::new(wie_backend::Options::default())?;
        core.map(0x1000, 0x1000)?;
        write_generic(
            &mut core,
            0x1000,
            RawJavaClassInstance {
                ptr_fields: 0x1100,
                ptr_class: 0,
            },
        )?;
        let instance = JavaClassInstance::from_raw(0x1000, &core);
        let field = JavaField::from_raw(0x1200, &core);
        for (index, (descriptor, bits, expected)) in [
            ("Z", 2, JavaValue::Boolean(true)),
            ("B", 0xff, JavaValue::Byte(-1)),
            ("C", 0xac00, JavaValue::Char(0xac00)),
            ("S", 0xffff, JavaValue::Short(-1)),
            ("I", 0xffff_ffff, JavaValue::Int(-1)),
            ("F", u64::from(1.5f32.to_bits()), JavaValue::Float(1.5)),
            ("J", 0x1234_5678_90ab_cdef, JavaValue::Long(0x1234_5678_90ab_cdef)),
            ("D", (-1.5f64).to_bits(), JavaValue::Double(-1.5)),
            ("Ljava/lang/Object;", 0, JavaValue::Object(None)),
            ("[[I", 0, JavaValue::Object(None)),
        ]
        .into_iter()
        .enumerate()
        {
            let offset = index as u32 * 8;
            write_generic(
                &mut core,
                field.ptr_raw,
                RawJavaField {
                    access_flags: 0,
                    ptr_class: 0,
                    ptr_name: 0x1300,
                    offset_or_value: offset,
                },
            )?;
            core.write_bytes(0x1300, &JavaFullName::new(0, "value", descriptor).as_bytes())?;
            write_generic(&mut core, 0x1104 + offset, bits)?;
            let actual = instance.get_field(&field).unwrap();
            assert_eq!(format!("{actual:?}"), format!("{expected:?}"), "{descriptor}");
        }
        Ok(())
    }
}
