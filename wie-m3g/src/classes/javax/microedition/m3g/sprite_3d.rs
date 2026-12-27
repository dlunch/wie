use alloc::{collections::BTreeMap, sync::Arc};

use glam::{Mat4, Vec2};
use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::{canvas::Color, render::texture::Texture};
use wie_jvm_support::WieJvmContext;
use wie_m3g_core::geometry::SpriteQuad;

use crate::classes::javax::microedition::m3g::{Appearance, Image2D};

// class javax.microedition.m3g.Sprite3D
#[java_class(name = "javax/microedition/m3g/Sprite3D", extends = "javax/microedition/m3g/Node", public)]
pub struct Sprite3D {
    #[field(private)]
    scaled: bool,
    #[field(private)]
    image: ClassInstanceRef<Image2D>,
    #[field(private)]
    appearance: ClassInstanceRef<Appearance>,
    #[field(private)]
    cropX: i32,
    #[field(private)]
    cropY: i32,
    #[field(private)]
    cropWidth: i32,
    #[field(private)]
    cropHeight: i32,
}

#[java_methods]
impl Sprite3D {
    pub const MAX_CROP: i32 = 256;

    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        scaled: bool,
        image: ClassInstanceRef<Image2D>,
        appearance: ClassInstanceRef<Appearance>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Sprite3D::<init>({this:?}, {scaled}, {image:?}, {appearance:?})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Node", "<init>", "()V", ()).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Sprite3D", "scaled", "Z", scaled).await?;
        jvm.put_field(
            &this,
            "javax/microedition/m3g/Sprite3D",
            "appearance",
            "Ljavax/microedition/m3g/Appearance;",
            appearance,
        )
        .await?;
        jvm.invoke_special(
            &this,
            "javax/microedition/m3g/Sprite3D",
            "setImage",
            "(Ljavax/microedition/m3g/Image2D;)V",
            (image,),
        )
        .await
    }

    #[method(public)]
    async fn is_scaled(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.m3g.Sprite3D::isScaled({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Sprite3D", "scaled", "Z").await
    }

    #[method(public)]
    async fn set_appearance(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        appearance: ClassInstanceRef<Appearance>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Sprite3D::setAppearance({this:?}, {appearance:?})");

        jvm.put_field(
            &this,
            "javax/microedition/m3g/Sprite3D",
            "appearance",
            "Ljavax/microedition/m3g/Appearance;",
            appearance,
        )
        .await
    }

    #[method(public)]
    async fn get_appearance(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Appearance>> {
        tracing::debug!("javax.microedition.m3g.Sprite3D::getAppearance({this:?})");

        jvm.get_field(
            &this,
            "javax/microedition/m3g/Sprite3D",
            "appearance",
            "Ljavax/microedition/m3g/Appearance;",
        )
        .await
    }

    #[method(public)]
    async fn set_image(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, image: ClassInstanceRef<Image2D>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Sprite3D::setImage({this:?}, {image:?})");

        if image.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "image").await);
        }
        let width: i32 = jvm
            .invoke_virtual(&image, "javax/microedition/m3g/Image2D", "getWidth", "()I", ())
            .await?;
        let height: i32 = jvm
            .invoke_virtual(&image, "javax/microedition/m3g/Image2D", "getHeight", "()I", ())
            .await?;
        jvm.put_field(
            &this,
            "javax/microedition/m3g/Sprite3D",
            "image",
            "Ljavax/microedition/m3g/Image2D;",
            image,
        )
        .await?;
        jvm.invoke_special(
            &this,
            "javax/microedition/m3g/Sprite3D",
            "setCrop",
            "(IIII)V",
            (0, 0, width.min(Self::MAX_CROP), height.min(Self::MAX_CROP)),
        )
        .await
    }

    #[method(public)]
    async fn get_image(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Image2D>> {
        tracing::debug!("javax.microedition.m3g.Sprite3D::getImage({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Sprite3D", "image", "Ljavax/microedition/m3g/Image2D;")
            .await
    }

    #[method(public)]
    async fn set_crop(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32, width: i32, height: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Sprite3D::setCrop({this:?}, {x}, {y}, {width}, {height})");

        if width.unsigned_abs() > Self::MAX_CROP as u32 || height.unsigned_abs() > Self::MAX_CROP as u32 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "crop size").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/Sprite3D", "cropX", "I", x).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Sprite3D", "cropY", "I", y).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Sprite3D", "cropWidth", "I", width).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Sprite3D", "cropHeight", "I", height).await
    }

    #[method(public)]
    async fn get_crop_x(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Sprite3D::getCropX({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Sprite3D", "cropX", "I").await
    }

    #[method(public)]
    async fn get_crop_y(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Sprite3D::getCropY({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Sprite3D", "cropY", "I").await
    }

    #[method(public)]
    async fn get_crop_width(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Sprite3D::getCropWidth({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Sprite3D", "cropWidth", "I").await
    }

    #[method(public)]
    async fn get_crop_height(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Sprite3D::getCropHeight({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Sprite3D", "cropHeight", "I").await
    }

    pub async fn quad(
        jvm: &Jvm,
        this: &ClassInstanceRef<Self>,
        model_view: Mat4,
        projection: Mat4,
        viewport_size: Option<Vec2>,
        images: &mut BTreeMap<usize, Arc<[Color]>>,
    ) -> JvmResult<Option<(SpriteQuad, Texture)>> {
        let scaled: bool = jvm.get_field(this, "javax/microedition/m3g/Sprite3D", "scaled", "Z").await?;
        // Unscaled sprites are sized in viewport pixels, so picking, which has no viewport, skips them.
        if !scaled && viewport_size.is_none() {
            return Ok(None);
        }
        let unscaled_viewport = if scaled { None } else { viewport_size };
        let crop_x: i32 = jvm.get_field(this, "javax/microedition/m3g/Sprite3D", "cropX", "I").await?;
        let crop_y: i32 = jvm.get_field(this, "javax/microedition/m3g/Sprite3D", "cropY", "I").await?;
        let crop_width: i32 = jvm.get_field(this, "javax/microedition/m3g/Sprite3D", "cropWidth", "I").await?;
        let crop_height: i32 = jvm.get_field(this, "javax/microedition/m3g/Sprite3D", "cropHeight", "I").await?;
        let image = jvm
            .get_field(this, "javax/microedition/m3g/Sprite3D", "image", "Ljavax/microedition/m3g/Image2D;")
            .await?;
        let texture = Image2D::texture(jvm, &image, images).await?;
        let quad = SpriteQuad::project(
            model_view,
            projection,
            unscaled_viewport,
            Vec2::new(crop_x as f32, crop_y as f32),
            Vec2::new(crop_width as f32, crop_height as f32),
            Vec2::new(texture.width as f32, texture.height as f32),
        );
        Ok(quad.map(|quad| (quad, texture)))
    }
}
