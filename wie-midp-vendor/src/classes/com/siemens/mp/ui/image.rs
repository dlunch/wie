use alloc::vec::Vec;

use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::Image as MidpImage;

const COLOR_BMP_8BIT: i32 = 5;

// class com.siemens.mp.ui.Image
#[java_class(name = "com/siemens/mp/ui/Image", extends = "com/siemens/mp/misc/NativeMem", public)]
pub struct Image {
    #[field(public, static, final)]
    COLOR_BMP_8BIT: i32,
}

#[java_methods]
impl Image {
    #[method(constructor, protected)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.ui.Image::<init>({this:?})");
        jvm.invoke_special(&this, "com/siemens/mp/misc/NativeMem", "<init>", "()V", ()).await
    }

    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.ui.Image::<clinit>()");

        jvm.put_static_field("com/siemens/mp/ui/Image", "COLOR_BMP_8BIT", "I", COLOR_BMP_8BIT)
            .await
    }

    #[method(public, static)]
    async fn create_image_from_bitmap(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        data: ClassInstanceRef<Array<i8>>,
        width: i32,
        height: i32,
    ) -> JvmResult<ClassInstanceRef<MidpImage>> {
        tracing::debug!("com.siemens.mp.ui.Image::createImageFromBitmap({data:?}, {width}, {height})");

        bitmap_image(jvm, data, width, height, 1).await
    }

    #[method(public, static)]
    async fn create_transparent_image_from_bitmap(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        data: ClassInstanceRef<Array<i8>>,
        width: i32,
        height: i32,
    ) -> JvmResult<ClassInstanceRef<MidpImage>> {
        tracing::debug!("com.siemens.mp.ui.Image::createTransparentImageFromBitmap({data:?}, {width}, {height})");

        bitmap_image(jvm, data, width, height, 2).await
    }

    #[method(name = "createRGBImage", public, static)]
    async fn create_rgb_image(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        data: ClassInstanceRef<Array<i8>>,
        width: i32,
        height: i32,
        bitmap_type: i32,
    ) -> JvmResult<ClassInstanceRef<MidpImage>> {
        tracing::debug!("com.siemens.mp.ui.Image::createRGBImage({data:?}, {width}, {height}, {bitmap_type})");

        if bitmap_type != COLOR_BMP_8BIT {
            return Err(jvm.exception("java/io/IOException", "Unsupported bitmap type").await);
        }
        bitmap_image(jvm, data, width, height, 8).await
    }

    #[method(public, static)]
    async fn create_image_without_scaling(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        name: ClassInstanceRef<String>,
    ) -> JvmResult<ClassInstanceRef<MidpImage>> {
        tracing::debug!("com.siemens.mp.ui.Image::createImageWithoutScaling({name:?})");

        jvm.invoke_static(
            "javax/microedition/lcdui/Image",
            "createImage",
            "(Ljava/lang/String;)Ljavax/microedition/lcdui/Image;",
            (name,),
        )
        .await
    }

    #[method(public, static)]
    async fn mirror_image_horizontally(jvm: &Jvm, _: &mut WieJvmContext, image: ClassInstanceRef<MidpImage>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.ui.Image::mirrorImageHorizontally({image:?})");

        mirror(jvm, &image, true).await
    }

    #[method(public, static)]
    async fn mirror_image_vertically(jvm: &Jvm, _: &mut WieJvmContext, image: ClassInstanceRef<MidpImage>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.ui.Image::mirrorImageVertically({image:?})");

        mirror(jvm, &image, false).await
    }
}

async fn bitmap_image(jvm: &Jvm, data: ClassInstanceRef<Array<i8>>, width: i32, height: i32, bits: usize) -> JvmResult<ClassInstanceRef<MidpImage>> {
    if width <= 0 || height <= 0 {
        return Err(jvm
            .exception("java/lang/ArrayIndexOutOfBoundsException", "Invalid bitmap dimensions")
            .await);
    }
    let per_byte = 8 / bits;
    let stride = (width as usize).div_ceil(per_byte);
    let bytes: Vec<i8> = jvm.load_array(&data, 0, stride * height as usize).await?;
    let mut colors = Vec::new();
    for row in bytes.chunks_exact(stride) {
        for x in 0..width as usize {
            let sample = (row[x / per_byte] as u8 >> (8 - bits * (1 + x % per_byte))) & (255 >> (8 - bits));
            let argb = match (bits, sample) {
                (1, 0) | (2, 1) => u32::MAX,
                (2, 0) | (8, 0xc0) => 0,
                (8, value) => {
                    let red = u32::from(value >> 5) * 255 / 7;
                    let green = u32::from((value >> 2) & 7) * 255 / 7;
                    let blue = u32::from(value & 3) * 255 / 3;
                    0xff000000 | (red << 16) | (green << 8) | blue
                }
                _ => 0xff000000,
            };
            colors.extend_from_slice(&argb.to_ne_bytes());
        }
    }
    let bytes_per_line = (colors.len() / height as usize) as i32;
    let mut pixels = jvm.instantiate_array("B", colors.len()).await?;
    jvm.array_raw_buffer_mut(&mut pixels).await?.write(0, &colors)?;
    Ok(jvm
        .new_class("javax/microedition/lcdui/Image", "(II[BI)V", (width, height, pixels, bytes_per_line))
        .await?
        .into())
}

