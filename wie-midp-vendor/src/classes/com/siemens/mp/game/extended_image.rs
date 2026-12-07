use alloc::{boxed::Box, vec, vec::Vec};
use core::ops::Range;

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
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, image: ClassInstanceRef<MidpImage>) -> JvmResult<()> {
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
        jvm.put_field(&this, "com/siemens/mp/game/ExtendedImage", "bits", "I", bits).await?;
        jvm.put_field(
            &this,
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
        let per_byte = 8 / bits as usize;
        let mut colors = Vec::new();
        for (row, columns, offset) in packed_rows(jvm, (canvas.width(), canvas.height()), x, y, width, height, per_byte).await? {
            let packed: Vec<i8> = jvm.load_array(&pixels, offset, columns.len() / per_byte).await?;
            colors.clear();
            colors.extend((0..columns.len()).map(|i| {
                let shift = 8 - bits as usize * (1 + i % per_byte);
                let value = (packed[i / per_byte] as u8 >> shift) & ((1 << bits) - 1);
                pixel(value, bits)
            }));
            canvas.replace_row(columns.start, row, &colors);
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    #[method(public)]
    async fn get_pixel_bytes(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        pixels: ClassInstanceRef<Array<i8>>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.ExtendedImage::getPixelBytes({this:?}, {pixels:?}, {x}, {y}, {width}, {height})");

        let (canvas, bits) = image_buffer(jvm, &this).await?;
        let per_byte = 8 / bits as usize;
        for (row, columns, offset) in packed_rows(jvm, (canvas.width(), canvas.height()), x, y, width, height, per_byte).await? {
            let mut packed = vec![0i8; columns.len() / per_byte];
            for (i, col) in columns.enumerate() {
                let shift = 8 - bits as usize * (1 + i % per_byte);
                packed[i / per_byte] |= (sample(canvas.image().get_pixel(col, row), bits) << shift) as i8;
            }
            jvm.store_array(&pixels, offset, packed).await?;
        }
        Ok(())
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

async fn packed_rows(
    jvm: &Jvm,
    size: (u32, u32),
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    per_byte: usize,
) -> JvmResult<impl Iterator<Item = (i32, Range<i32>, usize)>> {
    if x % 8 != 0 || width % 8 != 0 || width < 0 || height < 0 {
        return Err(jvm
            .exception("java/lang/IllegalArgumentException", "Invalid packed pixel rectangle")
            .await);
    }
    let bounds = Clip {
        x: 0,
        y: 0,
        width: size.0,
        height: size.1,
    };
    let clip = bounds.intersect(&Clip {
        x,
        y,
        width: width as u32,
        height: height as u32,
    });
    let columns = clip.x..clip.x + clip.width as i32;
    let rows = if columns.is_empty() { 0..0 } else { clip.y..clip.y + clip.height as i32 };
    // Clipping changes which bytes are touched, but the requested width still determines the array stride.
    let stride = width as u64 / per_byte as u64;
    let first_byte = u64::from(clip.x.abs_diff(x)) / per_byte as u64;
    Ok(rows.map(move |row| {
        let offset = u64::from(row.abs_diff(y)) * stride + first_byte;
        (row, columns.clone(), usize::try_from(offset).unwrap_or(usize::MAX))
    }))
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
    use test_utils::{TestPlatform, run_jvm_test, run_jvm_test_with_system};
    use wie_midp::classes::javax::microedition::lcdui::Image;

    #[test]
    fn packed_transfers_clip_to_the_image() {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]), |jvm| async move {
            const EXTENDED: &str = "com/siemens/mp/game/ExtendedImage";
            let image: ClassInstanceRef<Image> = jvm
                .invoke_static(
                    "javax/microedition/lcdui/Image",
                    "createImage",
                    "(II)Ljavax/microedition/lcdui/Image;",
                    (104, 64),
                )
                .await?;
            let extended = jvm.new_class(EXTENDED, "(Ljavax/microedition/lcdui/Image;)V", (image,)).await?;
            let bitmap = jvm.instantiate_array("B", 13 * 64).await?;
            jvm.store_array(&bitmap, 13 * 64 - 1, [1i8]).await?;
            jvm.invoke_virtual::<_, ()>(&extended, EXTENDED, "setPixels", "([BIIII)V", (bitmap, 0, 0, 104, 80))
                .await?;
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&extended, EXTENDED, "getPixel", "(II)I", (103, 63)).await?,
                1
            );

            let output = jvm.instantiate_array("B", 6).await?;
            jvm.store_array(&output, 0, [0x55i8; 6]).await?;
            jvm.invoke_virtual::<_, ()>(&extended, EXTENDED, "getPixelBytes", "([BIIII)V", (output.clone(), 96, 62, 16, 3))
                .await?;
            assert_eq!(jvm.load_array::<i8>(&output, 0, 6).await?, [0, 0x55, 1, 0x55, 0x55, 0x55]);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn packed_pixels_replace_existing_alpha() {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]), |jvm| async move {
            const EXTENDED: &str = "com/siemens/mp/game/ExtendedImage";
            let rgb = jvm.instantiate_array("I", 8).await?;
            jvm.store_array(&rgb, 0, [0xff000000u32 as i32; 7]).await?;
            let image: ClassInstanceRef<Image> = jvm
                .invoke_static(
                    "javax/microedition/lcdui/Image",
                    "createRGBImage",
                    "([IIIZ)Ljavax/microedition/lcdui/Image;",
                    (rgb, 8, 1, true),
                )
                .await?;
            let extended = jvm.new_class(EXTENDED, "(Ljavax/microedition/lcdui/Image;)V", (image,)).await?;
            let data = jvm.instantiate_array("B", 2).await?;
            jvm.store_array(&data, 0, [0b00_01_11_00i8, 0]).await?;
            jvm.invoke_virtual::<_, ()>(&extended, EXTENDED, "setPixels", "([BIIII)V", (data, 0, 0, 8, 1))
                .await?;

            let mut pixels = [0; 3];
            for (x, pixel) in pixels.iter_mut().enumerate() {
                *pixel = jvm.invoke_virtual(&extended, EXTENDED, "getPixel", "(II)I", (x as i32, 0)).await?;
            }
            assert_eq!(pixels, [0, 1, 3]);
            Ok(())
        })
        .unwrap();
    }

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
                let data = jvm.instantiate_array("B", 1).await?;
                jvm.store_array(&data, 0, [0x40i8]).await?;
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
