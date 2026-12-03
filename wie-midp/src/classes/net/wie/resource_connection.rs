use alloc::format;

use jvm::{ClassInstanceRef, Jvm, Result, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::{
    io::{DataInputStream, InputStream},
    lang::String,
};

use wie_jvm_support::{JvmSupport, WieJvmContext};

#[java_class(name = "net/wie/ResourceConnection", implements("javax/microedition/io/InputConnection"), public)]
pub struct ResourceConnection {
    #[field(private)]
    stream: ClassInstanceRef<InputStream>,
}

#[java_methods]
impl ResourceConnection {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, target: ClassInstanceRef<String>) -> Result<()> {
        tracing::debug!("net.wie.ResourceConnection::<init>({this:?}, {target:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;

        // Siemens resource URLs can use backslashes, while JAR entries use forward slashes.
        let path = JavaLangString::to_rust_string(jvm, &target).await?.replace('\\', "/");
        let Some(stream) = JvmSupport::open_resource(jvm, &path).await? else {
            return Err(jvm
                .exception(
                    "javax/microedition/io/ConnectionNotFoundException",
                    &format!("Resource not found: {path}"),
                )
                .await);
        };
        jvm.put_field(&mut this, "net/wie/ResourceConnection", "stream", "Ljava/io/InputStream;", stream)
            .await
    }

    #[method(public)]
    async fn open_input_stream(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<InputStream>> {
        tracing::debug!("net.wie.ResourceConnection::openInputStream({this:?})");

        let stream: ClassInstanceRef<InputStream> = jvm
            .get_field(&this, "net/wie/ResourceConnection", "stream", "Ljava/io/InputStream;")
            .await?;
        if stream.is_null() {
            return Err(jvm.exception("java/io/IOException", "Resource stream is unavailable").await);
        }

        // The caller owns the returned stream, which stays usable after Connection.close().
        jvm.put_field(&mut this, "net/wie/ResourceConnection", "stream", "Ljava/io/InputStream;", None)
            .await?;
        Ok(stream)
    }

    #[method(public)]
    async fn open_data_input_stream(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<DataInputStream>> {
        tracing::debug!("net.wie.ResourceConnection::openDataInputStream({this:?})");

        let stream: ClassInstanceRef<InputStream> = jvm
            .invoke_virtual(&this, "net/wie/ResourceConnection", "openInputStream", "()Ljava/io/InputStream;", ())
            .await?;
        Ok(jvm
            .new_class("java/io/DataInputStream", "(Ljava/io/InputStream;)V", (stream,))
            .await?
            .into())
    }

    #[method(public)]
    async fn close(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::debug!("net.wie.ResourceConnection::close({this:?})");

        let stream: ClassInstanceRef<InputStream> = jvm
            .get_field(&this, "net/wie/ResourceConnection", "stream", "Ljava/io/InputStream;")
            .await?;
        if stream.is_null() {
            return Ok(());
        }

        jvm.put_field(&mut this, "net/wie/ResourceConnection", "stream", "Ljava/io/InputStream;", None)
            .await?;
        jvm.invoke_virtual(&stream, "java/io/InputStream", "close", "()V", ()).await
    }
}