async fn mirror(jvm: &Jvm, image: &ClassInstanceRef<MidpImage>, horizontal_axis: bool) -> JvmResult<()> {
    let mut canvas = MidpImage::canvas(jvm, image).await?;
    let width = canvas.width() as i32;
    let height = canvas.height() as i32;
    let rows = if horizontal_axis { height / 2 } else { height };
    let cols = if horizontal_axis { width } else { width / 2 };
    for y in 0..rows {
        for x in 0..cols {
            let (mx, my) = if horizontal_axis { (x, height - 1 - y) } else { (width - 1 - x, y) };
            let a = canvas.image().get_pixel(x, y);
            let b = canvas.image().get_pixel(mx, my);
            canvas.write_sample(x, y, b, false);
            canvas.write_sample(mx, my, a, false);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, vec::Vec};
    use jvm::ClassInstanceRef;
    use test_utils::run_jvm_test;
    use wie_backend::canvas::{ArgbPixel, PixelType};
    use wie_midp::classes::javax::microedition::lcdui::Image;

    #[test]
    fn bitmap_factories_decode_row_padding_transparency_and_rgb332() {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]), |jvm| async move {
            const SIEMENS: &str = "com/siemens/mp/ui/Image";
            let mut data = jvm.instantiate_array("B", 4).await?;
            jvm.store_array(&mut data, 0, [0x80u8 as i8, 0x40]).await?;
            let mono: ClassInstanceRef<Image> = jvm
                .invoke_static(
                    SIEMENS,
                    "createImageFromBitmap",
                    "([BII)Ljavax/microedition/lcdui/Image;",
                    (data.clone(), 2, 2),
                )
                .await?;
            jvm.invoke_static::<_, ()>(SIEMENS, "mirrorImageHorizontally", "(Ljavax/microedition/lcdui/Image;)V", (mono.clone(),))
                .await?;
            let colors = Image::image(&jvm, &mono)
                .await?
                .colors()
                .into_iter()
                .map(ArgbPixel::from_color)
                .collect::<Vec<_>>();
            assert_eq!(colors, [u32::MAX, 0xff000000, 0xff000000, u32::MAX]);

            jvm.store_array(&mut data, 0, [0x1bi8, 0x55]).await?;
            let transparent: ClassInstanceRef<Image> = jvm
                .invoke_static(
                    SIEMENS,
                    "createTransparentImageFromBitmap",
                    "([BII)Ljavax/microedition/lcdui/Image;",
                    (data.clone(), 8, 1),
                )
                .await?;
            let extended = jvm
                .new_class(
                    "com/siemens/mp/game/ExtendedImage",
                    "(Ljavax/microedition/lcdui/Image;)V",
                    (transparent.clone(),),
                )
                .await?;
            let colors = Image::image(&jvm, &transparent).await?.colors();
            assert_eq!(
                colors[..4].iter().copied().map(ArgbPixel::from_color).collect::<Vec<_>>(),
                [0, u32::MAX, 0xff000000, 0xff000000]
            );
            jvm.store_array(&mut data, 0, [0x71i8, 0x0c]).await?;
            jvm.invoke_virtual::<_, ()>(
                &extended,
                "com/siemens/mp/game/ExtendedImage",
                "setPixels",
                "([BIIII)V",
                (data.clone(), 0, 0, 8, 1),
            )
            .await?;
            let mut output = jvm.instantiate_array("B", 2).await?;
            jvm.invoke_virtual::<_, ()>(
                &extended,
                "com/siemens/mp/game/ExtendedImage",
                "getPixelBytes",
                "([BIIII)V",
                (output.clone(), 0, 0, 8, 1),
            )
            .await?;
            assert_eq!(jvm.load_array::<i8>(&output, 0, 2).await?, [0x71, 0x0c]);
            assert_eq!(Image::image(&jvm, &transparent).await?.get_pixel(2, 0).a, 0);

            jvm.store_array(&mut output, 0, [0xc0u8 as i8, 0x1c]).await?;
            let rgb: ClassInstanceRef<Image> = jvm
                .invoke_static(SIEMENS, "createRGBImage", "([BIII)Ljavax/microedition/lcdui/Image;", (output, 2, 1, 5))
                .await?;
            let colors = Image::image(&jvm, &rgb).await?.colors();
            assert_eq!([ArgbPixel::from_color(colors[0]), ArgbPixel::from_color(colors[1])], [0, 0xff00ff00]);
            Ok(())
        })
        .unwrap();
    }
}
