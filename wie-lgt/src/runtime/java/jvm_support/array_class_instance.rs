use alloc::{boxed::Box, sync::Arc, vec, vec::Vec};
use core::{
    fmt::{self, Debug, Formatter},
    hash::{Hash, Hasher},
    mem::size_of,
};

use jvm::{ArrayClassInstance, ClassDefinition, ClassInstance, Field, JavaValue, Result as JvmResult};
use jvm_types::JavaType;

use wie_core_arm::ArmCore;
use wie_jvm_support::native::{decode_array_values, encode_array_values};
use wie_util::{ByteRead, ByteWrite, Result, read_generic, write_generic};

use super::{JavaArrayClassDefinition, JavaClassInstance, LgtJvmWord, value::JavaValueCodec};

// LGT reserves an eight-byte array prefix. Narrow elements start after the
// length word at +0x04, while long and double elements start at +0x08 for
// their required alignment.
const LGT_ARRAY_STORAGE_PREFIX_SIZE: usize = 8;

fn array_storage_size(length: usize, element_size: usize) -> usize {
    LGT_ARRAY_STORAGE_PREFIX_SIZE + length * element_size
}

fn array_data_offset(element_size: usize) -> usize {
    if element_size == size_of::<u64>() {
        LGT_ARRAY_STORAGE_PREFIX_SIZE
    } else {
        size_of::<LgtJvmWord>()
    }
}

pub struct JavaArrayClassInstance {
    pub class_instance: JavaClassInstance,
    core: ArmCore,
}

impl JavaArrayClassInstance {
    pub fn from_raw(ptr_raw: u32, core: &ArmCore) -> Self {
        Self {
            class_instance: JavaClassInstance::from_raw(ptr_raw, core),
            core: core.clone(),
        }
    }

    pub fn new(core: &mut ArmCore, class: &JavaArrayClassDefinition, length: usize) -> Result<Self> {
        let storage_size = array_storage_size(length, class.element_size());
        let class_instance = JavaClassInstance::instantiate(core, &class.class, storage_size)?;
        write_generic(core, class_instance.ptr_fields()?, length as u32)?;

        Ok(Self::from_raw(class_instance.ptr_raw, core))
    }

    pub fn storage_size(&self) -> usize {
        array_storage_size(self.array_length(), self.element_size())
    }

    fn array_length(&self) -> usize {
        let length: u32 = read_generic(&self.core, self.class_instance.ptr_fields().unwrap()).unwrap();
        length as usize
    }

    pub fn base_address(&self) -> u32 {
        self.class_instance.storage_address(array_data_offset(self.element_size())).unwrap()
    }

    fn element_size(&self) -> usize {
        JavaArrayClassDefinition::from_class(self.class_instance.class().unwrap(), &self.core).element_size()
    }

    fn load_raw(&self, element_size: usize, byte_offset: usize, buffer: &mut [u8]) -> Result<()> {
        let address = self.class_instance.storage_address(array_data_offset(element_size) + byte_offset)?;
        self.core.read_bytes(address, buffer)?;
        Ok(())
    }

    fn store_raw(&self, element_size: usize, byte_offset: usize, buffer: &[u8]) -> Result<()> {
        let address = self.class_instance.storage_address(array_data_offset(element_size) + byte_offset)?;
        self.core.clone().write_bytes(address, buffer)
    }
}

#[async_trait::async_trait]
impl ClassInstance for JavaArrayClassInstance {
    fn destroy(&self) {
        let storage_size = self.storage_size();
        self.class_instance.destroy_with_storage(storage_size).unwrap();
    }

    fn identity(&self) -> usize {
        self.class_instance.ptr_raw as usize
    }

    fn shallow_clone(&self) -> JvmResult<Arc<dyn ClassInstance>> {
        let mut core = self.core.clone();
        let class = JavaArrayClassDefinition::from_class(self.class_instance.class().unwrap(), &self.core);
        let instance = Self::new(&mut core, &class, self.array_length()).unwrap();
        let element_size = class.element_size();
        let mut data = vec![0; self.array_length() * element_size];
        self.load_raw(element_size, 0, &mut data).unwrap();
        instance.store_raw(element_size, 0, &data).unwrap();
        Ok(Arc::new(instance))
    }

    fn class_definition(&self) -> Arc<dyn ClassDefinition> {
        Arc::new(JavaArrayClassDefinition::from_class(self.class_instance.class().unwrap(), &self.core))
    }

    fn equals(&self, other: &dyn ClassInstance) -> JvmResult<bool> {
        Ok(other
            .as_any()
            .downcast_ref::<JavaArrayClassInstance>()
            .is_some_and(|other| self.class_instance.ptr_raw == other.class_instance.ptr_raw))
    }

    fn as_array_instance(&self) -> Option<&dyn ArrayClassInstance> {
        Some(self)
    }

    fn get_field(&self, _field: &dyn Field) -> JvmResult<JavaValue> {
        unreachable!()
    }

    fn put_field(&self, _field: &dyn Field, _value: JavaValue) -> JvmResult<()> {
        unreachable!()
    }
}

impl ArrayClassInstance for JavaArrayClassInstance {
    fn store(&self, offset: usize, values: Box<[JavaValue]>) -> JvmResult<()> {
        let element_size = self.element_size();
        let bytes = encode_array_values(&JavaValueCodec::new(&self.core), &self.element_type(), &values);
        self.store_raw(element_size, offset * element_size, &bytes).unwrap();
        Ok(())
    }

    fn load(&self, offset: usize, count: usize) -> JvmResult<Vec<JavaValue>> {
        let element_size = self.element_size();
        let mut bytes = vec![0; count * element_size];
        self.load_raw(element_size, offset * element_size, &mut bytes).unwrap();
        let element_type = self.element_type();

        Ok(decode_array_values(&JavaValueCodec::new(&self.core), &element_type, &bytes))
    }

    fn element_type(&self) -> JavaType {
        JavaArrayClassDefinition::from_class(self.class_instance.class().unwrap(), &self.core).element_type()
    }

    fn read(&self, offset: usize, buffer: &mut [u8]) -> JvmResult<()> {
        let element_size = self.element_size();
        self.load_raw(element_size, offset * element_size, buffer).unwrap();
        Ok(())
    }

    fn write(&self, offset: usize, buffer: &[u8]) -> JvmResult<()> {
        let element_size = self.element_size();
        self.store_raw(element_size, offset * element_size, buffer).unwrap();
        Ok(())
    }

    fn length(&self) -> usize {
        self.array_length()
    }
}

impl Debug for JavaArrayClassInstance {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{:#x}", self.class_instance.ptr_raw)
    }
}

impl Hash for JavaArrayClassInstance {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.class_instance.hash(state);
    }
}
