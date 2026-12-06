use alloc::boxed::Box;
use alloc::sync::Arc;
use core::{future, pin::Pin};

use jvm::{ClassDefinition, ExternalRoots, Jvm, Result as JvmResult};
use jvm_bytecode::{ArrayClassDefinitionImpl, ClassDefinitionImpl};
use jvm_class_proto::JavaClassProto;

pub trait JvmImplementation {
    fn external_roots(&self) -> Option<Box<dyn ExternalRoots>> {
        None
    }

    #[allow(clippy::type_complexity)]
    fn define_class_rust<'a, C>(
        &'a self,
        jvm: &'a Jvm,
        proto: JavaClassProto<C>,
        context: C,
    ) -> Pin<Box<dyn Future<Output = JvmResult<Arc<dyn ClassDefinition>>> + Send + 'a>>
    // XXX we get one type is more general error if we use impl Future
    where
        C: Clone + Sync + Send + 'static;
    fn define_array_class(&self, jvm: &Jvm, element_type_name: &str) -> impl Future<Output = JvmResult<Arc<dyn ClassDefinition>>> + Send;
}

pub struct RustJavaJvmImplementation;

impl JvmImplementation for RustJavaJvmImplementation {
    fn define_class_rust<C>(
        &self,
        _jvm: &Jvm,
        proto: JavaClassProto<C>,
        context: C,
    ) -> Pin<Box<dyn Future<Output = JvmResult<Arc<dyn ClassDefinition>>> + Send>>
    where
        C: Clone + Sync + Send + 'static,
    {
        Box::pin(future::ready(Ok(Arc::new(ClassDefinitionImpl::from_class_proto(proto, context)) as _)))
    }

    async fn define_array_class(&self, _jvm: &Jvm, element_type_name: &str) -> JvmResult<Arc<dyn ClassDefinition>> {
        Ok(Arc::new(ArrayClassDefinitionImpl::new(element_type_name)))
    }
}
