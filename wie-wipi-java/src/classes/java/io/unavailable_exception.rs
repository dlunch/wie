use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// class java.io.UnavailableException
#[java_class(name = "java/io/UnavailableException", extends = "java/lang/RuntimeException", public, super)]
pub struct UnavailableException;

#[java_methods]
impl UnavailableException {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("java.io.UnavailableException::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/RuntimeException", "<init>", "()V", ()).await
    }

    #[method(constructor, public)]
    async fn init_with_message(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, message: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("java.io.UnavailableException::<init>({this:?}, {message:?})");

        jvm.invoke_special(&this, "java/lang/RuntimeException", "<init>", "(Ljava/lang/String;)V", (message,))
            .await
    }
}
