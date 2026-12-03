use jvm::{ClassInstanceRef, JavaValue, Jvm, Result, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::{
    io::{DataInputStream, DataOutputStream, InputStream, OutputStream},
    lang::String,
};

use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::io::Connection;

// class javax.microedition.io.Connector
#[java_class(name = "javax/microedition/io/Connector", public)]
pub struct Connector;

#[java_methods]
impl Connector {
    #[method(public, static)]
    async fn open(jvm: &Jvm, _: &mut WieJvmContext, name: ClassInstanceRef<String>) -> Result<ClassInstanceRef<Connection>> {
        tracing::warn!("stub javax.microedition.io.Connector::open({name:?})");

        let url = JavaLangString::to_rust_string(jvm, &name).await?;
        if let Some(target) = url.strip_prefix("resource:") {
            let target = JavaLangString::from_rust_string(jvm, target).await?;
            return Ok(jvm
                .new_class("net/wie/ResourceConnection", "(Ljava/lang/String;)V", (target,))
                .await?
                .into());
        }

        Err(jvm
            .exception("javax/microedition/io/ConnectionNotFoundException", "Unsupported protocol")
            .await)
    }

    #[method(name = "open", public, static)]
    async fn open_with_mode(jvm: &Jvm, _: &mut WieJvmContext, name: ClassInstanceRef<String>, mode: i32) -> Result<ClassInstanceRef<Connection>> {
        tracing::warn!("stub javax.microedition.io.Connector::open({name:?}, {mode})");

        Err(jvm
            .exception("javax/microedition/io/ConnectionNotFoundException", "Unsupported protocol")
            .await)
    }

    #[method(name = "open", public, static)]
    async fn open_with_mode_and_timeouts(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        name: ClassInstanceRef<String>,
        mode: i32,
        timeouts: bool,
    ) -> Result<ClassInstanceRef<Connection>> {
        tracing::warn!("stub javax.microedition.io.Connector::open({name:?}, {mode}, {timeouts})");

        Err(jvm
            .exception("javax/microedition/io/ConnectionNotFoundException", "Unsupported protocol")
            .await)
    }

    #[method(public, static)]
    async fn open_input_stream(jvm: &Jvm, _: &mut WieJvmContext, name: ClassInstanceRef<String>) -> Result<ClassInstanceRef<InputStream>> {
        tracing::debug!("javax.microedition.io.Connector::openInputStream({name:?})");

        Self::open_stream(jvm, name, "openInputStream", "()Ljava/io/InputStream;").await
    }

    #[method(public, static)]
    async fn open_data_input_stream(jvm: &Jvm, _: &mut WieJvmContext, name: ClassInstanceRef<String>) -> Result<ClassInstanceRef<DataInputStream>> {
        tracing::debug!("javax.microedition.io.Connector::openDataInputStream({name:?})");

        Self::open_stream(jvm, name, "openDataInputStream", "()Ljava/io/DataInputStream;").await
    }

    #[method(public, static)]
    async fn open_output_stream(jvm: &Jvm, _: &mut WieJvmContext, name: ClassInstanceRef<String>) -> Result<ClassInstanceRef<OutputStream>> {
        tracing::warn!("stub javax.microedition.io.Connector::openOutputStream({name:?})");

        Err(jvm
            .exception("javax/microedition/io/ConnectionNotFoundException", "Unsupported protocol")
            .await)
    }

    #[method(public, static)]
    async fn open_data_output_stream(jvm: &Jvm, _: &mut WieJvmContext, name: ClassInstanceRef<String>) -> Result<ClassInstanceRef<DataOutputStream>> {
        tracing::warn!("stub javax.microedition.io.Connector::openDataOutputStream({name:?})");

        Err(jvm
            .exception("javax/microedition/io/ConnectionNotFoundException", "Unsupported protocol")
            .await)
    }
}

impl Connector {
    async fn open_stream<T: From<JavaValue>>(jvm: &Jvm, name: ClassInstanceRef<String>, method: &str, descriptor: &str) -> Result<T> {
        let connection: ClassInstanceRef<Connection> = jvm
            .invoke_static(
                "javax/microedition/io/Connector",
                "open",
                "(Ljava/lang/String;)Ljavax/microedition/io/Connection;",
                (name,),
            )
            .await?;
        let stream = if jvm.is_instance(&**connection, "javax/microedition/io/InputConnection") {
            jvm.invoke_virtual(&connection, "javax/microedition/io/InputConnection", method, descriptor, ())
                .await
        } else {
            Err(jvm
                .exception("java/lang/IllegalArgumentException", "Connection does not support input")
                .await)
        };
        let closed: Result<()> = jvm
            .invoke_virtual(&connection, "javax/microedition/io/Connection", "close", "()V", ())
            .await;
        let stream = stream?;
        closed?;
        Ok(stream)
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use jvm::JavaError;

    use test_utils::{TestPlatform, run_jvm_test_with_system};
    use wie_jvm_support::{JvmSupport, RustJavaJvmImplementation};

    use super::*;

    #[test]
    fn opens_jar_resource_streams() -> wie_util::Result<()> {
        run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |_jvm, system| async move {
            system.filesystem().add_virtual(
                "resource.jar",
                include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/resource.jar")).to_vec(),
            );
            let jvm = JvmSupport::new_jvm(
                &system,
                Some("resource.jar"),
                Box::new([crate::get_protos().into()]),
                &[],
                RustJavaJvmImplementation,
            )
            .await
            .unwrap();

            let name = JavaLangString::from_rust_string(&jvm, r"resource:assets\data.bin").await?;
            let stream: ClassInstanceRef<InputStream> = jvm
                .invoke_static(
                    "javax/microedition/io/Connector",
                    "openInputStream",
                    "(Ljava/lang/String;)Ljava/io/InputStream;",
                    (name,),
                )
                .await?;
            let byte: i32 = jvm.invoke_virtual(&stream, "java/io/InputStream", "read", "()I", ()).await?;
            assert_eq!(byte, 42);

            let name = JavaLangString::from_rust_string(&jvm, "resource:/assets/data.bin").await?;
            let stream: ClassInstanceRef<DataInputStream> = jvm
                .invoke_static(
                    "javax/microedition/io/Connector",
                    "openDataInputStream",
                    "(Ljava/lang/String;)Ljava/io/DataInputStream;",
                    (name,),
                )
                .await?;
            let byte: i32 = jvm
                .invoke_virtual(&stream, "java/io/DataInputStream", "readUnsignedByte", "()I", ())
                .await?;
            assert_eq!(byte, 42);

            let name = JavaLangString::from_rust_string(&jvm, "resource://assets/data.bin").await?;
            let connection: ClassInstanceRef<Connection> = jvm
                .invoke_static(
                    "javax/microedition/io/Connector",
                    "open",
                    "(Ljava/lang/String;)Ljavax/microedition/io/Connection;",
                    (name,),
                )
                .await?;
            assert!(jvm.is_instance(&**connection, "javax/microedition/io/InputConnection"));
            let stream: ClassInstanceRef<InputStream> = jvm
                .invoke_virtual(
                    &connection,
                    "javax/microedition/io/InputConnection",
                    "openInputStream",
                    "()Ljava/io/InputStream;",
                    (),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&connection, "javax/microedition/io/Connection", "close", "()V", ())
                .await?;
            let byte: i32 = jvm.invoke_virtual(&stream, "java/io/InputStream", "read", "()I", ()).await?;
            assert_eq!(byte, 42);

            let closed: Result<ClassInstanceRef<InputStream>> = jvm
                .invoke_virtual(
                    &connection,
                    "javax/microedition/io/InputConnection",
                    "openInputStream",
                    "()Ljava/io/InputStream;",
                    (),
                )
                .await;
            let Err(JavaError::JavaException(exception)) = closed else {
                panic!("Closed connection opened a stream");
            };
            assert!(jvm.is_instance(&*exception, "java/io/IOException"));

            for url in ["resource:/missing.bin", "file://assets/data.bin"] {
                let name = JavaLangString::from_rust_string(&jvm, url).await?;
                let result: Result<ClassInstanceRef<Connection>> = jvm
                    .invoke_static(
                        "javax/microedition/io/Connector",
                        "open",
                        "(Ljava/lang/String;)Ljavax/microedition/io/Connection;",
                        (name,),
                    )
                    .await;
                let Err(JavaError::JavaException(exception)) = result else {
                    panic!("Unexpectedly opened {url}");
                };
                assert!(jvm.is_instance(&*exception, "javax/microedition/io/ConnectionNotFoundException"));
            }

            Ok(())
        })
    }
}
