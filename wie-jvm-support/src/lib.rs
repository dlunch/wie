#![no_std]
extern crate alloc;

mod context;
mod jvm_implementation;
pub mod native;
mod runtime;

use alloc::{boxed::Box, format, string::ToString, sync::Arc, vec::Vec};

use jvm::{
    ClassInstance, JavaError, JavaValue, Jvm, Result as JvmResult,
    runtime::{JavaIoInputStream, JavaLangClassLoader, JavaLangString},
};
use rustjava_runtime::Runtime;

use wie_backend::System;
use wie_util::{Result, WieError};

pub use context::{WieJavaClassProto, WieJvmContext};
pub use jvm_implementation::{JvmImplementation, RustJavaJvmImplementation};
use runtime::JvmRuntime;

pub static WIE_RUSTJAR: &str = "wie.rustjar";

pub struct JvmSupport;

impl JvmSupport {
    pub async fn new_jvm<T>(
        system: &System,
        jar_name: Option<&str>,
        protos: Box<[Box<[WieJavaClassProto]>]>,
        properties: &[(&str, &str)],
        implementation: T,
    ) -> Result<Jvm>
    where
        T: JvmImplementation + Sync + Send + 'static,
    {
        let external_roots = implementation.external_roots();
        let runtime = Arc::new(JvmRuntime::new(system.clone(), implementation, protos));

        let class_path = if let Some(x) = jar_name {
            if cfg!(windows) {
                format!("{WIE_RUSTJAR};{x}")
            } else {
                format!("{WIE_RUSTJAR}:{x}")
            }
        } else {
            WIE_RUSTJAR.to_string()
        };

        let properties = [
            ("file.encoding", "EUC-KR"),
            ("user.timezone", "KST"),
            ("java.class.path", &class_path),
            //("rustjava.disable_explicit_gc", "true"),
        ]
        .iter()
        .chain(properties.iter())
        .copied()
        .collect();
        let jvm = Jvm::new(
            rustjava_runtime::get_bootstrap_class_loader(runtime.clone()),
            move || runtime.current_task_id(),
            properties,
            external_roots,
        )
        .await
        .map_err(|x| WieError::FatalError(format!("Failed to create JVM: {x}")))?;

        Ok(jvm)
    }

    // Platform APIs name app resources from the archive root, optionally with a leading '/'; class loader names carry none.
    pub async fn open_resource(jvm: &Jvm, name: &str) -> JvmResult<Option<Arc<dyn ClassInstance>>> {
        let class_loader = JavaLangClassLoader::get_system_class_loader(jvm).await?;
        JavaLangClassLoader::get_resource_as_stream(jvm, &class_loader, name.trim_start_matches('/')).await
    }

    pub async fn resource_size(jvm: &Jvm, name: &str) -> Result<Option<usize>> {
        Self::with_resource(jvm, name, |stream| async move {
            let available: i32 = jvm.invoke_virtual(&stream, "java/io/InputStream", "available", "()I", ()).await?;
            Ok(available as usize)
        })
        .await
    }

    pub async fn read_resource(jvm: &Jvm, name: &str) -> Result<Option<Vec<u8>>> {
        Self::with_resource(jvm, name, |stream| async move { JavaIoInputStream::read_until_end(jvm, &stream).await }).await
    }

    async fn with_resource<T, F>(jvm: &Jvm, name: &str, read: impl FnOnce(Arc<dyn ClassInstance>) -> F) -> Result<Option<T>>
    where
        F: Future<Output = JvmResult<T>>,
    {
        // The JVM roots the stream and read buffer until their native frame ends.
        let result = {
            let _frame = jvm.push_native_frame(&[]);
            let result = match Self::open_resource(jvm, name).await {
                Ok(Some(stream)) => read(stream).await.map(Some),
                Ok(None) => Ok(None),
                Err(error) => Err(error),
            };
            match result {
                Ok(value) => Ok(value),
                Err(error) => {
                    tracing::error!("Java exception while accessing resource: name={name:?}, error={error:?}");
                    Err(Self::to_wie_err(jvm, error).await)
                }
            }
        };
        jvm.collect_garbage()
            .map_err(|error| WieError::FatalError(format!("Garbage collection failed: {error}")))?;
        result
    }

    pub async fn to_wie_err(jvm: &Jvm, err: JavaError) -> WieError {
        match err {
            JavaError::JavaException(x) => {
                let _frame = jvm.push_native_frame(&[JavaValue::Object(Some(x.clone()))]);
                let string_writer = jvm.new_class("java/io/StringWriter", "()V", ()).await.unwrap();
                let print_writer = jvm
                    .new_class("java/io/PrintWriter", "(Ljava/io/Writer;)V", (string_writer.clone(),))
                    .await
                    .unwrap();

                let _: () = jvm
                    .invoke_virtual(&x, "java/lang/Throwable", "printStackTrace", "(Ljava/io/PrintWriter;)V", (print_writer,))
                    .await
                    .unwrap();

                let trace: Arc<dyn ClassInstance> = jvm
                    .invoke_virtual(&string_writer, "java/io/StringWriter", "toString", "()Ljava/lang/String;", [])
                    .await
                    .unwrap();

                WieError::FatalError(format!("\n{}", JavaLangString::to_rust_string(jvm, &trace).await.unwrap()))
            }
        }
    }
}

/// Converts a host error into the caller's exception class using its display message.
#[async_trait::async_trait]
pub trait WieResultExt<T> {
    async fn or_java_exception(self, jvm: &Jvm, class: &str) -> JvmResult<T>;
}

#[async_trait::async_trait]
impl<T: Send> WieResultExt<T> for Result<T> {
    async fn or_java_exception(self, jvm: &Jvm, class: &str) -> JvmResult<T> {
        match self {
            Ok(value) => Ok(value),
            Err(error) => Err(jvm.exception(class, &error.to_string()).await),
        }
    }
}
