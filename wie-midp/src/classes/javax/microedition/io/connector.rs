use alloc::format;

use jvm::{ClassInstanceRef, Jvm, Result, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::{
    io::{DataInputStream, DataOutputStream, InputStream, OutputStream},
    lang::String,
};

use wie_jvm_support::{JvmSupport, WieJvmContext};

use crate::classes::javax::microedition::io::Connection;

// class javax.microedition.io.Connector
#[java_class(name = "javax/microedition/io/Connector", public)]
pub struct Connector;

#[java_methods]
impl Connector {
    #[method(public, static)]
    async fn open(jvm: &Jvm, _: &mut WieJvmContext, name: ClassInstanceRef<String>) -> Result<ClassInstanceRef<Connection>> {
        tracing::warn!("stub javax.microedition.io.Connector::open({name:?})");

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
        tracing::warn!("stub javax.microedition.io.Connector::openInputStream({name:?})");

        let url = JavaLangString::to_rust_string(jvm, &name).await?;
        let Some(path) = url.strip_prefix("resource:") else {
            return Err(jvm
                .exception("javax/microedition/io/ConnectionNotFoundException", "Unsupported protocol")
                .await);
        };

        // Siemens resource URLs can use backslashes, while JAR entries use forward slashes.
        let path = path.replace('\\', "/");
        let Some(stream) = JvmSupport::open_resource(jvm, &path).await? else {
            return Err(jvm
                .exception("javax/microedition/io/ConnectionNotFoundException", &format!("Resource not found: {url}"))
                .await);
        };

        Ok(stream.into())
    }

    #[method(public, static)]
    async fn open_data_input_stream(jvm: &Jvm, _: &mut WieJvmContext, name: ClassInstanceRef<String>) -> Result<ClassInstanceRef<DataInputStream>> {
        tracing::debug!("javax.microedition.io.Connector::openDataInputStream({name:?})");

        let stream: ClassInstanceRef<InputStream> = jvm
            .invoke_static(
                "javax/microedition/io/Connector",
                "openInputStream",
                "(Ljava/lang/String;)Ljava/io/InputStream;",
                (name,),
            )
            .await?;
        Ok(jvm
            .new_class("java/io/DataInputStream", "(Ljava/io/InputStream;)V", (stream,))
            .await?
            .into())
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

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use jvm::JavaError;

    use test_utils::{TestPlatform, run_jvm_test_with_system};
    use wie_jvm_support::RustJavaJvmImplementation;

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

            for url in ["resource:/missing.bin", "file:/assets/data.bin"] {
                let name = JavaLangString::from_rust_string(&jvm, url).await?;
                let result: Result<ClassInstanceRef<DataInputStream>> = jvm
                    .invoke_static(
                        "javax/microedition/io/Connector",
                        "openDataInputStream",
                        "(Ljava/lang/String;)Ljava/io/DataInputStream;",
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
