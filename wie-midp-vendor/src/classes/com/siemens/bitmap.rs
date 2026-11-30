use alloc::{vec, vec::Vec};

use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::Image as MidpImage;

const MIDP_IMAGE: &str = "javax/microedition/lcdui/Image";
const BLACK: i32 = 0xff00_0000_u32 as i32;
const WHITE: i32 = -1;

#[java_class(name = "com/siemens/mp/ui/Image", public)]
pub struct Image;

#[java_methods]
impl Image {
    #[method(public, static)]
    async fn create_image_from_bitmap(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        bytes: ClassInstanceRef<Array<i8>>,
        width: i32,
        height: i32,
    ) -> JvmResult<ClassInstanceRef<MidpImage>> {
        decode(jvm, &bytes, 0, &ClassInstanceRef::new(None), 0, width, height).await
    }

    #[method(public, static)]
    async fn create_transparent_image_from_bitmap(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        bytes: ClassInstanceRef<Array<i8>>,
        width: i32,
        height: i32,
    ) -> JvmResult<ClassInstanceRef<MidpImage>> {
        if bytes.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "bitmap").await);
        }
        if width <= 0 || height <= 0 || width.checked_mul(height).is_none() {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Invalid bitmap dimensions").await);
        }

        let stride = (width as usize).div_ceil(4);
        let bytes: Vec<i8> = jvm.load_array(&bytes, 0, stride * height as usize).await?;
        let colors = [0, WHITE, BLACK, BLACK];
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for row in bytes.chunks_exact(stride) {
            for x in 0..width as usize {
                let bits = (row[x / 4] as u8 >> (6 - (x % 4) * 2)) & 3;
                pixels.push(colors[bits as usize]);
            }
        }
        create_rgb_image(jvm, pixels, width, height).await
    }
}

pub async fn decode(
    jvm: &Jvm,
    bitmap: &ClassInstanceRef<Array<i8>>,
    offset: i32,
    mask: &ClassInstanceRef<Array<i8>>,
    mask_offset: i32,
    width: i32,
    height: i32,
) -> JvmResult<ClassInstanceRef<MidpImage>> {
    if bitmap.is_null() {
        return Err(jvm.exception("java/lang/NullPointerException", "bitmap").await);
    }
    if width <= 0 || height <= 0 || offset < 0 || mask_offset < 0 || width.checked_mul(height).is_none() {
        return Err(jvm
            .exception("java/lang/IllegalArgumentException", "Invalid bitmap dimensions or offset")
            .await);
    }

    let width = width as usize;
    let height = height as usize;
    let row_bytes = width.div_ceil(8);
    let length = row_bytes * height;
    let bytes: Vec<i8> = jvm.load_array(bitmap, offset as usize, length).await?;
    let mask: Option<Vec<i8>> = if mask.is_null() {
        None
    } else {
        Some(jvm.load_array(mask, mask_offset as usize, length).await?)
    };
    let mut pixels = vec![0_i32; width * height];
    for (row, target) in pixels.chunks_exact_mut(width).enumerate() {
        for (column, pixel) in target.iter_mut().enumerate() {
            let index = row * row_bytes + column / 8;
            let bit = 0x80 >> (column % 8);
            let black = bytes[index] as u8 & bit != 0;
            let opaque = mask.as_ref().is_none_or(|mask| mask[index] as u8 & bit != 0);
            *pixel = if !opaque {
                0
            } else if black {
                BLACK
            } else {
                WHITE
            };
        }
    }

    create_rgb_image(jvm, pixels, width as i32, height as i32).await
}

async fn create_rgb_image(jvm: &Jvm, pixels: Vec<i32>, width: i32, height: i32) -> JvmResult<ClassInstanceRef<MidpImage>> {
    let mut rgb = jvm.instantiate_array("I", pixels.len()).await?;
    jvm.store_array(&mut rgb, 0, pixels).await?;
    let rgb: ClassInstanceRef<Array<i32>> = rgb.into();
    jvm.invoke_static(
        MIDP_IMAGE,
        "createRGBImage",
        "([IIIZ)Ljavax/microedition/lcdui/Image;",
        (rgb, width, height, true),
    )
    .await
}
