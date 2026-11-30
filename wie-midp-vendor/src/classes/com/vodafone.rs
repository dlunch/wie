use alloc::vec::Vec;

use jvm::{Array, ClassInstanceRef, Jvm, Result};
use jvm_class_proto::{java_class, java_methods};
use wie_backend::canvas::{ArgbPixel, PixelType, VecImageBuffer, encode_png};
use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::Image;

const CLASS: &str = "com/vodafone/util/ImageEncoder";

#[java_class(name = "com/vodafone/util/ImageEncoder", public)]
pub struct ImageEncoder;

#[java_methods]
impl ImageEncoder {
    #[method(public, static)]
    async fn create_encoder(jvm: &Jvm, _: &mut WieJvmContext, format: i32) -> Result<ClassInstanceRef<Self>> {
        if format != 0 {
            return Err(jvm
                .exception("java/lang/IllegalArgumentException", "Only PNG encoding is supported")
                .await);
        }
        Ok(jvm.instantiate_class(CLASS).await?.into())
    }

    #[allow(clippy::too_many_arguments)] // Java API signature.
    #[method(public)]
    async fn encode_offscreen(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        _: ClassInstanceRef<Self>,
        image: ClassInstanceRef<Image>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> Result<ClassInstanceRef<Array<i8>>> {
        if image.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "Image to encode").await);
        }
        let image = Image::image(jvm, &image).await?;
        let right = i64::from(x) + i64::from(width);
        let bottom = i64::from(y) + i64::from(height);
        if x < 0 || y < 0 || width <= 0 || height <= 0 || right > i64::from(image.width()) || bottom > i64::from(image.height()) {
            return Err(jvm
                .exception("java/lang/IllegalArgumentException", "Image region is outside the source")
                .await);
        }
        let mut pixels = Vec::new();
        for row in y..bottom as i32 {
            for column in x..right as i32 {
                pixels.push(ArgbPixel::from_color(image.get_pixel(column, row)));
            }
        }
        let region = VecImageBuffer::<ArgbPixel>::from_raw(width as u32, height as u32, pixels);
        let encoded = match encode_png(&region) {
            Ok(encoded) => encoded,
            Err(_) => return Err(jvm.exception("java/io/IOException", "PNG encoding failed").await),
        };
        let mut bytes = jvm.instantiate_array("B", encoded.len()).await?;
        jvm.array_raw_buffer_mut(&mut bytes).await?.write(0, &encoded)?;
        Ok(bytes.into())
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use test_utils::run_jvm_test;
    use wie_backend::canvas::decode_image;

    use super::*;

    #[test]
    fn vodafone_encoder_writes_the_requested_offscreen_crop_as_png() {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]), |jvm| async move {
            let mut pixels = jvm.instantiate_array("I", 4).await?;
            let colors = [0xffffffff_u32, 0xffff0000, 0xff00ff00, 0x400000ff].map(|color| color as i32);
            jvm.store_array(&mut pixels, 0, colors).await?;
            let image: ClassInstanceRef<Image> = jvm
                .invoke_static(
                    "javax/microedition/lcdui/Image",
                    "createRGBImage",
                    "([IIIZ)Ljavax/microedition/lcdui/Image;",
                    (pixels, 2, 2, true),
                )
                .await?;
            let encoder: ClassInstanceRef<ImageEncoder> = jvm
                .invoke_static(CLASS, "createEncoder", "(I)Lcom/vodafone/util/ImageEncoder;", (0,))
                .await?;
            let encoded: ClassInstanceRef<Array<i8>> = jvm
                .invoke_virtual(
                    &encoder,
                    CLASS,
                    "encodeOffscreen",
                    "(Ljavax/microedition/lcdui/Image;IIII)[B",
                    (image, 1, 0, 1, 2),
                )
                .await?;
            let mut data = alloc::vec![0_u8; jvm.array_length(&encoded).await?];
            jvm.array_raw_buffer(&encoded).await?.read(0, &mut data)?;
            assert!(data.starts_with(b"\x89PNG\r\n\x1a\n"));
            let crop = decode_image(&data).unwrap();
            assert_eq!((crop.width(), crop.height()), (1, 2));
            let top = crop.get_pixel(0, 0);
            let bottom = crop.get_pixel(0, 1);
            assert_eq!((top.r, top.g, top.b, top.a), (255, 0, 0, 255));
            assert_eq!((bottom.r, bottom.g, bottom.b, bottom.a), (0, 0, 255, 64));
            Ok(())
        })
        .unwrap();
    }
}
