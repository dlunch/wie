use alloc::{collections::BTreeMap, sync::Arc, vec::Vec};

use jvm::{Array, ClassInstance, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::Object;

use wie_backend::{
    canvas::{ArgbPixel, Color, PixelType},
    render::texture::{Combine, Texture, Wrap},
};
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
            let luminance = ((pixel.r as u16 + pixel.g as u16 + pixel.b as u16) / 3) as u8;
            // MIDP images count as RGB when mutable and RGBA when immutable. RGB converts to ALPHA through luminance.
            let alpha = if mutable { 255 } else { pixel.a };
            let converted = match format {
                Self::ALPHA => Color {
                    a: if mutable { luminance } else { alpha },
                    r: 255,
                    g: 255,
                    b: 255,
                },
                Self::LUMINANCE | Self::LUMINANCE_ALPHA => Color {
                    a: if format == Self::LUMINANCE { 255 } else { alpha },
                    r: luminance,
                    g: luminance,
                    b: luminance,
                },
                Self::RGB => Color { a: 255, ..pixel },
                _ => Color { a: alpha, ..pixel },
            };
            pixels.push(ArgbPixel::from_color(converted) as i32);
        }
        Self::store_pixels(jvm, &this, format, source.width() as i32, source.height() as i32, pixels).await
    }

    #[method(constructor, public)]
    async fn init_bytes(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        format: i32,
        width: i32,
        height: i32,
        image: ClassInstanceRef<Array<i8>>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Image2D::<init>({this:?}, {format}, {width}, {height}, {image:?})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await?;
        if image.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "image").await);
        }
        let colors = Self::read_pixels(jvm, format, width, height, &image, None).await?;
        Self::store_pixels(jvm, &this, format, width, height, colors).await
    }

    #[method(constructor, public)]
    #[allow(clippy::too_many_arguments)]
    async fn init_indexed(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        format: i32,
        width: i32,
        height: i32,
        image: ClassInstanceRef<Array<i8>>,
        palette: ClassInstanceRef<Array<i8>>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Image2D::<init>({this:?}, {format}, {width}, {height}, {image:?}, {palette:?})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await?;
        if image.is_null() || palette.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "image or palette").await);
        }
        let entries: Vec<i8> = jvm.load_array(&palette, 0, jvm.array_length(&palette).await?).await?;
        let palette: Vec<u8> = entries.into_iter().map(|v| v as u8).collect();
        let colors = Self::read_pixels(jvm, format, width, height, &image, Some(&palette)).await?;
        Self::store_pixels(jvm, &this, format, width, height, colors).await
    }

    #[method(public)]
    #[allow(clippy::too_many_arguments)]
    async fn set(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        image: ClassInstanceRef<Array<i8>>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Image2D::set({this:?}, {x}, {y}, {width}, {height}, {image:?})");

        if image.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "image").await);
        }
        if !jvm.get_field::<bool>(&this, "javax/microedition/m3g/Image2D", "mutable", "Z").await? {
            return Err(jvm.exception("java/lang/IllegalStateException", "immutable image").await);
        }
        let (format, storage) = Self::storage(jvm, &this).await?;
        let buffer = Image::pixel_buffer(jvm, &storage).await?;
        if x < 0 || y < 0 || width > buffer.width - x || height > buffer.height - y {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "image region").await);
        }
        let pixels = Self::read_pixels(jvm, format, width, height, &image, None).await?;
        let mut canvas = Image::canvas(jvm, &storage).await?;
        for (row, data) in pixels.chunks_exact(width as usize).enumerate() {
            let colors: Vec<Color> = data.iter().map(|&argb| ArgbPixel::to_color(argb as u32)).collect();
            canvas.replace_row(x, y + row as i32, &colors);
        }
        Ok(())
    }

    async fn read_pixels(
        jvm: &Jvm,
        format: i32,
        width: i32,
        height: i32,
        image: &ClassInstanceRef<Array<i8>>,
        palette: Option<&[u8]>,
    ) -> JvmResult<Vec<i32>> {
        let bytes: Vec<i8> = jvm.load_array(image, 0, jvm.array_length(image).await?).await?;
        let bytes: Vec<u8> = bytes.into_iter().map(|b| b as u8).collect();
        let Some(colors) = Self::decode(format, width, height, &bytes, palette) else {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "image format, size or data").await);
        };
        Ok(colors)
    }

    pub fn decode(format: i32, width: i32, height: i32, pixels: &[u8], palette: Option<&[u8]>) -> Option<Vec<i32>> {
        let bytes_per_color = match format {
            Self::ALPHA | Self::LUMINANCE => 1,
            Self::LUMINANCE_ALPHA => 2,
            Self::RGB => 3,
            Self::RGBA => 4,
            _ => return None,
        };
        let palette = palette.map(|p| &p[..p.len().min(256 * bytes_per_color)]);
        if width <= 0 || height <= 0 || palette.is_some_and(|p| !p.len().is_multiple_of(bytes_per_color)) {
            return None;
        }
        let bytes_per_pixel = if palette.is_none() { bytes_per_color } else { 1 };
        let len = width.checked_mul(height).and_then(|n| n.checked_mul(bytes_per_pixel as i32))?;
        let pixels = pixels.get(..len as usize)?;
        let mut colors = Vec::new();
        for pixel in pixels.chunks_exact(bytes_per_pixel) {
            let pixel = if let Some(palette) = palette {
                let offset = pixel[0] as usize * bytes_per_color;
                // Unspecified entries in a short palette have undefined values.
                palette.get(offset..offset + bytes_per_color).unwrap_or(&[0; 4])
            } else {
                pixel
            };
            let argb = match format {
                Self::ALPHA => [pixel[0], 255, 255, 255],
                Self::LUMINANCE => [255, pixel[0], pixel[0], pixel[0]],
                Self::LUMINANCE_ALPHA => [pixel[1], pixel[0], pixel[0], pixel[0]],
                Self::RGB => [255, pixel[0], pixel[1], pixel[2]],
                _ => [pixel[3], pixel[0], pixel[1], pixel[2]],
            };
            colors.push(i32::from_be_bytes(argb));
        }
        Some(colors)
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

    pub async fn texture(jvm: &Jvm, image: &ClassInstanceRef<Self>, images: &mut BTreeMap<usize, Arc<[Color]>>) -> JvmResult<Texture> {
        let (format, source) = Self::storage(jvm, image).await?;
        let pixels = Image::image(jvm, &source).await?;
        Ok(Texture {
            pixels: images.entry(image.identity()).or_insert_with(|| pixels.colors().into()).clone(),
            width: pixels.width() as usize,
            height: pixels.height() as usize,
            has_color: format != Self::ALPHA,
            has_alpha: matches!(format, Self::ALPHA | Self::LUMINANCE_ALPHA | Self::RGBA),
            wrap_s: Wrap::Clamp,
            wrap_t: Wrap::Clamp,
            combine: Combine::Modulate,
        })
    }

    pub async fn storage(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<(i32, ClassInstanceRef<Image>)> {
        let format = jvm.get_field(this, "javax/microedition/m3g/Image2D", "format", "I").await?;
        let image = jvm
            .get_field(this, "javax/microedition/m3g/Image2D", "image", "Ljavax/microedition/lcdui/Image;")
            .await?;
        Ok((format, image))
    }
}
