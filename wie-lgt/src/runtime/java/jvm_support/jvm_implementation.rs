use alloc::{
    boxed::Box,
    collections::BTreeMap,
    string::ToString,
    sync::{Arc, Weak},
    vec::Vec,
};
use core::pin::Pin;

use jvm::{ClassDefinition, ClassInstance, ExternalRoots, Jvm, Result as JvmResult};
use jvm_class_proto::JavaClassProto;
use spin::Mutex;

use wie_core_arm::ArmCore;
use wie_jvm_support::{JvmImplementation, native::stack_referenced_objects};
use wie_util::Result;

use crate::runtime::java::{JavaSvcFunctionTable, register_java_svc_handler};

use super::{JavaArrayClassDefinition, JavaArrayClassInstance, JavaClassDefinition, JavaClassInstance};

#[derive(Clone)]
pub struct LgtJvmImplementation {
    core: ArmCore,
    // The table is owned by the SVC handler of `core`. Its functions hold the JVM, which owns this implementation.
    functions: Weak<JavaSvcFunctionTable>,
}

impl LgtJvmImplementation {
    pub fn new(core: &mut ArmCore) -> Result<Self> {
        let functions = Arc::new(Mutex::new(BTreeMap::new()));
        register_java_svc_handler(core, &functions)?;

        Ok(Self {
            core: core.clone(),
            functions: Arc::downgrade(&functions),
        })
    }
}

impl JvmImplementation for LgtJvmImplementation {
    fn external_roots(&self) -> Option<Box<dyn ExternalRoots>> {
        Some(Box::new(self.clone()))
    }

    fn define_class_rust<'a, C>(
        &'a self,
        jvm: &'a Jvm,
        proto: JavaClassProto<C>,
        context: C,
    ) -> Pin<Box<dyn Future<Output = JvmResult<Arc<dyn ClassDefinition>>> + Send + 'a>>
    where
        C: Clone + Sync + Send + 'static,
    {
        Box::pin(async move {
            match JavaClassDefinition::new(&mut self.core.clone(), jvm, proto, context, self.functions.upgrade().unwrap()).await {
                Ok(class) => Ok(Arc::new(class) as Arc<_>),
                Err(error) => Err(jvm.exception("net/wie/WieError", &error.to_string()).await),
            }
        })
    }

    async fn define_array_class(&self, jvm: &Jvm, element_type_name: &str) -> JvmResult<Arc<dyn ClassDefinition>> {
        match JavaArrayClassDefinition::new(&mut self.core.clone(), jvm, element_type_name, self.functions.upgrade().unwrap()).await {
            Ok(class) => Ok(Arc::new(class)),
            Err(error) => Err(jvm.exception("net/wie/WieError", &error.to_string()).await),
        }
    }
}

impl ExternalRoots for LgtJvmImplementation {
    fn roots(&self, objects: &[&dyn ClassInstance]) -> anyhow::Result<Vec<usize>> {
        Ok(stack_referenced_objects(self.core.stack_words()?, objects, |object| {
            let instance = JavaClassInstance::from_raw(object.identity() as u32, &self.core);
            let storage_size = if let Some(array) = object.as_any().downcast_ref::<JavaArrayClassInstance>() {
                array.storage_size()
            } else {
                instance.storage_size()?
            };
            instance.guest_ranges(storage_size)
        })?)
    }
}
