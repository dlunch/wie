use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::render::rasterizer::TEXTURE_UNITS;
use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::m3g::{CompositingMode, Fog, Material, PolygonMode, Texture2D};

// class javax.microedition.m3g.Appearance
#[java_class(name = "javax/microedition/m3g/Appearance", extends = "javax/microedition/m3g/Object3D", public)]
pub struct Appearance {
    #[field(private)]
    layer: i32,
    #[field(private)]
    mode: ClassInstanceRef<CompositingMode>,
    #[field(private)]
    fog: ClassInstanceRef<Fog>,
    #[field(private)]
    material: ClassInstanceRef<Material>,
    #[field(private)]
    polygonMode: ClassInstanceRef<PolygonMode>,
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
    async fn get_compositing_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<CompositingMode>> {
        tracing::debug!("javax.microedition.m3g.Appearance::getCompositingMode({this:?})");

        jvm.get_field(
            &this,
            "javax/microedition/m3g/Appearance",
            "mode",
            "Ljavax/microedition/m3g/CompositingMode;",
        )
        .await
    }

    #[method(public)]
    async fn get_texture(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, index: i32) -> JvmResult<ClassInstanceRef<Texture2D>> {
        tracing::debug!("javax.microedition.m3g.Appearance::getTexture({this:?}, {index})");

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
        Ok(jvm.load_array(&textures, index as usize, 1).await?.remove(0))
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

    #[method(public)]
    async fn set_fog(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: ClassInstanceRef<Fog>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Appearance::setFog({this:?}, {value:?})");

        jvm.put_field(&this, "javax/microedition/m3g/Appearance", "fog", "Ljavax/microedition/m3g/Fog;", value)
            .await
    }

    #[method(public)]
    async fn get_fog(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Fog>> {
        tracing::debug!("javax.microedition.m3g.Appearance::getFog({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Appearance", "fog", "Ljavax/microedition/m3g/Fog;")
            .await
    }

    #[method(public)]
    async fn set_material(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: ClassInstanceRef<Material>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Appearance::setMaterial({this:?}, {value:?})");

        jvm.put_field(
            &this,
            "javax/microedition/m3g/Appearance",
            "material",
            "Ljavax/microedition/m3g/Material;",
            value,
        )
        .await
    }

    #[method(public)]
    async fn get_material(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Material>> {
        tracing::debug!("javax.microedition.m3g.Appearance::getMaterial({this:?})");

        jvm.get_field(
            &this,
            "javax/microedition/m3g/Appearance",
            "material",
            "Ljavax/microedition/m3g/Material;",
        )
        .await
    }

    #[method(public)]
    async fn set_polygon_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: ClassInstanceRef<PolygonMode>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Appearance::setPolygonMode({this:?}, {value:?})");

        jvm.put_field(
            &this,
            "javax/microedition/m3g/Appearance",
            "polygonMode",
            "Ljavax/microedition/m3g/PolygonMode;",
            value,
        )
        .await
    }

    #[method(public)]
    async fn get_polygon_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<PolygonMode>> {
        tracing::debug!("javax.microedition.m3g.Appearance::getPolygonMode({this:?})");

        jvm.get_field(
            &this,
            "javax/microedition/m3g/Appearance",
            "polygonMode",
            "Ljavax/microedition/m3g/PolygonMode;",
        )
        .await
    }

    #[method(public)]
    async fn get_layer(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Appearance::getLayer({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Appearance", "layer", "I").await
    }
}
