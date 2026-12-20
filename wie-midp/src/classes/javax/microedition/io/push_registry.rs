use jvm::{Array, ClassInstanceRef, Jvm, Result};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// class javax.microedition.io.PushRegistry
#[java_class(name = "javax/microedition/io/PushRegistry", public)]
pub struct PushRegistry;

#[java_methods]
impl PushRegistry {
    #[method(public, static)]
    async fn list_connections(jvm: &Jvm, _: &mut WieJvmContext, available: bool) -> Result<ClassInstanceRef<Array<String>>> {
        tracing::warn!("stub javax.microedition.io.PushRegistry::listConnections({available})");

        Ok(jvm.instantiate_array("Ljava/lang/String;", 0).await?.into())
    }

    #[method(name = "getMIDlet", public, static)]
    async fn get_midlet(_: &Jvm, _: &mut WieJvmContext, connection: ClassInstanceRef<String>) -> Result<ClassInstanceRef<String>> {
        tracing::warn!("stub javax.microedition.io.PushRegistry::getMIDlet({connection:?})");

        Ok(None.into())
    }

    #[method(public, static)]
    async fn get_filter(_: &Jvm, _: &mut WieJvmContext, connection: ClassInstanceRef<String>) -> Result<ClassInstanceRef<String>> {
        tracing::warn!("stub javax.microedition.io.PushRegistry::getFilter({connection:?})");

        Ok(None.into())
    }

    #[method(public, static)]
    async fn register_connection(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        connection: ClassInstanceRef<String>,
        midlet: ClassInstanceRef<String>,
        filter: ClassInstanceRef<String>,
    ) -> Result<()> {
        tracing::warn!("stub javax.microedition.io.PushRegistry::registerConnection({connection:?}, {midlet:?}, {filter:?})");

        Err(jvm
            .exception("javax/microedition/io/ConnectionNotFoundException", "Push delivery is not supported")
            .await)
    }

    #[method(public, static)]
    async fn unregister_connection(_: &Jvm, _: &mut WieJvmContext, connection: ClassInstanceRef<String>) -> Result<bool> {
        tracing::warn!("stub javax.microedition.io.PushRegistry::unregisterConnection({connection:?})");

        Ok(false)
    }

    #[method(public, static)]
    async fn register_alarm(jvm: &Jvm, _: &mut WieJvmContext, midlet: ClassInstanceRef<String>, time: i64) -> Result<i64> {
        tracing::warn!("stub javax.microedition.io.PushRegistry::registerAlarm({midlet:?}, {time})");

        Err(jvm
            .exception("javax/microedition/io/ConnectionNotFoundException", "Alarm launch is not supported")
            .await)
    }
}
