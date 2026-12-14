use alloc::{sync::Arc, vec::Vec};

use jvm::{ClassInstance, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::Object;

use wie_backend::canvas::{ArgbPixel, Color, PixelType};
use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::Image;

// class javax.microedition.m3g.Image2D
#[java_class(name = "javax/microedition/m3g/Image2D", extends = "javax/microedition/m3g/Object3D", public)]
pub struct Image2D {
    #[field(public, static, final)]
    ALPHA: i32,
    #[field(public, static, final)]
    LUMINANCE: i32,
    #[field(public, static, final)]
    LUMINANCE_ALPHA: i32,
    #[field(public, static, final)]
    RGB: i32,
    #[field(public, static, final)]
    RGBA: i32,
    #[field(private)]
    format: i32,
    #[field(private)]
    image: ClassInstanceRef<Image>,
    #[field(private)]
    mutable: bool,
}

#[java_methods]
impl Image2D {
    pub const ALPHA: i32 = 96;
    pub const LUMINANCE: i32 = 97;
    pub const LUMINANCE_ALPHA: i32 = 98;
    pub const RGB: i32 = 99;
    pub const RGBA: i32 = 100;

    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Image2D::<clinit>()");

        jvm.put_static_field("javax/microedition/m3g/Image2D", "ALPHA", "I", Self::ALPHA).await?;
        jvm.put_static_field("javax/microedition/m3g/Image2D", "LUMINANCE", "I", Self::LUMINANCE)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Image2D", "LUMINANCE_ALPHA", "I", Self::LUMINANCE_ALPHA)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Image2D", "RGB", "I", Self::RGB).await?;
        jvm.put_static_field("javax/microedition/m3g/Image2D", "RGBA", "I", Self::RGBA).await?;
        Ok(())
    }

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, format: i32, image: ClassInstanceRef<Object>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Image2D::<init>({this:?}, {format}, {image:?})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await?;
        if image.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "image").await);
        }
        if !(Self::ALPHA..=Self::RGBA).contains(&format) || !jvm.is_instance(&**image, "javax/microedition/lcdui/Image") {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "image or format").await);
        }
        let image = ClassInstanceRef::<Image>::from(image.instance);
        let mutable: bool = jvm
            .invoke_virtual(&image, "javax/microedition/lcdui/Image", "isMutable", "()Z", ())
            .await?;
        let source = Image::image(jvm, &image).await?;
        let mut pixels = Vec::new();
        for pixel in source.colors() {
            let l = ((pixel.r as u16 + pixel.g as u16 + pixel.b as u16) / 3) as u8;
            let a = if mutable { 255 } else { pixel.a };
            let converted = match format {
                Self::ALPHA => Color {
                    a: if mutable { l } else { a },
                    r: 255,
                    g: 255,
                    b: 255,
                },
                Self::LUMINANCE | Self::LUMINANCE_ALPHA => Color {
                    a: if format == Self::LUMINANCE { 255 } else { a },
                    r: l,
                    g: l,
                    b: l,
                },
                Self::RGB => Color { a: 255, ..pixel },
                _ => Color { a, ..pixel },
            };
            pixels.push(ArgbPixel::from_color(converted) as i32);
        }
        Self::store_pixels(jvm, &this, format, source.width() as i32, source.height() as i32, pixels).await
    }

    pub async fn from_pixels(jvm: &Jvm, format: i32, width: i32, height: i32, pixels: Vec<i32>) -> JvmResult<Arc<dyn ClassInstance>> {
        let image = jvm.instantiate_class("javax/microedition/m3g/Image2D").await?;
        let _: () = jvm.invoke_special(&image, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await?;
        Self::store_pixels(jvm, &image, format, width, height, pixels).await?;
        Ok(image)
    }

    async fn store_pixels(jvm: &Jvm, this: &Arc<dyn ClassInstance>, format: i32, width: i32, height: i32, pixels: Vec<i32>) -> JvmResult<()> {
        let rgb = jvm.instantiate_array("I", pixels.len()).await?;
        jvm.store_array(&rgb, 0, pixels).await?;
        let copy: ClassInstanceRef<Image> = jvm
            .invoke_static(
                "javax/microedition/lcdui/Image",
                "createRGBImage",
                "([IIIZ)Ljavax/microedition/lcdui/Image;",
                (rgb, width, height, true),
            )
            .await?;
        jvm.put_field(this, "javax/microedition/m3g/Image2D", "format", "I", format).await?;
        jvm.put_field(this, "javax/microedition/m3g/Image2D", "image", "Ljavax/microedition/lcdui/Image;", copy)
            .await
    }

    #[method(constructor, public)]
    async fn init_mutable(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, format: i32, width: i32, height: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Image2D::<init>({this:?}, {format}, {width}, {height})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await?;
        if !(Self::ALPHA..=Self::RGBA).contains(&format) || width <= 0 || height <= 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "image format or size").await);
        }
        if width.checked_mul(height).and_then(|n| n.checked_mul(4)).is_none() {
            return Err(jvm.exception("java/lang/OutOfMemoryError", "image exceeds byte array capacity").await);
        }
        let image: ClassInstanceRef<Image> = jvm
            .invoke_static(
                "javax/microedition/lcdui/Image",
                "createImage",
                "(II)Ljavax/microedition/lcdui/Image;",
                (width, height),
            )
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Image2D", "format", "I", format).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Image2D", "mutable", "Z", true).await?;
        jvm.put_field(
            &this,
            "javax/microedition/m3g/Image2D",
            "image",
            "Ljavax/microedition/lcdui/Image;",
            image,
        )
        .await
    }

    #[method(public)]
    async fn get_format(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Image2D::getFormat({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Image2D", "format", "I").await
    }

    #[method(public)]
    async fn is_mutable(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.m3g.Image2D::isMutable({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Image2D", "mutable", "Z").await
    }

    #[method(public)]
    async fn get_width(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Image2D::getWidth({this:?})");

        let (_, image) = Self::storage(jvm, &this).await?;
        jvm.invoke_virtual(&image, "javax/microedition/lcdui/Image", "getWidth", "()I", ()).await
    }

    #[method(public)]
    async fn get_height(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Image2D::getHeight({this:?})");

        let (_, image) = Self::storage(jvm, &this).await?;
        jvm.invoke_virtual(&image, "javax/microedition/lcdui/Image", "getHeight", "()I", ()).await
    }

    pub async fn storage(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<(i32, ClassInstanceRef<Image>)> {
        let format = jvm.get_field(this, "javax/microedition/m3g/Image2D", "format", "I").await?;
        let image = jvm
            .get_field(this, "javax/microedition/m3g/Image2D", "image", "Ljavax/microedition/lcdui/Image;")
            .await?;
        Ok((format, image))
    }
}
