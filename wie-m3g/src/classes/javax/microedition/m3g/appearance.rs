use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::render::rasterizer::TEXTURE_UNITS;
use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::m3g::{CompositingMode, Texture2D};

// class javax.microedition.m3g.Appearance
#[java_class(name = "javax/microedition/m3g/Appearance", extends = "javax/microedition/m3g/Object3D", public)]
pub struct Appearance {
    #[field(private)]
    layer: i32,
    #[field(private)]
    mode: ClassInstanceRef<CompositingMode>,
    #[field(private)]
    textures: ClassInstanceRef<Array<Texture2D>>,
}

#[java_methods]
impl Appearance {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Appearance::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await?;
        let textures = jvm.instantiate_array("Ljavax/microedition/m3g/Texture2D;", TEXTURE_UNITS).await?;
        jvm.put_field(
            &this,
            "javax/microedition/m3g/Appearance",
            "textures",
            "[Ljavax/microedition/m3g/Texture2D;",
            textures,
        )
        .await
    }

    #[method(public)]
    async fn set_layer(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, layer: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Appearance::setLayer({this:?}, {layer})");

        if !(-63..=63).contains(&layer) {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "layer").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/Appearance", "layer", "I", layer).await
    }

    #[method(public)]
    async fn set_compositing_mode(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        mode: ClassInstanceRef<CompositingMode>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Appearance::setCompositingMode({this:?}, {mode:?})");

        jvm.put_field(
            &this,
            "javax/microedition/m3g/Appearance",
            "mode",
            "Ljavax/microedition/m3g/CompositingMode;",
            mode,
        )
        .await
    }

    #[method(public)]
    async fn set_texture(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        index: i32,
        texture: ClassInstanceRef<Texture2D>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Appearance::setTexture({this:?}, {index}, {texture:?})");

        if index as usize >= TEXTURE_UNITS {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "texture unit").await);
        }
        let textures: ClassInstanceRef<Array<Texture2D>> = jvm
            .get_field(
                &this,
                "javax/microedition/m3g/Appearance",
                "textures",
                "[Ljavax/microedition/m3g/Texture2D;",
            )
            .await?;
        jvm.store_array(&textures, index as usize, [texture]).await
    }
}
