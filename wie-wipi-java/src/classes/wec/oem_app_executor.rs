use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// class wec.OEMAppExecutor
#[java_class(name = "wec/OEMAppExecutor", public)]
pub struct OEMAppExecutor;

#[java_methods]
impl OEMAppExecutor {
    #[method(public, static)]
    async fn app_executor(
        _: &Jvm,
        _: &mut WieJvmContext,
        event: ClassInstanceRef<String>,
        app_name: ClassInstanceRef<String>,
        arguments: ClassInstanceRef<Array<Array<i8>>>,
    ) -> JvmResult<i32> {
        tracing::warn!("stub wec.OEMAppExecutor::appExecutor({event:?}, {app_name:?}, {arguments:?})");
        Ok(-1)
    }
}
