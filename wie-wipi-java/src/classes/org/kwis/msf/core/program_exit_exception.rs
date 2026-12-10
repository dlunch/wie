use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// class org.kwis.msf.core.ProgramExitException
#[java_class(name = "org/kwis/msf/core/ProgramExitException", extends = "java/lang/RuntimeException", public, super)]
pub struct ProgramExitException;

#[java_methods]
impl ProgramExitException {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msf.core.ProgramExitException::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/RuntimeException", "<init>", "()V", ()).await
    }

    #[method(constructor, public)]
    async fn init_with_message(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, message: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msf.core.ProgramExitException::<init>({this:?}, {message:?})");

        jvm.invoke_special(&this, "java/lang/RuntimeException", "<init>", "(Ljava/lang/String;)V", (message,))
            .await
    }
}
