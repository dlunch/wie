use jvm::{ClassInstanceRef, Jvm, Result};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::io::{DataOutputStream, OutputStream};

use wie_jvm_support::WieJvmContext;

// interface javax.microedition.io.OutputConnection
#[java_class(
    name = "javax/microedition/io/OutputConnection",
    implements("javax/microedition/io/Connection"),
    public,
    interface,
    abstract
)]
pub struct OutputConnection;

#[java_methods]
impl OutputConnection {
    #[method(public)]
    async fn open_output_stream(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<OutputStream>>;

    #[method(public)]
    async fn open_data_output_stream(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<DataOutputStream>>;
}
