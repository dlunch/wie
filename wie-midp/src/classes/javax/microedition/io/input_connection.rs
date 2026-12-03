use jvm::{ClassInstanceRef, Jvm, Result};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::io::{DataInputStream, InputStream};

use wie_jvm_support::WieJvmContext;

// interface javax.microedition.io.InputConnection
#[java_class(
    name = "javax/microedition/io/InputConnection",
    implements("javax/microedition/io/Connection"),
    public,
    interface,
    abstract
)]
pub struct InputConnection;

#[java_methods]
impl InputConnection {
    #[method(public)]
    async fn open_input_stream(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<InputStream>>;

    #[method(public)]
    async fn open_data_input_stream(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<DataInputStream>>;
}
