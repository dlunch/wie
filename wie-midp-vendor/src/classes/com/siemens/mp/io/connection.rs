use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use super::ConnectionListener;

// class com.siemens.mp.io.Connection
#[java_class(name = "com/siemens/mp/io/Connection", public)]
pub struct Connection;

#[java_methods]
impl Connection {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, connect_to: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::warn!("stub com.siemens.mp.io.Connection::<init>({this:?}, {connect_to:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(public)]
    async fn send(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, data: ClassInstanceRef<Array<i8>>) -> JvmResult<()> {
        tracing::warn!("stub com.siemens.mp.io.Connection::send({this:?}, {data:?})");

        Ok(())
    }

    #[method(public)]
    async fn set_listener(
        _: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        listener: ClassInstanceRef<ConnectionListener>,
    ) -> JvmResult<()> {
        tracing::warn!("stub com.siemens.mp.io.Connection::setListener({this:?}, {listener:?})");

        Ok(())
    }

    // The published API declares an instance method, but some apps call it with invokestatic.
    #[method(public, static, name = "setListener")]
    async fn set_listener_static(_: &Jvm, _: &mut WieJvmContext, listener: ClassInstanceRef<ConnectionListener>) -> JvmResult<()> {
        tracing::warn!("stub com.siemens.mp.io.Connection::setListener({listener:?})");

        Ok(())
    }
}
