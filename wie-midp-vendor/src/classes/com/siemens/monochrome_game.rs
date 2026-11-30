use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::canvas::{ArgbPixel, Canvas, Clip, Color, ImageBufferCanvas, VecImageBuffer};
use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::{Graphics, Image, game::Layer as MidpLayer};

use super::{bitmap, color_game::Layer};

const EXTENDED_IMAGE: &str = "com/siemens/mp/game/ExtendedImage";
const LAYER: &str = "com/siemens/mp/color_game/Layer";
const OBJECT: &str = "com/siemens/mp/game/GraphicObject";
const MIDP_SPRITE: &str = "javax/microedition/lcdui/game/Sprite";
const MIDP_MANAGER: &str = "javax/microedition/lcdui/game/LayerManager";

#[java_class(name = "com/siemens/mp/game/ExtendedImage", public)]
pub struct ExtendedImage {
    #[field(private)]
    image: ClassInstanceRef<Image>,
    #[field(private, static)]
    minimumFrameInterval: i32,
}

impl ExtendedImage {
    pub async fn set_minimum_frame_interval(jvm: &Jvm, milliseconds: i32) -> JvmResult<()> {
        jvm.put_static_field(EXTENDED_IMAGE, "minimumFrameInterval", "I", milliseconds).await
    }
}

#[java_methods]
impl ExtendedImage {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, mut image: ClassInstanceRef<Image>) -> JvmResult<()> {
        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        if image.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "image").await);
        }
        Image::share_graphics(jvm, &mut image).await?;
        jvm.put_field(&mut this, EXTENDED_IMAGE, "image", "Ljavax/microedition/lcdui/Image;", image)
            .await
    }

    #[method(public)]
    async fn get_image(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Image>> {
        jvm.get_field(&this, EXTENDED_IMAGE, "image", "Ljavax/microedition/lcdui/Image;").await
    }

    #[method(public)]
    async fn clear(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, byte: i8) -> JvmResult<()> {
        let image = Self::get_image(jvm, context, this).await?;
        let mut canvas = Image::canvas(jvm, &image).await?;
        let width = canvas.image().width();
        let height = canvas.image().height();
        let clip = Clip { x: 0, y: 0, width, height };
        if byte == 0 || byte == -1 {
            let shade = if byte == 0 { 255 } else { 0 };
            canvas.fill_rect(
                0,
                0,
                width,
                height,
                Color {
                    r: shade,
                    g: shade,
                    b: shade,
                    a: 255,
                },
                clip,
            );
        } else {
            for y in 0..height as i32 {
                for x in 0..width as i32 {
                    let shade = if byte as u8 & (0x80 >> (x % 8)) == 0 { 255 } else { 0 };
                    canvas.put_pixel(
                        x,
                        y,
                        Color {
                            r: shade,
                            g: shade,
                            b: shade,
                            a: 255,
                        },
                        clip,
                    );
                }
            }
        }
        Ok(())
    }

    #[method(public)]
    async fn blit_to_screen(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32) -> JvmResult<()> {
        let image = Self::get_image(jvm, context, this).await?;
        let source = Image::canvas(jvm, &image).await?;
        let screen = context.system().platform().screen();
        if x == 0 && y == 0 {
            screen.paint(source.image());
        } else {
            let mut target = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(screen.width(), screen.height()));
            let clip = Clip {
                x: 0,
                y: 0,
                width: screen.width(),
                height: screen.height(),
            };
            target.draw(x, y, source.image().width(), source.image().height(), source.image(), 0, 0, clip);
            screen.paint(target.image());
        }
        drop(source);
        let interval: i32 = jvm.get_static_field(EXTENDED_IMAGE, "minimumFrameInterval", "I").await?;
        if interval > 0 {
            context.system().sleep(interval as u64).await;
        }
        Ok(())
    }
}

#[java_class(name = "com/siemens/mp/game/GraphicObject", extends = "com/siemens/mp/color_game/Layer", public, abstract)]
pub struct GraphicObject;

#[java_methods]
impl GraphicObject {
    #[method(constructor, protected)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, delegate: ClassInstanceRef<MidpLayer>) -> JvmResult<()> {
        jvm.invoke_special(&this, LAYER, "<init>", "(Ljavax/microedition/lcdui/game/Layer;)V", (delegate,))
            .await
    }

    #[method(public)]
    async fn get_visible(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        jvm.invoke_virtual(&this, LAYER, "isVisible", "()Z", ()).await
    }
}

#[java_class(name = "com/siemens/mp/game/Sprite", extends = "com/siemens/mp/game/GraphicObject", public)]
pub struct Sprite;

