use alloc::vec::Vec;

use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::canvas::{Canvas, Clip, Color, PixelType, Rgb8Pixel};
use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::{Graphics, Image};

// class mmpp.microedition.lcdui.GraphicsX
#[java_class(name = "mmpp/microedition/lcdui/GraphicsX", extends = "javax/microedition/lcdui/Graphics", public)]
pub struct GraphicsX {
    #[field(public, static)]
    DEFAULT_ALPHA: i32,
}

#[java_methods]
impl GraphicsX {
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.GraphicsX::<clinit>()");

        jvm.put_static_field("mmpp/microedition/lcdui/GraphicsX", "DEFAULT_ALPHA", "I", 256).await
    }

    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, image: ClassInstanceRef<Image>) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.GraphicsX::<init>({this:?}, {image:?})");

        jvm.invoke_special(
            &this,
            "javax/microedition/lcdui/Graphics",
            "<init>",
            "(Ljavax/microedition/lcdui/Image;)V",
            (image,),
        )
        .await
    }

    #[method(protected)]
    async fn reset(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.GraphicsX::reset({this:?})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/lcdui/Graphics", "reset", "()V", ()).await?;
        let alpha: i32 = jvm.get_static_field("mmpp/microedition/lcdui/GraphicsX", "DEFAULT_ALPHA", "I").await?;
        jvm.invoke_virtual(&this, "mmpp/microedition/lcdui/GraphicsX", "setAlpha", "(I)V", (alpha,))
            .await
    }

    #[method(public)]
    async fn capture(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<ClassInstanceRef<Image>> {
        tracing::debug!("mmpp.microedition.lcdui.GraphicsX::capture({this:?}, {x}, {y}, {width}, {height})");

        let mut graphics = this.instance.into();
        let region = Self::read_region(jvm, &graphics, x, y, width, height).await?;
        let image = Graphics::image(jvm, &mut graphics).await?;
        jvm.invoke_static(
            "javax/microedition/lcdui/Image",
            "createImage",
            "(Ljavax/microedition/lcdui/Image;IIIII)Ljavax/microedition/lcdui/Image;",
            (image, region.x, region.y, width, height, 0),
        )
        .await
    }

    #[method(name = "setXORMode", public)]
    async fn set_xor_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, rgb: i32) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.GraphicsX::setXORMode({this:?}, {rgb})");

        let alpha: i32 = jvm.get_static_field("mmpp/microedition/lcdui/GraphicsX", "DEFAULT_ALPHA", "I").await?;
        let _: () = jvm
            .invoke_virtual(&this, "mmpp/microedition/lcdui/GraphicsX", "setAlpha", "(I)V", (alpha,))
            .await?;
        jvm.put_field(&this, "javax/microedition/lcdui/Graphics", "xorColor", "I", rgb).await?;
        jvm.put_field(&this, "javax/microedition/lcdui/Graphics", "xorMode", "Z", true).await
    }

    #[method(public)]
    async fn set_paint_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.GraphicsX::setPaintMode({this:?})");

        jvm.put_field(&this, "javax/microedition/lcdui/Graphics", "xorMode", "Z", false).await
    }

    #[method(public)]
    async fn set_alpha(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, alpha: i32) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.GraphicsX::setAlpha({this:?}, {alpha})");

        if !(0..=256).contains(&alpha) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "alpha outside 0..256").await);
        }
        jvm.put_field(&this, "javax/microedition/lcdui/Graphics", "alpha", "I", alpha).await
    }

    #[method(public)]
    async fn get_pixel(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32) -> JvmResult<i32> {
        tracing::debug!("mmpp.microedition.lcdui.GraphicsX::getPixel({this:?}, {x}, {y})");

        let mut graphics = this.instance.into();
        let region = Self::read_region(jvm, &graphics, x, y, 1, 1).await?;
        let canvas = Graphics::canvas(jvm, &mut graphics).await?;
        let Some(color) = canvas.get_pixel(region.x, region.y) else {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "pixel outside image").await);
        };
        Ok(Rgb8Pixel::from_color(color) as i32 & 0xffffff)
    }

    #[method(public)]
    async fn set_pixel(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32, rgb: i32) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.GraphicsX::setPixel({this:?}, {x}, {y}, {rgb})");

        let mut graphics = this.instance.into();
        let (tx, ty) = Self::translation(jvm, &graphics).await?;
        let clip = Graphics::clip(jvm, &graphics).await?;
        let mut canvas = Graphics::canvas(jvm, &mut graphics).await?;
        canvas.put_pixel(x.saturating_add(tx), y.saturating_add(ty), Rgb8Pixel::to_color(rgb as u32), clip);
        Ok(())
    }

    #[method(public)]
    async fn draw_polyline(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        xs: ClassInstanceRef<Array<i32>>,
        ys: ClassInstanceRef<Array<i32>>,
        count: i32,
    ) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.GraphicsX::drawPolyline({this:?}, {xs:?}, {ys:?}, {count})");

        Self::paint_path(jvm, this, xs, ys, count, |canvas, points, color, clip| {
            canvas.draw_polyline(points, color, clip)
        })
        .await
    }

    #[method(public)]
    async fn draw_polygon(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        xs: ClassInstanceRef<Array<i32>>,
        ys: ClassInstanceRef<Array<i32>>,
        count: i32,
    ) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.GraphicsX::drawPolygon({this:?}, {xs:?}, {ys:?}, {count})");

        Self::paint_path(jvm, this, xs, ys, count, |canvas, points, color, clip| {
            canvas.draw_polygon(points, color, clip)
        })
        .await
    }

    #[method(public)]
    async fn fill_polygon(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        xs: ClassInstanceRef<Array<i32>>,
        ys: ClassInstanceRef<Array<i32>>,
        count: i32,
    ) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.GraphicsX::fillPolygon({this:?}, {xs:?}, {ys:?}, {count})");

        Self::paint_path(jvm, this, xs, ys, count, |canvas, points, color, clip| {
            canvas.fill_polygon(points, color, clip)
        })
        .await
    }

    async fn translation(jvm: &Jvm, graphics: &ClassInstanceRef<Graphics>) -> JvmResult<(i32, i32)> {
        let x = jvm
            .invoke_virtual(graphics, "javax/microedition/lcdui/Graphics", "getTranslateX", "()I", ())
            .await?;
        let y = jvm
            .invoke_virtual(graphics, "javax/microedition/lcdui/Graphics", "getTranslateY", "()I", ())
            .await?;
        Ok((x, y))
    }

    async fn read_region(jvm: &Jvm, graphics: &ClassInstanceRef<Graphics>, x: i32, y: i32, width: i32, height: i32) -> JvmResult<Clip> {
        let (tx, ty) = Self::translation(jvm, graphics).await?;
        let region = Clip {
            x: x.saturating_add(tx),
            y: y.saturating_add(ty),
            width: width as u32,
            height: height as u32,
        };
        let clipped = region.intersect(&Graphics::clip(jvm, graphics).await?);
        if width <= 0 || height <= 0 || clipped.width != region.width || clipped.height != region.height {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "empty region or outside clip").await);
        }
        Ok(region)
    }

    async fn paint_path(
        jvm: &Jvm,
        this: ClassInstanceRef<Self>,
        xs: ClassInstanceRef<Array<i32>>,
        ys: ClassInstanceRef<Array<i32>>,
        count: i32,
        draw: impl FnOnce(&mut dyn Canvas, &[(i32, i32)], Color, Clip),
    ) -> JvmResult<()> {
        if xs.is_null() || ys.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "null coordinate array").await);
        }
        let xs = jvm.load_array::<i32>(&xs, 0, count as usize).await?;
        let ys = jvm.load_array::<i32>(&ys, 0, count as usize).await?;
        let mut graphics = this.instance.into();
        let (tx, ty) = Self::translation(jvm, &graphics).await?;
        let points: Vec<_> = xs
            .into_iter()
            .zip(ys)
            .map(|(x, y)| (x.saturating_add(tx), y.saturating_add(ty)))
            .collect();
        let rgb: i32 = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "getColor", "()I", ())
            .await?;
        let clip = Graphics::clip(jvm, &graphics).await?;
        let mut canvas = Graphics::canvas(jvm, &mut graphics).await?;
        draw(&mut *canvas, &points, Rgb8Pixel::to_color(rgb as u32), clip);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;
    use jvm::{Array, ClassInstanceRef};
    use test_utils::run_jvm_test;
    use wie_midp::classes::javax::microedition::lcdui::{Graphics, Image};

    #[test]
    fn image_graphics_blends_and_captures_translated_pixels() {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]), |jvm| async move {
            Image::set_graphics_class(&jvm, "mmpp/microedition/lcdui/GraphicsX").await?;
            jvm.put_static_field("mmpp/microedition/lcdui/GraphicsX", "DEFAULT_ALPHA", "I", 128)
                .await?;
            let image: ClassInstanceRef<Image> = jvm
                .invoke_static(
                    "javax/microedition/lcdui/Image",
                    "createImage",
                    "(II)Ljavax/microedition/lcdui/Image;",
                    (3, 1),
                )
                .await?;
            let graphics: ClassInstanceRef<Graphics> = jvm
                .invoke_virtual(
                    &image,
                    "javax/microedition/lcdui/Image",
                    "getGraphics",
                    "()Ljavax/microedition/lcdui/Graphics;",
                    (),
                )
                .await?;
            assert!(jvm.is_instance(&**graphics, "mmpp/microedition/lcdui/GraphicsX"));
            let _: () = jvm
                .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "translate", "(II)V", (1, 0))
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "fillRect", "(IIII)V", (0, 0, 2, 1))
                .await?;
            let pixels: ClassInstanceRef<Array<i32>> = jvm.instantiate_array("I", 2).await?.into();
            jvm.store_array(&pixels, 0, [0x80ffffffu32 as i32]).await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics,
                    "javax/microedition/lcdui/Graphics",
                    "drawRGB",
                    "([IIIIIIIZ)V",
                    (pixels.clone(), 0, 1, 1, 0, 1, 1, true),
                )
                .await?;
            let captured: ClassInstanceRef<Image> = jvm
                .invoke_virtual(
                    &graphics,
                    "mmpp/microedition/lcdui/GraphicsX",
                    "capture",
                    "(IIII)Ljavax/microedition/lcdui/Image;",
                    (0, 0, 2, 1),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "mmpp/microedition/lcdui/GraphicsX", "setAlpha", "(I)V", (256,))
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "mmpp/microedition/lcdui/GraphicsX", "setPixel", "(III)V", (0, 0, 0x123456))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &captured,
                    "javax/microedition/lcdui/Image",
                    "getRGB",
                    "([IIIIIII)V",
                    (pixels.clone(), 0, 2, 0, 0, 2, 1),
                )
                .await?;
            assert_eq!(jvm.load_array::<i32>(&pixels, 0, 2).await?, [0xff7f7f7fu32 as i32, 0xff9f9f9fu32 as i32]);
            Ok(())
        })
        .unwrap();
    }
}
