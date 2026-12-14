use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::{
    canvas::{ArgbPixel, PixelType},
    render::target::Target,
};
use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::Image;

use crate::classes::javax::microedition::m3g::Image2D;

// class javax.microedition.m3g.Background
#[java_class(name = "javax/microedition/m3g/Background", extends = "javax/microedition/m3g/Object3D", public)]
pub struct Background {
    #[field(public, static, final)]
    BORDER: i32,
    #[field(public, static, final)]
    REPEAT: i32,
    #[field(private)]
    color: i32,
    #[field(private)]
    colorClear: bool,
    #[field(private)]
    depthClear: bool,
    #[field(private)]
    image: ClassInstanceRef<Image2D>,
    #[field(private)]
    modeX: i32,
    #[field(private)]
    modeY: i32,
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
impl Background {
    const BORDER: i32 = 32;
    const REPEAT: i32 = 33;

    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Background::<clinit>()");

        jvm.put_static_field("javax/microedition/m3g/Background", "BORDER", "I", Self::BORDER)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Background", "REPEAT", "I", Self::REPEAT)
            .await?;
        Ok(())
    }

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Background::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Background", "modeX", "I", Self::BORDER)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Background", "modeY", "I", Self::BORDER)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Background", "colorClear", "Z", true).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Background", "depthClear", "Z", true).await
    }

    #[method(public)]
    async fn set_color(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, argb: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Background::setColor({this:?}, {argb})");

        jvm.put_field(&this, "javax/microedition/m3g/Background", "color", "I", argb).await
    }

    #[method(public)]
    async fn set_color_clear_enable(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, enable: bool) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Background::setColorClearEnable({this:?}, {enable})");

        jvm.put_field(&this, "javax/microedition/m3g/Background", "colorClear", "Z", enable).await
    }

    #[method(public)]
    async fn set_depth_clear_enable(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, enable: bool) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Background::setDepthClearEnable({this:?}, {enable})");

        jvm.put_field(&this, "javax/microedition/m3g/Background", "depthClear", "Z", enable).await
    }

    #[method(public)]
    async fn get_image(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Image2D>> {
        tracing::debug!("javax.microedition.m3g.Background::getImage({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Background", "image", "Ljavax/microedition/m3g/Image2D;")
            .await
    }

    #[method(public)]
    async fn set_image(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, image: ClassInstanceRef<Image2D>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Background::setImage({this:?}, {image:?})");

        let (width, height) = if image.is_null() {
            (0, 0)
        } else {
            let (format, source) = Image2D::storage(jvm, &image).await?;
            if !matches!(format, Image2D::RGB | Image2D::RGBA) {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "background format").await);
            }
            let pixels = Image::pixel_buffer(jvm, &source).await?;
            (pixels.width, pixels.height)
        };
        jvm.put_field(
            &this,
            "javax/microedition/m3g/Background",
            "image",
            "Ljavax/microedition/m3g/Image2D;",
            image,
        )
        .await?;
        jvm.invoke_virtual(&this, "javax/microedition/m3g/Background", "setCrop", "(IIII)V", (0, 0, width, height))
            .await
    }

    #[method(public)]
    async fn set_image_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, mode_x: i32, mode_y: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Background::setImageMode({this:?}, {mode_x}, {mode_y})");

        if !matches!(mode_x, Self::BORDER | Self::REPEAT) || !matches!(mode_y, Self::BORDER | Self::REPEAT) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "background mode").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/Background", "modeX", "I", mode_x).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Background", "modeY", "I", mode_y).await
    }

    #[method(public)]
    async fn set_crop(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32, width: i32, height: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Background::setCrop({this:?}, {x}, {y}, {width}, {height})");

        if width < 0 || height < 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "crop dimensions").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/Background", "cropX", "I", x).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Background", "cropY", "I", y).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Background", "cropWidth", "I", width).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Background", "cropHeight", "I", height).await
    }

    #[method(public)]
    async fn get_crop_x(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Background::getCropX({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Background", "cropX", "I").await
    }

    #[method(public)]
    async fn get_crop_y(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Background::getCropY({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Background", "cropY", "I").await
    }

    pub async fn clear(jvm: &Jvm, this: &ClassInstanceRef<Self>, target: &mut Target<'_>, format: i32, format_error: &str) -> JvmResult<()> {
        if this.is_null() {
            target.clear(Some(|_, _| ArgbPixel::to_color(0)), true);
            return Ok(());
        }
        let color = ArgbPixel::to_color(jvm.get_field::<i32>(this, "javax/microedition/m3g/Background", "color", "I").await? as u32);
        let color_clear: bool = jvm.get_field(this, "javax/microedition/m3g/Background", "colorClear", "Z").await?;
        let depth_clear: bool = jvm.get_field(this, "javax/microedition/m3g/Background", "depthClear", "Z").await?;
        let image: ClassInstanceRef<Image2D> = jvm
            .get_field(this, "javax/microedition/m3g/Background", "image", "Ljavax/microedition/m3g/Image2D;")
            .await?;
        if image.is_null() {
            target.clear(color_clear.then_some(|_, _| color), depth_clear);
            return Ok(());
        }
        let (image_format, source) = Image2D::storage(jvm, &image).await?;
        if format != image_format {
            return Err(jvm.exception(format_error, "background format").await);
        }
        let crop_width: i32 = jvm.get_field(this, "javax/microedition/m3g/Background", "cropWidth", "I").await?;
        let crop_height: i32 = jvm.get_field(this, "javax/microedition/m3g/Background", "cropHeight", "I").await?;
        if !color_clear || crop_width == 0 || crop_height == 0 {
            target.clear(color_clear.then_some(|_, _| color), depth_clear);
            return Ok(());
        }
        let crop_x: i32 = jvm.get_field(this, "javax/microedition/m3g/Background", "cropX", "I").await?;
        let crop_y: i32 = jvm.get_field(this, "javax/microedition/m3g/Background", "cropY", "I").await?;
        let mode_x: i32 = jvm.get_field(this, "javax/microedition/m3g/Background", "modeX", "I").await?;
        let mode_y: i32 = jvm.get_field(this, "javax/microedition/m3g/Background", "modeY", "I").await?;
        let source = Image::image(jvm, &source).await?;
        let pixels = source.colors();
        // Map the centre of viewport pixel `position` into the crop window.
        let sample = |position: i32, viewport_size: u32, crop_start: i32, crop_size: i32, image_size: u32, mode: i32| {
            let coordinate = crop_start as i64 + (2 * position as i64 + 1) * crop_size as i64 / (2 * viewport_size as i64);
            if mode == Self::REPEAT {
                Some(coordinate.rem_euclid(image_size as i64) as usize)
            } else {
                (0..image_size as i64).contains(&coordinate).then_some(coordinate as usize)
            }
        };
        let viewport = target.viewport;
        target.clear(
            Some(|x, y| {
                let sx = sample(x, viewport.width, crop_x, crop_width, source.width(), mode_x);
                let sy = sample(y, viewport.height, crop_y, crop_height, source.height(), mode_y);
                match (sx, sy) {
                    (Some(sx), Some(sy)) => pixels[sy * source.width() as usize + sx],
                    _ => color,
                }
            }),
            depth_clear,
        );
        Ok(())
    }

    #[method(public)]
    async fn is_color_clear_enabled(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.m3g.Background::isColorClearEnabled({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Background", "colorClear", "Z").await
    }

    #[method(public)]
    async fn is_depth_clear_enabled(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.m3g.Background::isDepthClearEnabled({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Background", "depthClear", "Z").await
    }

    #[method(public)]
    async fn get_color(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Background::getColor({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Background", "color", "I").await
    }

    #[method(public)]
    async fn get_image_mode_x(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Background::getImageModeX({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Background", "modeX", "I").await
    }

    #[method(public)]
    async fn get_image_mode_y(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Background::getImageModeY({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Background", "modeY", "I").await
    }

    #[method(public)]
    async fn get_crop_width(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Background::getCropWidth({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Background", "cropWidth", "I").await
    }

    #[method(public)]
    async fn get_crop_height(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Background::getCropHeight({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Background", "cropHeight", "I").await
    }
}
