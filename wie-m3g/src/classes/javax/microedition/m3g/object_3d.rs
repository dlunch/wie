use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// abstract class javax.microedition.m3g.Object3D
#[java_class(name = "javax/microedition/m3g/Object3D", public, abstract)]
pub struct Object3D;

#[java_methods]
impl Object3D {
    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Object3D::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(public, final)]
    async fn animate(_jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, time: i32) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Object3D::animate({this:?}, {time})");

        Ok(i32::MAX)
    }
}
