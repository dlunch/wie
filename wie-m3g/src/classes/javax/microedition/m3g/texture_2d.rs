use alloc::{collections::BTreeMap, sync::Arc};

use glam::Vec4;
use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::{
    canvas::{ArgbPixel, Color, PixelType},
    render::rasterizer::{Combine, Texture, Wrap},
};
use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::Image;

use crate::classes::javax::microedition::m3g::Image2D;

// class javax.microedition.m3g.Texture2D
#[java_class(name = "javax/microedition/m3g/Texture2D", extends = "javax/microedition/m3g/Transformable", public)]
pub struct Texture2D {
    #[field(public, static, final)]
    FILTER_BASE_LEVEL: i32,
    #[field(public, static, final)]
    FILTER_LINEAR: i32,
    #[field(public, static, final)]
    FILTER_NEAREST: i32,
    #[field(public, static, final)]
    FUNC_ADD: i32,
    #[field(public, static, final)]
    FUNC_BLEND: i32,
    #[field(public, static, final)]
    FUNC_DECAL: i32,
    #[field(public, static, final)]
    FUNC_MODULATE: i32,
    #[field(public, static, final)]
    FUNC_REPLACE: i32,
    #[field(public, static, final)]
    WRAP_CLAMP: i32,
    #[field(public, static, final)]
    WRAP_REPEAT: i32,
    #[field(private)]
    image: ClassInstanceRef<Image2D>,
    #[field(private)]
    wrapS: i32,
    #[field(private)]
    wrapT: i32,
    #[field(private)]
    levelFilter: i32,
    #[field(private)]
    imageFilter: i32,
    #[field(private)]
    blending: i32,
    #[field(private)]
    blendColor: i32,
}

#[java_methods]
impl Texture2D {
    pub const MAX_DIMENSION: i32 = 4096;
    const FILTER_BASE_LEVEL: i32 = 208;
    const FILTER_LINEAR: i32 = 209;
    const FILTER_NEAREST: i32 = 210;
    const FUNC_ADD: i32 = 224;
    const FUNC_BLEND: i32 = 225;
    const FUNC_DECAL: i32 = 226;
    const FUNC_MODULATE: i32 = 227;
    const FUNC_REPLACE: i32 = 228;
    const WRAP_CLAMP: i32 = 240;
    const WRAP_REPEAT: i32 = 241;

    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Texture2D::<clinit>()");

