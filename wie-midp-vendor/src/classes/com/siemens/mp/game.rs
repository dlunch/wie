mod extended_image;
mod graphic_object;
mod graphic_object_manager;
mod light;
mod melody;
mod melody_composer;
mod sound;
mod sprite;
mod tiled_background;
mod vibrator;

pub use self::{
    extended_image::ExtendedImage, graphic_object::GraphicObject, graphic_object_manager::GraphicObjectManager, light::Light, melody::Melody,
    melody_composer::MelodyComposer, sound::Sound, sprite::Sprite, tiled_background::TiledBackground, vibrator::Vibrator,
};

use alloc::{boxed::Box, vec::Vec};
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use wie_backend::canvas::{ArgbPixel, Canvas, Clip, PixelType};
use wie_midp::classes::javax::microedition::lcdui::Image;

async fn masked_image(jvm: &Jvm, image: ClassInstanceRef<Image>, mask: ClassInstanceRef<Image>) -> JvmResult<ClassInstanceRef<Image>> {
    if mask.is_null() {
        return Ok(image);
    }
    let source = Image::image(jvm, &image).await?;
    let stencil = Image::image(jvm, &mask).await?;
    let colors: Vec<i32> = source
        .colors()
        .into_iter()
        .zip(stencil.colors())
        .map(|(p, m)| if m.r < 128 { ArgbPixel::from_color(p) as i32 } else { 0 })
        .collect();
    let mut rgb = jvm.instantiate_array("I", colors.len()).await?;
    jvm.store_array(&mut rgb, 0, colors).await?;
    jvm.invoke_static(
        "javax/microedition/lcdui/Image",
        "createRGBImage",
        "([IIIZ)Ljavax/microedition/lcdui/Image;",
        (rgb, source.width() as i32, source.height() as i32, true),
    )
    .await
}

async fn bitmap_pair(
    jvm: &Jvm,
    pixels: ClassInstanceRef<Array<i8>>,
    mask: ClassInstanceRef<Array<i8>>,
    width: i32,
    height: i32,
) -> JvmResult<(ClassInstanceRef<Image>, ClassInstanceRef<Image>)> {
    let mut images = [None.into(), None.into()];
    for (data, image) in [pixels, mask].into_iter().zip(&mut images) {
        if height > 0 && !data.is_null() {
            *image = jvm
                .invoke_static(
                    "com/siemens/mp/ui/Image",
                    "createImageFromBitmap",
                    "([BII)Ljavax/microedition/lcdui/Image;",
                    (data, width, height),
                )
                .await?;
        }
    }
    let [pixels, mask] = images;
    Ok((pixels, mask))
}

async fn paint_canvas(jvm: &Jvm, target: &ClassInstanceRef<Image>, x: i32, y: i32) -> JvmResult<(Box<dyn Canvas>, Clip)> {
    let canvas = Image::canvas(jvm, target).await?;
    let clip = Clip {
        x: x.max(0),
        y: y.max(0),
        width: canvas.width().saturating_sub(x.max(0) as u32),
        height: canvas.height().saturating_sub(y.max(0) as u32),
    };
    Ok((canvas, clip))
}
