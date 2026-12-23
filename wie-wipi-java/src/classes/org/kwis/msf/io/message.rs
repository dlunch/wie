use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// class org.kwis.msf.io.Message
#[java_class(name = "org/kwis/msf/io/Message", public)]
pub struct Message {
    #[field(private)]
    data: ClassInstanceRef<Array<i8>>,
}

#[java_methods]
impl Message {
    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        address: ClassInstanceRef<String>,
        data: ClassInstanceRef<Array<i8>>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msf.io.Message::<init>({this:?}, {address:?}, {data:?})");
        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        jvm.put_field(&this, "org/kwis/msf/io/Message", "data", "[B", data).await?;
        Ok(())
    }

    #[method(public)]
    async fn get_data(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Array<i8>>> {
        tracing::debug!("org.kwis.msf.io.Message::getData({this:?})");
        jvm.get_field(&this, "org/kwis/msf/io/Message", "data", "[B").await
    }
}
