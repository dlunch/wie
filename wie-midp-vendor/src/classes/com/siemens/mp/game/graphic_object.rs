use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::Image;

// class com.siemens.mp.game.GraphicObject
#[java_class(name = "com/siemens/mp/game/GraphicObject", extends = "com/siemens/mp/misc/NativeMem", public)]
pub struct GraphicObject {
    #[field(private)]
    visible: bool,
}

#[java_methods]
impl GraphicObject {
    #[method(constructor, protected)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.GraphicObject::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "com/siemens/mp/misc/NativeMem", "<init>", "()V", ()).await?;
        jvm.put_field(&mut this, "com/siemens/mp/game/GraphicObject", "visible", "Z", true).await
    }

    #[method(public)]
    async fn get_visible(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("com.siemens.mp.game.GraphicObject::getVisible({this:?})");

        jvm.get_field(&this, "com/siemens/mp/game/GraphicObject", "visible", "Z").await
    }

    #[method(public)]
    async fn set_visible(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, visible: bool) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.GraphicObject::setVisible({this:?}, {visible})");

        jvm.put_field(&mut this, "com/siemens/mp/game/GraphicObject", "visible", "Z", visible)
            .await
    }

    #[method]
    async fn paint(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, target: ClassInstanceRef<Image>, x: i32, y: i32) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.GraphicObject::paint({this:?}, {target:?}, {x}, {y})");
        Ok(())
    }
}
