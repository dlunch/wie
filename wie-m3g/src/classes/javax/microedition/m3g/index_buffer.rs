use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// abstract class javax.microedition.m3g.IndexBuffer
#[java_class(
    name = "javax/microedition/m3g/IndexBuffer",
    extends = "javax/microedition/m3g/Object3D",
    public,
    abstract
)]
pub struct IndexBuffer;

#[java_methods]
impl IndexBuffer {
    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.IndexBuffer::<init>({this:?})");

        jvm.invoke_special(&this, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await
    }
}
