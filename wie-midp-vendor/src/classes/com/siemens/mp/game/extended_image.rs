use alloc::{boxed::Box, vec, vec::Vec};

use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::canvas::{ArgbPixel, Canvas, Clip, Color, PixelType};
use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::Image as MidpImage;

// class com.siemens.mp.game.ExtendedImage
#[java_class(name = "com/siemens/mp/game/ExtendedImage", extends = "com/siemens/mp/misc/NativeMem", public)]
pub struct ExtendedImage {
    #[field(private)]
    image: ClassInstanceRef<MidpImage>,
    #[field(private)]
    bits: i32,
}

#[java_methods]
impl ExtendedImage {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, image: ClassInstanceRef<MidpImage>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.ExtendedImage::<init>({this:?}, {image:?})");

        let _: () = jvm.invoke_special(&this, "com/siemens/mp/misc/NativeMem", "<init>", "()V", ()).await?;
        let source = MidpImage::image(jvm, &image).await?;
        if !source.width().is_multiple_of(8) {
            return Err(jvm
                .exception("java/lang/IllegalArgumentException", "Image width must be a multiple of eight")
                .await);
        }
        let bits = if source.bytes_per_pixel() == 4 && source.colors().iter().any(|pixel| pixel.a != 255) {
            2
        } else {
            1
        };
        jvm.put_field(&mut this, "com/siemens/mp/game/ExtendedImage", "bits", "I", bits).await?;
        jvm.put_field(
            &mut this,
            "com/siemens/mp/game/ExtendedImage",
            "image",
            "Ljavax/microedition/lcdui/Image;",
            image,
        )
        .await
    }

    #[method(public)]
    async fn get_image(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<MidpImage>> {
        tracing::debug!("com.siemens.mp.game.ExtendedImage::getImage({this:?})");

        jvm.get_field(&this, "com/siemens/mp/game/ExtendedImage", "image", "Ljavax/microedition/lcdui/Image;")
            .await
    }

    #[method(public)]
    async fn get_pixel(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.game.ExtendedImage::getPixel({this:?}, {x}, {y})");

        let (canvas, bits) = image_buffer(jvm, &this).await?;
        let Some(color) = canvas.get_pixel(x, y) else {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Pixel outside image").await);
        };
        Ok(sample(color, bits) as i32)
    }

    #[method(public)]
    async fn set_pixel(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32, color: i8) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.ExtendedImage::setPixel({this:?}, {x}, {y}, {color})");

        let (mut canvas, bits) = image_buffer(jvm, &this).await?;
        canvas.write_sample(x, y, pixel(color as u8, bits), false);
        Ok(())
    }

    #[method(public)]
    async fn clear(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, color: i8) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.ExtendedImage::clear({this:?}, {color})");

        let (mut canvas, bits) = image_buffer(jvm, &this).await?;
        let clip = Clip {
            x: 0,
            y: 0,
            width: canvas.width(),
            height: canvas.height(),
        };
        canvas.fill_rect(0, 0, clip.width, clip.height, pixel(color as u8, bits), clip);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    #[method(public)]
    async fn set_pixels(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        pixels: ClassInstanceRef<Array<i8>>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.ExtendedImage::setPixels({this:?}, {pixels:?}, {x}, {y}, {width}, {height})");

        let (mut canvas, bits) = image_buffer(jvm, &this).await?;
        let count = packed_size(jvm, (canvas.width(), canvas.height()), x, y, width, height, bits).await?;
        let per_byte = 8 / bits;
        let packed: Vec<i8> = jvm.load_array(&pixels, 0, count).await?;
        for row in 0..height {
            for col in 0..width {
                let index = row as usize * (width / per_byte) as usize + (col / per_byte) as usize;
                let shift = 8 - bits * (1 + col % per_byte);
                let value = (packed[index] as u8 >> shift) & ((1 << bits) - 1);
                canvas.write_sample(x + col, y + row, pixel(value, bits), false);
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    #[method(public)]
    async fn get_pixel_bytes(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        mut pixels: ClassInstanceRef<Array<i8>>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.ExtendedImage::getPixelBytes({this:?}, {pixels:?}, {x}, {y}, {width}, {height})");

        let (canvas, bits) = image_buffer(jvm, &this).await?;
        let count = packed_size(jvm, (canvas.width(), canvas.height()), x, y, width, height, bits).await?;
        let per_byte = 8 / bits;
        let mut packed = vec![0i8; count];
        for row in 0..height {
            for col in 0..width {
                let index = row as usize * (width / per_byte) as usize + (col / per_byte) as usize;
                let shift = 8 - bits * (1 + col % per_byte);
                packed[index] |= (sample(canvas.image().get_pixel(x + col, y + row), bits) << shift) as i8;
            }
        }
        jvm.store_array(&mut pixels, 0, packed).await
    }

    #[method(public)]
    async fn blit_to_screen(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.ExtendedImage::blitToScreen({this:?}, {x}, {y})");

        let image: ClassInstanceRef<MidpImage> = jvm
            .get_field(&this, "com/siemens/mp/game/ExtendedImage", "image", "Ljavax/microedition/lcdui/Image;")
            .await?;
        let screen: ClassInstanceRef<MidpImage> = jvm
            .get_static_field("javax/microedition/lcdui/Display", "screenImage", "Ljavax/microedition/lcdui/Image;")
            .await?;
        let source = MidpImage::image(jvm, &image).await?;
        let mut target = MidpImage::canvas(jvm, &screen).await?;
        let clip = Clip {
            x: 0,
            y: 0,
            width: target.width(),
            height: target.height(),
        };
        target.draw(x, y, source.width(), source.height(), &*source, 0, 0, clip);
        context.system().platform().screen().paint(target.image());
        Ok(())
    }
}

async fn image_buffer(jvm: &Jvm, this: &ClassInstanceRef<ExtendedImage>) -> JvmResult<(Box<dyn Canvas>, i32)> {
    let image: ClassInstanceRef<MidpImage> = jvm
        .get_field(this, "com/siemens/mp/game/ExtendedImage", "image", "Ljavax/microedition/lcdui/Image;")
        .await?;
    let bits: i32 = jvm.get_field(this, "com/siemens/mp/game/ExtendedImage", "bits", "I").await?;
    Ok((MidpImage::canvas(jvm, &image).await?, bits))
}

async fn packed_size(jvm: &Jvm, size: (u32, u32), x: i32, y: i32, width: i32, height: i32, bits: i32) -> JvmResult<usize> {
    if x < 0
        || y < 0
        || x % 8 != 0
        || width % 8 != 0
        || width < 0
        || height < 0
        || x as i64 + width as i64 > i64::from(size.0)
        || y as i64 + height as i64 > i64::from(size.1)
    {
        return Err(jvm
            .exception("java/lang/IllegalArgumentException", "Invalid packed pixel rectangle")
            .await);
    }
    Ok(width as usize / 8 * bits as usize * height as usize)
}

fn pixel(value: u8, bits: i32) -> Color {
    ArgbPixel::to_color(match (bits, value) {
        (2, 0) => 0,
        (1, 0) | (2, 1) => u32::MAX,
        _ => 0xff000000,
    })
}

fn sample(color: Color, bits: i32) -> u8 {
    if bits == 2 && color.a == 0 {
        return 0;
    }
    let black = color.r < 128;
    match (bits, black) {
        (1, false) => 0,
        (2, true) => 3,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, sync::Arc};
    use core::sync::atomic::{AtomicBool, Ordering};
    use jvm::ClassInstanceRef;
    use test_utils::{TestPlatform, run_jvm_test_with_system};
    use wie_midp::classes::javax::microedition::lcdui::Image;

    #[test]
    fn packed_opaque_pixels_blit_directly_to_the_screen() {
        let painted = Arc::new(AtomicBool::new(false));
        let observed = painted.clone();
        let platform = TestPlatform::with_paint_handler(move |image| {
            assert_eq!([image.get_pixel(2, 3).r, image.get_pixel(3, 3).r, image.get_pixel(4, 3).r], [255, 0, 255]);
            observed.store(true, Ordering::Relaxed);
        });
        run_jvm_test_with_system(
            Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]),
            Box::new(platform),
            |jvm, _| async move {
                let image: ClassInstanceRef<Image> = jvm
                    .invoke_static(
                        "javax/microedition/lcdui/Image",
                        "createImage",
                        "(II)Ljavax/microedition/lcdui/Image;",
                        (8, 1),
                    )
                    .await?;
                let extended = jvm
                    .new_class("com/siemens/mp/game/ExtendedImage", "(Ljavax/microedition/lcdui/Image;)V", (image,))
                    .await?;
                let mut data = jvm.instantiate_array("B", 1).await?;
                jvm.store_array(&mut data, 0, [0x40i8]).await?;
                jvm.invoke_virtual::<_, ()>(
                    &extended,
                    "com/siemens/mp/game/ExtendedImage",
                    "setPixels",
                    "([BIIII)V",
                    (data, 0, 0, 8, 1),
                )
                .await?;
                jvm.invoke_virtual(&extended, "com/siemens/mp/game/ExtendedImage", "blitToScreen", "(II)V", (2, 3))
                    .await
            },
        )
        .unwrap();
        assert!(painted.load(Ordering::Relaxed));
    }
}
