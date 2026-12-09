use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// class org.kwis.msf.core.Kernel
#[java_class(name = "org/kwis/msf/core/Kernel", public)]
pub struct Kernel;

#[java_methods]
impl Kernel {
    #[method(public, static)]
    async fn get_exec_names(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        name: ClassInstanceRef<String>,
        version: ClassInstanceRef<String>,
        vendor: ClassInstanceRef<String>,
    ) -> JvmResult<ClassInstanceRef<Array<String>>> {
        tracing::warn!("stub org.kwis.msf.core.Kernel::getExecNames({name:?}, {version:?}, {vendor:?})");
        // The handset returns a null-terminated list of matching executable names.
        Ok(jvm.instantiate_array("Ljava/lang/String;", 1).await?.into())
    }

    #[method(public, static)]
    async fn load(_: &Jvm, _: &mut WieJvmContext, name: ClassInstanceRef<String>, args: ClassInstanceRef<Array<String>>) -> JvmResult<i32> {
        tracing::warn!("stub org.kwis.msf.core.Kernel::load({name:?}, {args:?})");
        Ok(-1)
    }
}
