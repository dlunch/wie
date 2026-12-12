use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::m3g::{Background, Camera};

// class javax.microedition.m3g.World
#[java_class(name = "javax/microedition/m3g/World", extends = "javax/microedition/m3g/Group", public)]
pub struct World {
    #[field(private)]
    camera: ClassInstanceRef<Camera>,
    #[field(private)]
    background: ClassInstanceRef<Background>,
}

#[java_methods]
impl World {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.World::<init>({this:?})");

        jvm.invoke_special(&this, "javax/microedition/m3g/Group", "<init>", "()V", ()).await
    }

    #[method(public)]
    async fn set_active_camera(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, camera: ClassInstanceRef<Camera>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.World::setActiveCamera({this:?}, {camera:?})");

        if camera.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "camera").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/World", "camera", "Ljavax/microedition/m3g/Camera;", camera)
            .await
    }

    #[method(public)]
    async fn set_background(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        background: ClassInstanceRef<Background>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.World::setBackground({this:?}, {background:?})");

        jvm.put_field(
            &this,
            "javax/microedition/m3g/World",
            "background",
            "Ljavax/microedition/m3g/Background;",
            background,
        )
        .await
    }

    #[method(public)]
    async fn get_active_camera(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Camera>> {
        tracing::debug!("javax.microedition.m3g.World::getActiveCamera({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/World", "camera", "Ljavax/microedition/m3g/Camera;")
            .await
    }

    #[method(public)]
    async fn get_background(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Background>> {
        tracing::debug!("javax.microedition.m3g.World::getBackground({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/World", "background", "Ljavax/microedition/m3g/Background;")
            .await
    }
}
