use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::Image;

// Position, size and visibility live in the MIDP Layer this class extends, so the MIDP LayerManager can paint Siemens layers.
// abstract class com.siemens.mp.color_game.Layer
#[java_class(
    name = "com/siemens/mp/color_game/Layer",
    extends = "javax/microedition/lcdui/game/Layer",
    public,
    abstract
)]
pub struct Layer {
    #[field(private)]
    layerImage: ClassInstanceRef<Image>,
}

#[java_methods]
impl Layer {
    #[method(constructor, protected)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, width: i32, height: i32) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.color_game.Layer::<init>({this:?}, {width}, {height})");

        let _: () = jvm
            .invoke_special(&this, "javax/microedition/lcdui/game/Layer", "<init>", "()V", ())
            .await?;
        let _: () = jvm
            .invoke_virtual(&this, "com/siemens/mp/color_game/Layer", "setWidth", "(I)V", (width,))
            .await?;
        jvm.invoke_virtual(&this, "com/siemens/mp/color_game/Layer", "setHeight", "(I)V", (height,))
            .await
    }

    #[method(constructor, protected)]
    async fn init_with_image(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, image: ClassInstanceRef<Image>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.color_game.Layer::<init>({this:?}, {image:?})");

        let width: i32 = jvm
            .invoke_virtual(&image, "javax/microedition/lcdui/Image", "getWidth", "()I", ())
            .await?;
        let height: i32 = jvm
            .invoke_virtual(&image, "javax/microedition/lcdui/Image", "getHeight", "()I", ())
            .await?;
        let _: () = jvm
            .invoke_special(&this, "com/siemens/mp/color_game/Layer", "<init>", "(II)V", (width, height))
            .await?;
        jvm.put_field(
            &mut this,
            "com/siemens/mp/color_game/Layer",
            "layerImage",
            "Ljavax/microedition/lcdui/Image;",
            image,
        )
        .await
    }

    #[method(protected)]
    async fn get_layer_image(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Image>> {
        tracing::debug!("com.siemens.mp.color_game.Layer::getLayerImage({this:?})");

        jvm.get_field(&this, "com/siemens/mp/color_game/Layer", "layerImage", "Ljavax/microedition/lcdui/Image;")
            .await
    }

    #[method(protected)]
    async fn set_layer_image(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, image: ClassInstanceRef<Image>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.color_game.Layer::setLayerImage({this:?}, {image:?})");

        jvm.put_field(
            &mut this,
            "com/siemens/mp/color_game/Layer",
            "layerImage",
            "Ljavax/microedition/lcdui/Image;",
            image,
        )
        .await
    }

    #[method(public)]
    async fn set_width(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, width: i32) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.color_game.Layer::setWidth({this:?}, {width})");

        jvm.put_field(&mut this, "javax/microedition/lcdui/game/Layer", "width", "I", width).await
    }

    #[method(public)]
    async fn set_height(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, height: i32) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.color_game.Layer::setHeight({this:?}, {height})");

        jvm.put_field(&mut this, "javax/microedition/lcdui/game/Layer", "height", "I", height)
            .await
    }
}
