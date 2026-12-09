use alloc::sync::Arc;

use jvm::ClassInstance;

use wie_core_arm::ArmCore;
use wie_jvm_support::native::NativeJavaValueCodec;
use wie_util::{Result, read_generic};

use super::{JavaArrayClassInstance, JavaClassInstance};

#[derive(Clone)]
pub struct JavaValueCodec {
    core: ArmCore,
}

impl JavaValueCodec {
    pub fn new(core: &ArmCore) -> Self {
        Self { core: core.clone() }
    }

    pub fn try_object_from_raw(&self, raw: u32) -> Result<Arc<dyn ClassInstance>> {
        let instance = JavaClassInstance::from_raw(raw, &self.core);
        let descriptor = instance.class()?.descriptor()?;
        Ok(if read_generic::<u8, _>(&self.core, descriptor.ptr_name)? == b'[' {
            Arc::new(JavaArrayClassInstance::from_raw(raw, &self.core))
        } else {
            Arc::new(instance)
        })
    }
}

impl NativeJavaValueCodec for JavaValueCodec {
    fn object_from_raw(&self, raw: u32) -> Arc<dyn ClassInstance> {
        self.try_object_from_raw(raw).unwrap()
    }

    fn object_to_raw(&self, object: &dyn ClassInstance) -> u32 {
        if let Some(instance) = object.as_any().downcast_ref::<JavaClassInstance>() {
            instance.ptr_raw
        } else {
            object.as_any().downcast_ref::<JavaArrayClassInstance>().unwrap().class_instance.ptr_raw
        }
    }
}