#[java_methods]
impl Sprite {
    #[allow(clippy::too_many_arguments)] // Java API signature.
    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        bitmap: ClassInstanceRef<Array<i8>>,
        offset: i32,
        width: i32,
        height: i32,
        mask: ClassInstanceRef<Array<i8>>,
        mask_offset: i32,
        frame_count: i32,
    ) -> JvmResult<()> {
        let Some(image_height) = height
            .checked_mul(frame_count)
            .filter(|value| *value > 0 && height > 0 && frame_count > 0)
        else {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Invalid sprite frame count").await);
        };
        let image = bitmap::decode(jvm, &bitmap, offset, &mask, mask_offset, width, image_height).await?;
        let sprite: ClassInstanceRef<MidpLayer> = jvm
            .new_class(MIDP_SPRITE, "(Ljavax/microedition/lcdui/Image;II)V", (image, width, height))
            .await?
            .into();
        jvm.invoke_special(&this, OBJECT, "<init>", "(Ljavax/microedition/lcdui/game/Layer;)V", (sprite,))
            .await
    }

    #[method(public)]
    async fn set_frame(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, frame: i32) -> JvmResult<()> {
        jvm.invoke_virtual(&Layer::delegate(jvm, &this).await?, MIDP_SPRITE, "setFrame", "(I)V", (frame,))
            .await
    }

    #[method(public)]
    async fn set_collision_rectangle(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        jvm.invoke_virtual(
            &Layer::delegate(jvm, &this).await?,
            MIDP_SPRITE,
            "defineCollisionRectangle",
            "(IIII)V",
            (x, y, width, height),
        )
        .await
    }

    #[method(public)]
    async fn is_colliding_with(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, other: ClassInstanceRef<Self>) -> JvmResult<bool> {
        let other = Layer::delegate(jvm, &other).await?;
        jvm.invoke_virtual(
            &Layer::delegate(jvm, &this).await?,
            MIDP_SPRITE,
            "collidesWith",
            "(Ljavax/microedition/lcdui/game/Sprite;Z)Z",
            (other, false),
        )
        .await
    }
}

#[java_class(
    name = "com/siemens/mp/game/GraphicObjectManager",
    extends = "javax/microedition/lcdui/game/LayerManager",
    public
)]
pub struct GraphicObjectManager;

