use alloc::vec::Vec;

use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::{Graphics, Image};

use crate::classes::com::nokia::mid::ui::direct_graphics::{
    FLIP_HORIZONTAL, FLIP_VERTICAL, ROTATE_90, ROTATE_180, ROTATE_270, TYPE_INT_888_RGB, TYPE_INT_8888_ARGB, TYPE_USHORT_444_RGB,
    TYPE_USHORT_555_RGB, TYPE_USHORT_565_RGB, TYPE_USHORT_1555_ARGB, TYPE_USHORT_4444_ARGB,
};

// class net.wie.NokiaDirectGraphics
#[java_class(name = "net/wie/NokiaDirectGraphics", implements("com/nokia/mid/ui/DirectGraphics"), final)]
pub struct NokiaDirectGraphics {
    #[field(private)]
    graphics: ClassInstanceRef<Graphics>,
}

#[allow(clippy::too_many_arguments)]
#[java_methods]
impl NokiaDirectGraphics {
    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, graphics: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("net.wie.NokiaDirectGraphics::<init>({this:?}, {graphics:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        jvm.put_field(
            &this,
            "net/wie/NokiaDirectGraphics",
            "graphics",
            "Ljavax/microedition/lcdui/Graphics;",
            graphics,
        )
        .await
    }

    #[method(name = "setARGBColor", public)]
    async fn set_argb_color(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, argb: i32) -> JvmResult<()> {
        tracing::debug!("net.wie.NokiaDirectGraphics::setARGBColor({this:?}, {argb})");

        let graphics: ClassInstanceRef<Graphics> = jvm
            .get_field(&this, "net/wie/NokiaDirectGraphics", "graphics", "Ljavax/microedition/lcdui/Graphics;")
            .await?;
        // MIDP drawing uses only the RGB part of the Nokia color.
        jvm.invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "setColor", "(I)V", (argb & 0xffffff,))
            .await
    }

    #[method(public)]
    async fn get_alpha_component(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::warn!("stub net.wie.NokiaDirectGraphics::getAlphaComponent({this:?})");

        Ok(0xff)
    }

    #[method(public)]
    async fn get_native_pixel_format(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("net.wie.NokiaDirectGraphics::getNativePixelFormat({this:?})");

        Ok(TYPE_INT_8888_ARGB)
    }

    #[method(public)]
    async fn draw_image(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        image: ClassInstanceRef<Image>,
        x: i32,
        y: i32,
        anchor: i32,
        manipulation: i32,
    ) -> JvmResult<()> {
        tracing::debug!("net.wie.NokiaDirectGraphics::drawImage({this:?}, {image:?}, {x}, {y}, {anchor}, {manipulation})");

        if image.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "image is null").await);
        }
        // MIDP Sprite transforms after a counterclockwise rotation and each possible pair of Nokia flip flags.
        let transforms = match manipulation & !(FLIP_HORIZONTAL | FLIP_VERTICAL) {
            0 => [0, 2, 1, 3],
            ROTATE_90 => [6, 7, 4, 5],
            ROTATE_180 => [3, 1, 2, 0],
            ROTATE_270 => [5, 4, 7, 6],
            _ => return Err(jvm.exception("java/lang/IllegalArgumentException", "invalid manipulation").await),
        };
        let horizontal = usize::from(manipulation & FLIP_HORIZONTAL != 0);
        let vertical = usize::from(manipulation & FLIP_VERTICAL != 0);
        let transform = transforms[horizontal + 2 * vertical];
        let graphics: ClassInstanceRef<Graphics> = jvm
            .get_field(&this, "net/wie/NokiaDirectGraphics", "graphics", "Ljavax/microedition/lcdui/Graphics;")
            .await?;
        let width: i32 = jvm
            .invoke_virtual(&image, "javax/microedition/lcdui/Image", "getWidth", "()I", ())
            .await?;
        let height: i32 = jvm
            .invoke_virtual(&image, "javax/microedition/lcdui/Image", "getHeight", "()I", ())
            .await?;
        jvm.invoke_virtual(
            &graphics,
            "javax/microedition/lcdui/Graphics",
            "drawRegion",
            "(Ljavax/microedition/lcdui/Image;IIIIIIII)V",
            [
                image.into(),
                0.into(),
                0.into(),
                width.into(),
                height.into(),
                transform.into(),
                x.into(),
                y.into(),
                anchor.into(),
            ],
        )
        .await
    }

    #[method(public)]
    async fn draw_triangle(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        x3: i32,
        y3: i32,
        argb: i32,
    ) -> JvmResult<()> {
        tracing::debug!("net.wie.NokiaDirectGraphics::drawTriangle({this:?}, {x1}, {y1}, {x2}, {y2}, {x3}, {y3}, {argb})");

        Self::draw_outline(jvm, &this, &[x1, x2, x3], &[y1, y2, y3], argb).await
    }

    #[method(public)]
    async fn draw_polygon(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        xs: ClassInstanceRef<Array<i32>>,
        x_offset: i32,
        ys: ClassInstanceRef<Array<i32>>,
        y_offset: i32,
        count: i32,
        argb: i32,
    ) -> JvmResult<()> {
        tracing::debug!("net.wie.NokiaDirectGraphics::drawPolygon({this:?}, {xs:?}, {x_offset}, {ys:?}, {y_offset}, {count}, {argb})");

        if xs.is_null() || ys.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "coordinate array is null").await);
        }
        let xs = jvm.load_array(&xs, x_offset as _, count as _).await?;
        let ys = jvm.load_array(&ys, y_offset as _, count as _).await?;
        Self::draw_outline(jvm, &this, &xs, &ys, argb).await
    }

    async fn draw_outline(jvm: &Jvm, this: &ClassInstanceRef<Self>, xs: &[i32], ys: &[i32], argb: i32) -> JvmResult<()> {
        if xs.is_empty() {
            return Ok(());
        }
        let graphics: ClassInstanceRef<Graphics> = jvm
            .get_field(this, "net/wie/NokiaDirectGraphics", "graphics", "Ljavax/microedition/lcdui/Graphics;")
            .await?;
        let previous_color: i32 = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "getColor", "()I", ())
            .await?;
        let _: () = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "setColor", "(I)V", (argb & 0xffffff,))
            .await?;
        let mut previous = xs.len() - 1;
        for i in 0..xs.len() {
            let _: () = jvm
                .invoke_virtual(
                    &graphics,
                    "javax/microedition/lcdui/Graphics",
                    "drawLine",
                    "(IIII)V",
                    (xs[previous], ys[previous], xs[i], ys[i]),
                )
                .await?;
            previous = i;
        }
        jvm.invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "setColor", "(I)V", (previous_color,))
            .await
    }

    #[method(public)]
    async fn fill_triangle(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        x3: i32,
        y3: i32,
        argb: i32,
    ) -> JvmResult<()> {
        tracing::debug!("net.wie.NokiaDirectGraphics::fillTriangle({this:?}, {x1}, {y1}, {x2}, {y2}, {x3}, {y3}, {argb})");

        let graphics: ClassInstanceRef<Graphics> = jvm
            .get_field(&this, "net/wie/NokiaDirectGraphics", "graphics", "Ljavax/microedition/lcdui/Graphics;")
            .await?;
        let previous_color: i32 = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "getColor", "()I", ())
            .await?;
        let _: () = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "setColor", "(I)V", (argb & 0xffffff,))
            .await?;
        let _: () = jvm
            .invoke_virtual(
                &graphics,
                "javax/microedition/lcdui/Graphics",
                "fillTriangle",
                "(IIIIII)V",
                (x1, y1, x2, y2, x3, y3),
            )
            .await?;
        jvm.invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "setColor", "(I)V", (previous_color,))
            .await
    }

    #[method(public)]
    async fn fill_polygon(
        _: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        xs: ClassInstanceRef<Array<i32>>,
        x_offset: i32,
        ys: ClassInstanceRef<Array<i32>>,
        y_offset: i32,
        count: i32,
        argb: i32,
    ) -> JvmResult<()> {
        tracing::warn!("stub net.wie.NokiaDirectGraphics::fillPolygon({this:?}, {xs:?}, {x_offset}, {ys:?}, {y_offset}, {count}, {argb})");

        Ok(())
    }

    #[method(name = "drawPixels", public)]
    async fn draw_int_pixels(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        pixels: ClassInstanceRef<Array<i32>>,
        transparency: bool,
        offset: i32,
        stride: i32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        manipulation: i32,
        format: i32,
    ) -> JvmResult<()> {
        tracing::debug!(
            "net.wie.NokiaDirectGraphics::drawPixels({this:?}, {pixels:?}, {transparency}, {offset}, {stride}, {x}, {y}, {width}, {height}, {manipulation}, {format})"
        );

        if !matches!(format, TYPE_INT_888_RGB | TYPE_INT_8888_ARGB) || width < 0 || height < 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "invalid pixel format or size").await);
        }
        let graphics: ClassInstanceRef<Graphics> = jvm
            .get_field(&this, "net/wie/NokiaDirectGraphics", "graphics", "Ljavax/microedition/lcdui/Graphics;")
            .await?;
        let alpha = transparency && format == TYPE_INT_8888_ARGB;
        if manipulation == 0 || width == 0 || height == 0 {
            return jvm
                .invoke_virtual(
                    &graphics,
                    "javax/microedition/lcdui/Graphics",
                    "drawRGB",
                    "([IIIIIIIZ)V",
                    (pixels, offset, stride, x, y, width, height, alpha),
                )
                .await;
        }
        if pixels.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "pixels is null").await);
        }
        let mut packed = Vec::new();
        for row in 0..height {
            let start = (i64::from(offset) + i64::from(row) * i64::from(stride)) as usize;
            packed.extend(jvm.load_array::<i32>(&pixels, start, width as usize).await?);
        }
        let rgb = jvm.instantiate_array("I", packed.len()).await?;
        jvm.store_array(&rgb, 0, packed).await?;
        let image: ClassInstanceRef<Image> = jvm
            .invoke_static(
                "javax/microedition/lcdui/Image",
                "createRGBImage",
                "([IIIZ)Ljavax/microedition/lcdui/Image;",
                (rgb, width, height, alpha),
            )
            .await?;
        jvm.invoke_virtual(
            &this,
            "net/wie/NokiaDirectGraphics",
            "drawImage",
            "(Ljavax/microedition/lcdui/Image;IIII)V",
            (image, x, y, 0, manipulation),
        )
        .await
    }

    #[method(name = "getPixels", public)]
    async fn get_int_pixels(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        pixels: ClassInstanceRef<Array<i32>>,
        offset: i32,
        stride: i32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        format: i32,
    ) -> JvmResult<()> {
        tracing::debug!("net.wie.NokiaDirectGraphics::getPixels({this:?}, {pixels:?}, {offset}, {stride}, {x}, {y}, {width}, {height}, {format})");

        if !matches!(format, TYPE_INT_888_RGB | TYPE_INT_8888_ARGB) || width < 0 || height < 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "invalid pixel format or size").await);
        }
        let mut graphics: ClassInstanceRef<Graphics> = jvm
            .get_field(&this, "net/wie/NokiaDirectGraphics", "graphics", "Ljavax/microedition/lcdui/Graphics;")
            .await?;
        let image = Graphics::image(jvm, &mut graphics).await?;
        let translate_x: i32 = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "getTranslateX", "()I", ())
            .await?;
        let translate_y: i32 = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "getTranslateY", "()I", ())
            .await?;
        let _: () = jvm
            .invoke_virtual(
                &image,
                "javax/microedition/lcdui/Image",
                "getRGB",
                "([IIIIIII)V",
                (pixels.clone(), offset, stride, x + translate_x, y + translate_y, width, height),
            )
            .await?;
        if format == TYPE_INT_888_RGB && width > 0 {
            for row in 0..height {
                let start = (i64::from(offset) + i64::from(row) * i64::from(stride)) as usize;
                let mut values = jvm.load_array::<i32>(&pixels, start, width as _).await?;
                for value in &mut values {
                    *value &= 0x00ff_ffff;
                }
                jvm.store_array(&pixels, start, values).await?;
            }
        }
        Ok(())
    }

    #[method(name = "drawPixels", public)]
    async fn draw_byte_pixels(
        _: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        pixels: ClassInstanceRef<Array<i8>>,
        mask: ClassInstanceRef<Array<i8>>,
        offset: i32,
        stride: i32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        manipulation: i32,
        format: i32,
    ) -> JvmResult<()> {
        tracing::warn!(
            "stub net.wie.NokiaDirectGraphics::drawPixels({this:?}, {pixels:?}, {mask:?}, {offset}, {stride}, {x}, {y}, {width}, {height}, {manipulation}, {format})"
        );

        Ok(())
    }

    #[method(name = "getPixels", public)]
    async fn get_byte_pixels(
        _: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        pixels: ClassInstanceRef<Array<i8>>,
        mask: ClassInstanceRef<Array<i8>>,
        offset: i32,
        stride: i32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        format: i32,
    ) -> JvmResult<()> {
        tracing::warn!(
            "stub net.wie.NokiaDirectGraphics::getPixels({this:?}, {pixels:?}, {mask:?}, {offset}, {stride}, {x}, {y}, {width}, {height}, {format})"
        );

        Ok(())
    }

    #[method(name = "drawPixels", public)]
    async fn draw_short_pixels(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        pixels: ClassInstanceRef<Array<i16>>,
        transparency: bool,
        offset: i32,
        stride: i32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        manipulation: i32,
        format: i32,
    ) -> JvmResult<()> {
        tracing::debug!(
            "net.wie.NokiaDirectGraphics::drawPixels({this:?}, {pixels:?}, {transparency}, {offset}, {stride}, {x}, {y}, {width}, {height}, {manipulation}, {format})"
        );

        let Some(channels) = Self::short_format_channels(format).filter(|_| width >= 0 && height >= 0) else {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "invalid pixel format or size").await);
        };
        if pixels.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "pixels is null").await);
        }
        let mut argb = Vec::with_capacity(width as usize * height as usize);
        for row in 0..height {
            let start = (i64::from(offset) + i64::from(row) * i64::from(stride)) as usize;
            for pixel in jvm.load_array::<i16>(&pixels, start, width as usize).await? {
                let mut packed = pixel as u16 as u32;
                let mut color = 0;
                for (index, bits) in channels.into_iter().enumerate() {
                    let max = (1 << bits) - 1;
                    let channel = if bits == 0 { 0xff } else { (packed & max) * 0xff / max };
                    color |= channel << (8 * index);
                    packed >>= bits;
                }
                argb.push(color as i32);
            }
        }
        let rgb = jvm.instantiate_array("I", argb.len()).await?;
        jvm.store_array(&rgb, 0, argb).await?;
        jvm.invoke_virtual(
            &this,
            "net/wie/NokiaDirectGraphics",
            "drawPixels",
            "([IZIIIIIIII)V",
            [
                rgb.into(),
                (transparency && channels[3] != 0).into(),
                0.into(),
                width.into(),
                x.into(),
                y.into(),
                width.into(),
                height.into(),
                manipulation.into(),
                TYPE_INT_8888_ARGB.into(),
            ],
        )
        .await
    }

    #[method(name = "getPixels", public)]
    async fn get_short_pixels(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        pixels: ClassInstanceRef<Array<i16>>,
        offset: i32,
        stride: i32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        format: i32,
    ) -> JvmResult<()> {
        tracing::debug!("net.wie.NokiaDirectGraphics::getPixels({this:?}, {pixels:?}, {offset}, {stride}, {x}, {y}, {width}, {height}, {format})");

        let Some(channels) = Self::short_format_channels(format).filter(|_| width >= 0 && height >= 0) else {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "invalid pixel format or size").await);
        };
        if pixels.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "pixels is null").await);
        }
        let length = width as usize * height as usize;
        let argb = jvm.instantiate_array("I", length).await?;
        let _: () = jvm
            .invoke_virtual(
                &this,
                "net/wie/NokiaDirectGraphics",
                "getPixels",
                "([IIIIIIII)V",
                (argb.clone(), 0, width, x, y, width, height, TYPE_INT_8888_ARGB),
            )
            .await?;
        let argb = jvm.load_array::<i32>(&argb, 0, length).await?;
        for (row, colors) in argb.chunks(width.max(1) as usize).enumerate() {
            let packed: Vec<i16> = colors
                .iter()
                .map(|&color| {
                    let mut packed = 0;
                    let mut shift = 0;
                    for (index, bits) in channels.into_iter().enumerate() {
                        let channel = (color as u32 >> (8 * index)) & 0xff;
                        packed |= (channel >> (8 - bits)) << shift;
                        shift += bits;
                    }
                    packed as u16 as i16
                })
                .collect();
            let start = (i64::from(offset) + row as i64 * i64::from(stride)) as usize;
            jvm.store_array(&pixels, start, packed).await?;
        }

        Ok(())
    }

    // Channel widths of a packed short pixel, starting from blue in the least significant bits and ending with alpha.
    fn short_format_channels(format: i32) -> Option<[u32; 4]> {
        Some(match format {
            TYPE_USHORT_444_RGB => [4, 4, 4, 0],
            TYPE_USHORT_4444_ARGB => [4, 4, 4, 4],
            TYPE_USHORT_555_RGB => [5, 5, 5, 0],
            TYPE_USHORT_1555_ARGB => [5, 5, 5, 1],
            TYPE_USHORT_565_RGB => [5, 6, 5, 0],
            _ => return None,
        })
    }
}
