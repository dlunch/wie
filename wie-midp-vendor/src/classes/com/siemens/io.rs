use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

#[java_class(name = "com/siemens/mp/io/ConnectionListener", public, interface, abstract)]
pub struct ConnectionListener;

#[java_methods]
impl ConnectionListener {
    #[method(public)]
    async fn receive_data(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, data: ClassInstanceRef<Array<i8>>) -> JvmResult<()>;
}

#[java_class(name = "com/siemens/mp/io/Connection", public)]
pub struct Connection {
    #[field(private)]
    listener: ClassInstanceRef<ConnectionListener>,
}

#[java_methods]
impl Connection {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, _locator: ClassInstanceRef<String>) -> JvmResult<()> {
        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(public)]
    async fn set_listener(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        listener: ClassInstanceRef<ConnectionListener>,
    ) -> JvmResult<()> {
        jvm.put_field(
            &mut this,
            "com/siemens/mp/io/Connection",
            "listener",
            "Lcom/siemens/mp/io/ConnectionListener;",
            listener,
        )
        .await
    }

    #[method(public)]
    async fn send(jvm: &Jvm, _: &mut WieJvmContext, _: ClassInstanceRef<Self>, _data: ClassInstanceRef<Array<i8>>) -> JvmResult<()> {
        Err(jvm.exception("java/io/IOException", "Siemens messaging transport is unavailable").await)
    }
}