#[java_methods]
impl GraphicObjectManager {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        jvm.invoke_special(&this, MIDP_MANAGER, "<init>", "()V", ()).await
    }

    #[method(public)]
    async fn add_object(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, object: ClassInstanceRef<GraphicObject>) -> JvmResult<()> {
        let delegate = Layer::delegate(jvm, &object).await?;
        // Siemens paints the newest object last, while MIDP paints index zero last.
        jvm.invoke_special(
            &this,
            MIDP_MANAGER,
            "insert",
            "(Ljavax/microedition/lcdui/game/Layer;I)V",
            (delegate, 0_i32),
        )
        .await
    }

    #[method(public)]
    async fn paint(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        target: ClassInstanceRef<ExtendedImage>,
        x: i32,
        y: i32,
    ) -> JvmResult<()> {
        let image: ClassInstanceRef<Image> = jvm
            .invoke_virtual(&target, EXTENDED_IMAGE, "getImage", "()Ljavax/microedition/lcdui/Image;", ())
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
        jvm.invoke_special(&this, MIDP_MANAGER, "paint", "(Ljavax/microedition/lcdui/Graphics;II)V", (graphics, x, y))
            .await
    }
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, sync::Arc, vec, vec::Vec};
    use core::sync::atomic::{AtomicUsize, Ordering};

    use test_utils::{TestClock, TestPlatform, run_jvm_test, run_jvm_test_with_system};

    use super::*;

    async fn bytes(jvm: &Jvm, values: Vec<i8>) -> JvmResult<ClassInstanceRef<Array<i8>>> {
        let mut array = jvm.instantiate_array("B", values.len()).await?;
        jvm.store_array(&mut array, 0, values).await?;
        Ok(array.into())
    }

    #[test]
    fn monochrome_frame_pacing_blocks_the_next_guest_blit_for_111_ms() {
        let clock = TestClock::new();
        let frames = Arc::new(AtomicUsize::new(0));
        let platform = TestPlatform::with_clock(clock.clone()).on_paint({
            let frames = frames.clone();
            move |_| {
                frames.fetch_add(1, Ordering::Relaxed);
            }
        });
        run_jvm_test_with_system(
            Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]),
            Box::new(platform),
            move |jvm, system| async move {
                let image: ClassInstanceRef<Image> = jvm
                    .invoke_static(
                        "javax/microedition/lcdui/Image",
                        "createImage",
                        "(II)Ljavax/microedition/lcdui/Image;",
                        (8, 8),
                    )
                    .await?;
                let target = jvm.new_class(EXTENDED_IMAGE, "(Ljavax/microedition/lcdui/Image;)V", (image,)).await?;
                ExtendedImage::set_minimum_frame_interval(&jvm, 111).await?;
                system.spawn(async move || {
                    jvm.attach_thread(None).await.unwrap();
                    for _ in 0..2 {
                        jvm.invoke_virtual::<_, ()>(&target, EXTENDED_IMAGE, "blitToScreen", "(II)V", (0, 0))
                            .await
                            .unwrap();
                    }
                    Ok(())
                });
                for _ in 0..8 {
                    system.yield_now().await;
                    if frames.load(Ordering::Relaxed) > 0 {
                        break;
                    }
                }
                assert_eq!(frames.load(Ordering::Relaxed), 1);
                clock.advance(110);
                system.yield_now().await;
                assert_eq!(frames.load(Ordering::Relaxed), 1);
                clock.advance(1);
                for _ in 0..8 {
                    system.yield_now().await;
                    if frames.load(Ordering::Relaxed) == 2 {
                        break;
                    }
                }
                assert_eq!(frames.load(Ordering::Relaxed), 2);
                Ok(())
            },
        )
        .unwrap();
    }

    #[test]
    fn extended_image_retains_color_between_graphics_calls() {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]), |jvm| async move {
            let image_class = "javax/microedition/lcdui/Image";
            let graphics_class = "javax/microedition/lcdui/Graphics";
            let image: ClassInstanceRef<Image> = jvm
                .invoke_static(image_class, "createImage", "(II)Ljavax/microedition/lcdui/Image;", (8_i32, 1_i32))
                .await?;
            for (wrapped, expected) in [(false, 0_i32), (true, 0xffffff_i32)] {
                if wrapped {
                    jvm.new_class(EXTENDED_IMAGE, "(Ljavax/microedition/lcdui/Image;)V", (image.clone(),))
                        .await?;
                }
                let _: () = jvm
                    .invoke_virtual(
                        &jvm.invoke_virtual::<_, ClassInstanceRef<Graphics>>(
                            &image,
                            image_class,
                            "getGraphics",
                            "()Ljavax/microedition/lcdui/Graphics;",
                            (),
                        )
                        .await?,
                        graphics_class,
                        "setColor",
                        "(I)V",
                        (0xffffff_i32,),
                    )
                    .await?;
                let graphics: ClassInstanceRef<Graphics> = jvm
                    .invoke_virtual(&image, image_class, "getGraphics", "()Ljavax/microedition/lcdui/Graphics;", ())
                    .await?;
                let color: i32 = jvm.invoke_virtual(&graphics, graphics_class, "getColor", "()I", ()).await?;
                assert_eq!(color, expected);
            }
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn transparent_bitmaps_distinguish_white_from_transparency() {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]), |jvm| async move {
            let bytes = bytes(&jvm, vec![0x1b, 0x6c]).await?;
            let image: ClassInstanceRef<Image> = jvm
                .invoke_static(
                    "com/siemens/mp/ui/Image",
                    "createTransparentImageFromBitmap",
                    "([BII)Ljavax/microedition/lcdui/Image;",
                    (bytes, 4_i32, 2_i32),
                )
                .await?;
            let image = Image::image(&jvm, &image).await?;
            let colors = |y| {
                (0..4)
                    .map(|x| {
                        let pixel = image.get_pixel(x, y);
                        (pixel.a, pixel.r)
                    })
                    .collect::<Vec<_>>()
            };
            assert_eq!(colors(0), [(0, 0), (255, 255), (255, 0), (255, 0)]);
            assert_eq!(colors(1), [(255, 255), (255, 0), (255, 0), (0, 0)]);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn sprites_use_set_mask_bits_and_paint_in_insertion_order() {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]), |jvm| async move {
            let manager = "com/siemens/mp/game/GraphicObjectManager";
            let sprite = "com/siemens/mp/game/Sprite";
            let objects = jvm.new_class(manager, "()V", ()).await?;
            for (pixels, mask) in [(0xc0_u8, 0xc0_u8), (0x00, 0x80)] {
                let pixels = bytes(&jvm, vec![pixels as i8]).await?;
                let mask = bytes(&jvm, vec![mask as i8]).await?;
                let object = jvm
                    .new_class(sprite, "([BIII[BII)V", (pixels, 0_i32, 8_i32, 1_i32, mask, 0_i32, 1_i32))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(&objects, manager, "addObject", "(Lcom/siemens/mp/game/GraphicObject;)V", (object,))
                    .await?;
            }
            let image: ClassInstanceRef<Image> = jvm
                .invoke_static(
                    "javax/microedition/lcdui/Image",
                    "createImage",
                    "(II)Ljavax/microedition/lcdui/Image;",
                    (8_i32, 1_i32),
                )
                .await?;
            let target = jvm
                .new_class(EXTENDED_IMAGE, "(Ljavax/microedition/lcdui/Image;)V", (image.clone(),))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &objects,
                    manager,
                    "paint",
                    "(Lcom/siemens/mp/game/ExtendedImage;II)V",
                    (target, 0_i32, 0_i32),
                )
                .await?;
            let image = Image::image(&jvm, &image).await?;
            assert_eq!(image.get_pixel(0, 0).r, 255);
            assert_eq!(image.get_pixel(1, 0).r, 0);
            assert_eq!(image.get_pixel(2, 0).r, 255);
            Ok(())
        })
        .unwrap();
    }
}