        jvm.put_static_field("javax/microedition/m3g/Texture2D", "FILTER_BASE_LEVEL", "I", Self::FILTER_BASE_LEVEL)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Texture2D", "FILTER_LINEAR", "I", Self::FILTER_LINEAR)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Texture2D", "FILTER_NEAREST", "I", Self::FILTER_NEAREST)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Texture2D", "FUNC_ADD", "I", Self::FUNC_ADD)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Texture2D", "FUNC_BLEND", "I", Self::FUNC_BLEND)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Texture2D", "FUNC_DECAL", "I", Self::FUNC_DECAL)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Texture2D", "FUNC_MODULATE", "I", Self::FUNC_MODULATE)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Texture2D", "FUNC_REPLACE", "I", Self::FUNC_REPLACE)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Texture2D", "WRAP_CLAMP", "I", Self::WRAP_CLAMP)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Texture2D", "WRAP_REPEAT", "I", Self::WRAP_REPEAT)
            .await?;
        Ok(())
    }

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, image: ClassInstanceRef<Image2D>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Texture2D::<init>({this:?}, {image:?})");

        let _: () = jvm
            .invoke_special(&this, "javax/microedition/m3g/Transformable", "<init>", "()V", ())
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Texture2D", "wrapS", "I", Self::WRAP_REPEAT)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Texture2D", "wrapT", "I", Self::WRAP_REPEAT)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Texture2D", "levelFilter", "I", Self::FILTER_BASE_LEVEL)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Texture2D", "imageFilter", "I", Self::FILTER_NEAREST)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Texture2D", "blending", "I", Self::FUNC_MODULATE)
            .await?;
        jvm.invoke_virtual(
            &this,
            "javax/microedition/m3g/Texture2D",
            "setImage",
            "(Ljavax/microedition/m3g/Image2D;)V",
            (image,),
        )
        .await
    }

    #[method(public)]
    async fn set_image(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, image: ClassInstanceRef<Image2D>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Texture2D::setImage({this:?}, {image:?})");

        if image.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "image").await);
        }
        let (_, source) = Image2D::storage(jvm, &image).await?;
        let pixels = Image::pixel_buffer(jvm, &source).await?;
        if ![pixels.width, pixels.height]
            .into_iter()
            .all(|n| (n as u32).is_power_of_two() && n <= Self::MAX_DIMENSION)
        {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "texture size").await);
        }
        jvm.put_field(
            &this,
            "javax/microedition/m3g/Texture2D",
            "image",
            "Ljavax/microedition/m3g/Image2D;",
            image,
        )
        .await
    }

    #[method(public)]
    async fn get_image(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Image2D>> {
        tracing::debug!("javax.microedition.m3g.Texture2D::getImage({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Texture2D", "image", "Ljavax/microedition/m3g/Image2D;")
            .await
    }

    #[method(public)]
    async fn set_filtering(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, level_filter: i32, image_filter: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Texture2D::setFiltering({this:?}, {level_filter}, {image_filter})");

        if !matches!(level_filter, Self::FILTER_BASE_LEVEL | Self::FILTER_NEAREST | Self::FILTER_LINEAR)
            || !matches!(image_filter, Self::FILTER_NEAREST | Self::FILTER_LINEAR)
        {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "texture filter").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/Texture2D", "levelFilter", "I", level_filter)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Texture2D", "imageFilter", "I", image_filter)
            .await
    }

    #[method(public)]
    async fn set_wrapping(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, wrap_s: i32, wrap_t: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Texture2D::setWrapping({this:?}, {wrap_s}, {wrap_t})");

        if !matches!(wrap_s, Self::WRAP_REPEAT | Self::WRAP_CLAMP) || !matches!(wrap_t, Self::WRAP_REPEAT | Self::WRAP_CLAMP) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "texture wrap").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/Texture2D", "wrapS", "I", wrap_s).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Texture2D", "wrapT", "I", wrap_t).await
    }

    #[method(public)]
    async fn set_blending(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, func: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Texture2D::setBlending({this:?}, {func})");

        if !matches!(
            func,
            Self::FUNC_ADD | Self::FUNC_BLEND | Self::FUNC_DECAL | Self::FUNC_REPLACE | Self::FUNC_MODULATE
        ) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "texture function").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/Texture2D", "blending", "I", func).await
    }

    #[method(public)]
    async fn set_blend_color(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, rgb: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Texture2D::setBlendColor({this:?}, {rgb})");

        jvm.put_field(&this, "javax/microedition/m3g/Texture2D", "blendColor", "I", rgb & 0xffffff)
            .await
    }

    pub async fn texture(jvm: &Jvm, this: &ClassInstanceRef<Self>, images: &mut BTreeMap<usize, Arc<[Color]>>) -> JvmResult<Texture> {
        let image: ClassInstanceRef<Image2D> = jvm
            .get_field(this, "javax/microedition/m3g/Texture2D", "image", "Ljavax/microedition/m3g/Image2D;")
            .await?;
        let mut texture = Image2D::texture(jvm, &image, images).await?;
        let wrap = |mode: i32| if mode == Self::WRAP_CLAMP { Wrap::Clamp } else { Wrap::Repeat };
        texture.combine = match jvm.get_field::<i32>(this, "javax/microedition/m3g/Texture2D", "blending", "I").await? {
            Self::FUNC_REPLACE => Combine::Replace,
            Self::FUNC_ADD => Combine::Add,
            Self::FUNC_DECAL => Combine::Decal,
            Self::FUNC_BLEND => {
                let rgb: i32 = jvm.get_field(this, "javax/microedition/m3g/Texture2D", "blendColor", "I").await?;
                Combine::Blend(Vec4::from(ArgbPixel::to_color(rgb as u32)).truncate())
            }
            _ => Combine::Modulate,
        };
        texture.wrap_s = wrap(jvm.get_field(this, "javax/microedition/m3g/Texture2D", "wrapS", "I").await?);
        texture.wrap_t = wrap(jvm.get_field(this, "javax/microedition/m3g/Texture2D", "wrapT", "I").await?);
        Ok(texture)
    }

    #[method(public)]
    async fn get_level_filter(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Texture2D::getLevelFilter({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Texture2D", "levelFilter", "I").await
    }

    #[method(public)]
    async fn get_image_filter(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Texture2D::getImageFilter({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Texture2D", "imageFilter", "I").await
    }

    #[method(public)]
    async fn get_wrapping_s(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Texture2D::getWrappingS({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Texture2D", "wrapS", "I").await
    }

    #[method(public)]
    async fn get_wrapping_t(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Texture2D::getWrappingT({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Texture2D", "wrapT", "I").await
    }

    #[method(public)]
    async fn get_blending(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Texture2D::getBlending({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Texture2D", "blending", "I").await
    }

    #[method(public)]
    async fn get_blend_color(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Texture2D::getBlendColor({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Texture2D", "blendColor", "I").await
    }
}
