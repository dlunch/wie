use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::Image as MidpImage;

use super::{ExtendedImage, bitmap_pair, masked_image, paint_canvas};

// class com.siemens.mp.game.Sprite
#[java_class(name = "com/siemens/mp/game/Sprite", extends = "com/siemens/mp/game/GraphicObject", public)]
pub struct Sprite {
    #[field(private)]
    image: ClassInstanceRef<MidpImage>,
    #[field(private)]
    x: i32,
    #[field(private)]
    y: i32,
    #[field(private)]
    frame: i32,
    #[field(private)]
    frames: i32,
    #[field(private)]
    collisionX: i32,
    #[field(private)]
    collisionY: i32,
    #[field(private)]
    collisionWidth: i32,
    #[field(private)]
    collisionHeight: i32,
}

#[java_methods]
impl Sprite {
    #[method(constructor, public)]
    async fn init_images(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        pixels: ClassInstanceRef<MidpImage>,
        mask: ClassInstanceRef<MidpImage>,
        frames: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.Sprite::<init>({this:?}, {pixels:?}, {mask:?}, {frames})");

        let _: () = jvm
            .invoke_special(&this, "com/siemens/mp/game/GraphicObject", "<init>", "()V", ())
            .await?;
        let source = MidpImage::image(jvm, &pixels).await?;
        let w = source.width() as i32;
        let h = source.height() as i32;
        if w % 8 != 0 || frames <= 0 || h % frames != 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Invalid frame dimensions").await);
        }
        let image = masked_image(jvm, pixels, mask).await?;
        jvm.put_field(&mut this, "com/siemens/mp/game/Sprite", "frames", "I", frames).await?;
        jvm.put_field(&mut this, "com/siemens/mp/game/Sprite", "collisionWidth", "I", w).await?;
        jvm.put_field(&mut this, "com/siemens/mp/game/Sprite", "collisionHeight", "I", h / frames)
            .await?;
        jvm.put_field(
            &mut this,
            "com/siemens/mp/game/Sprite",
            "image",
            "Ljavax/microedition/lcdui/Image;",
            image,
        )
        .await
    }

    #[method(constructor, public)]
    async fn init_extended(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        pixels: ClassInstanceRef<ExtendedImage>,
        mask: ClassInstanceRef<ExtendedImage>,
        frames: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.Sprite::<init>({this:?}, {pixels:?}, {mask:?}, {frames})");

        let pixels: ClassInstanceRef<MidpImage> = jvm
            .invoke_virtual(
                &pixels,
                "com/siemens/mp/game/ExtendedImage",
                "getImage",
                "()Ljavax/microedition/lcdui/Image;",
                (),
            )
            .await?;
        let mask: ClassInstanceRef<MidpImage> = if mask.is_null() {
            None.into()
        } else {
            jvm.invoke_virtual(
                &mask,
                "com/siemens/mp/game/ExtendedImage",
                "getImage",
                "()Ljavax/microedition/lcdui/Image;",
                (),
            )
            .await?
        };
        jvm.invoke_special(
            &this,
            "com/siemens/mp/game/Sprite",
            "<init>",
            "(Ljavax/microedition/lcdui/Image;Ljavax/microedition/lcdui/Image;I)V",
            (pixels, mask, frames),
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    #[method(constructor, public)]
    async fn init_bits(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        pixels: ClassInstanceRef<Array<i8>>,
        pixel_offset: i32,
        width: i32,
        height: i32,
        mask: ClassInstanceRef<Array<i8>>,
        mask_offset: i32,
        frames: i32,
    ) -> JvmResult<()> {
        tracing::debug!(
            "com.siemens.mp.game.Sprite::<init>({this:?}, {pixels:?}, {pixel_offset}, {width}, {height}, {mask:?}, {mask_offset}, {frames})"
        );

        if pixel_offset != 0 || mask_offset != 0 || width <= 0 || width % 8 != 0 || height <= 0 || frames <= 0 {
            return Err(jvm
                .exception("java/lang/IllegalArgumentException", "Invalid sprite dimensions or offsets")
                .await);
        }
        let length = jvm.array_length(&pixels).await?;
        let stride = (width / 8) as usize;
        let rows = length / stride;
        if !length.is_multiple_of(stride)
            || rows as i64 != i64::from(height) * i64::from(frames)
            || (!mask.is_null() && jvm.array_length(&mask).await? != length)
        {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Invalid sprite bitmap length").await);
        }
        let (pixels, mask) = bitmap_pair(jvm, pixels, mask, width, rows as i32).await?;
        jvm.invoke_special(
            &this,
            "com/siemens/mp/game/Sprite",
            "<init>",
            "(Ljavax/microedition/lcdui/Image;Ljavax/microedition/lcdui/Image;I)V",
            (pixels, mask, frames),
        )
        .await
    }

    #[method(public)]
    async fn get_x_position(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.game.Sprite::getXPosition({this:?})");

        jvm.get_field(&this, "com/siemens/mp/game/Sprite", "x", "I").await
    }

    #[method(public)]
    async fn get_y_position(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.game.Sprite::getYPosition({this:?})");

        jvm.get_field(&this, "com/siemens/mp/game/Sprite", "y", "I").await
    }

    #[method(public)]
    async fn get_frame(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.game.Sprite::getFrame({this:?})");

        jvm.get_field(&this, "com/siemens/mp/game/Sprite", "frame", "I").await
    }

    #[method(public)]
    async fn set_position(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, x: i32, y: i32) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.Sprite::setPosition({this:?}, {x}, {y})");

        jvm.put_field(&mut this, "com/siemens/mp/game/Sprite", "x", "I", x).await?;
        jvm.put_field(&mut this, "com/siemens/mp/game/Sprite", "y", "I", y).await
    }

    #[method(public)]
    async fn set_frame(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, frame: i32) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.Sprite::setFrame({this:?}, {frame})");

        let count: i32 = jvm.get_field(&this, "com/siemens/mp/game/Sprite", "frames", "I").await?;
        if !(0..count).contains(&frame) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Frame outside sprite").await);
        }
        jvm.put_field(&mut this, "com/siemens/mp/game/Sprite", "frame", "I", frame).await
    }

    #[method(public)]
    async fn set_collision_rectangle(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.Sprite::setCollisionRectangle({this:?}, {x}, {y}, {width}, {height})");

        jvm.put_field(&mut this, "com/siemens/mp/game/Sprite", "collisionX", "I", x).await?;
        jvm.put_field(&mut this, "com/siemens/mp/game/Sprite", "collisionY", "I", y).await?;
        jvm.put_field(&mut this, "com/siemens/mp/game/Sprite", "collisionWidth", "I", width)
            .await?;
        jvm.put_field(&mut this, "com/siemens/mp/game/Sprite", "collisionHeight", "I", height)
            .await?;
        Ok(())
    }

    #[method(public)]
    async fn is_colliding_with_pos(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32) -> JvmResult<bool> {
        tracing::debug!("com.siemens.mp.game.Sprite::isCollidingWithPos({this:?}, {x}, {y})");

        let [left, top, right, bottom] = collision_bounds(jvm, &this).await?;
        Ok((left..right).contains(&i64::from(x)) && (top..bottom).contains(&i64::from(y)))
    }

    #[method(public)]
    async fn is_colliding_with(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, other: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("com.siemens.mp.game.Sprite::isCollidingWith({this:?}, {other:?})");

        let [l, t, r, b] = collision_bounds(jvm, &this).await?;
        let [ol, ot, or, ob] = collision_bounds(jvm, &other).await?;
        Ok(l.max(ol) < r.min(or) && t.max(ot) < b.min(ob))
    }

    #[method]
    async fn paint(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        target: ClassInstanceRef<MidpImage>,
        origin_x: i32,
        origin_y: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.Sprite::paint({this:?}, {target:?}, {origin_x}, {origin_y})");
        let (mut canvas, clip) = paint_canvas(jvm, &target, origin_x, origin_y).await?;
        let image: ClassInstanceRef<MidpImage> = jvm
            .get_field(&this, "com/siemens/mp/game/Sprite", "image", "Ljavax/microedition/lcdui/Image;")
            .await?;
        let x: i32 = jvm.get_field(&this, "com/siemens/mp/game/Sprite", "x", "I").await?;
        let y: i32 = jvm.get_field(&this, "com/siemens/mp/game/Sprite", "y", "I").await?;
        let frames: i32 = jvm.get_field(&this, "com/siemens/mp/game/Sprite", "frames", "I").await?;
        let frame: i32 = jvm.get_field(&this, "com/siemens/mp/game/Sprite", "frame", "I").await?;
        let source = MidpImage::image(jvm, &image).await?;
        let height = source.height() as i32 / frames;
        canvas.draw(
            origin_x.saturating_add(x),
            origin_y.saturating_add(y),
            source.width(),
            height as u32,
            &*source,
            0,
            height * frame,
            clip,
        );
        Ok(())
    }
}

async fn collision_bounds(jvm: &Jvm, this: &ClassInstanceRef<Sprite>) -> JvmResult<[i64; 4]> {
    let x = i64::from(jvm.get_field::<i32>(this, "com/siemens/mp/game/Sprite", "x", "I").await?);
    let y = i64::from(jvm.get_field::<i32>(this, "com/siemens/mp/game/Sprite", "y", "I").await?);
    let dx = i64::from(jvm.get_field::<i32>(this, "com/siemens/mp/game/Sprite", "collisionX", "I").await?);
    let dy = i64::from(jvm.get_field::<i32>(this, "com/siemens/mp/game/Sprite", "collisionY", "I").await?);
    let w = i64::from(jvm.get_field::<i32>(this, "com/siemens/mp/game/Sprite", "collisionWidth", "I").await?);
    let h = i64::from(jvm.get_field::<i32>(this, "com/siemens/mp/game/Sprite", "collisionHeight", "I").await?);
    Ok([x + dx, y + dy, x + dx + w, y + dy + h])
}
