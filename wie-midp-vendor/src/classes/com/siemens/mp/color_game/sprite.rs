use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::{Graphics, Image, game::Sprite as MidpSprite};

// Frames, collision and painting are handled by a MIDP Sprite this class wraps, because a Siemens Sprite must be a Siemens Layer.
// class com.siemens.mp.color_game.Sprite
#[java_class(name = "com/siemens/mp/color_game/Sprite", extends = "com/siemens/mp/color_game/Layer", public)]
pub struct Sprite {
    #[field(private)]
    sprite: ClassInstanceRef<MidpSprite>,
}

#[java_methods]
impl Sprite {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, image: ClassInstanceRef<Image>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.color_game.Sprite::<init>({this:?}, {image:?})");

        let sprite = jvm
            .new_class(
                "javax/microedition/lcdui/game/Sprite",
                "(Ljavax/microedition/lcdui/Image;)V",
                (image.clone(),),
            )
            .await?;
        let _: () = jvm
            .invoke_special(
                &this,
                "com/siemens/mp/color_game/Layer",
                "<init>",
                "(Ljavax/microedition/lcdui/Image;)V",
                (image,),
            )
            .await?;
        jvm.put_field(
            &mut this,
            "com/siemens/mp/color_game/Sprite",
            "sprite",
            "Ljavax/microedition/lcdui/game/Sprite;",
            sprite,
        )
        .await
    }

    #[method(constructor, public)]
    async fn init_with_frames(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        image: ClassInstanceRef<Image>,
        frame_width: i32,
        frame_height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.color_game.Sprite::<init>({this:?}, {image:?}, {frame_width}, {frame_height})");

        let sprite = jvm
            .new_class(
                "javax/microedition/lcdui/game/Sprite",
                "(Ljavax/microedition/lcdui/Image;II)V",
                (image.clone(), frame_width, frame_height),
            )
            .await?;
        let _: () = jvm
            .invoke_special(&this, "com/siemens/mp/color_game/Layer", "<init>", "(II)V", (frame_width, frame_height))
            .await?;
        let _: () = jvm
            .invoke_virtual(
                &this,
                "com/siemens/mp/color_game/Layer",
                "setLayerImage",
                "(Ljavax/microedition/lcdui/Image;)V",
                (image,),
            )
            .await?;
        jvm.put_field(
            &mut this,
            "com/siemens/mp/color_game/Sprite",
            "sprite",
            "Ljavax/microedition/lcdui/game/Sprite;",
            sprite,
        )
        .await
    }

    #[method(constructor, public)]
    async fn init_with_sprite(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, source: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.color_game.Sprite::<init>({this:?}, {source:?})");

        let source_sprite = Self::synced_sprite(jvm, &source).await?;
        let sprite = jvm
            .new_class(
                "javax/microedition/lcdui/game/Sprite",
                "(Ljavax/microedition/lcdui/game/Sprite;)V",
                (source_sprite,),
            )
            .await?;

        let mut values = [0; 4];
        for (value, getter) in values.iter_mut().zip(["getWidth", "getHeight", "getX", "getY"]) {
            *value = jvm
                .invoke_virtual(&source, "javax/microedition/lcdui/game/Layer", getter, "()I", ())
                .await?;
        }
        let [width, height, x, y] = values;
        let visible: bool = jvm
            .invoke_virtual(&source, "javax/microedition/lcdui/game/Layer", "isVisible", "()Z", ())
            .await?;
        let image: ClassInstanceRef<Image> = jvm
            .invoke_virtual(
                &source,
                "com/siemens/mp/color_game/Layer",
                "getLayerImage",
                "()Ljavax/microedition/lcdui/Image;",
                (),
            )
            .await?;

        let _: () = jvm
            .invoke_special(&this, "com/siemens/mp/color_game/Layer", "<init>", "(II)V", (width, height))
            .await?;
        let _: () = jvm
            .invoke_virtual(&this, "javax/microedition/lcdui/game/Layer", "setPosition", "(II)V", (x, y))
            .await?;
        let _: () = jvm
            .invoke_virtual(&this, "javax/microedition/lcdui/game/Layer", "setVisible", "(Z)V", (visible,))
            .await?;
        let _: () = jvm
            .invoke_virtual(
                &this,
                "com/siemens/mp/color_game/Layer",
                "setLayerImage",
                "(Ljavax/microedition/lcdui/Image;)V",
                (image,),
            )
            .await?;
        jvm.put_field(
            &mut this,
            "com/siemens/mp/color_game/Sprite",
            "sprite",
            "Ljavax/microedition/lcdui/game/Sprite;",
            sprite,
        )
        .await
    }

    #[method(public)]
    async fn set_image(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        image: ClassInstanceRef<Image>,
        frame_width: i32,
        frame_height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.color_game.Sprite::setImage({this:?}, {image:?}, {frame_width}, {frame_height})");

        let sprite = Self::sprite(jvm, &this).await?;
        let _: () = jvm
            .invoke_virtual(
                &sprite,
                "javax/microedition/lcdui/game/Sprite",
                "setImage",
                "(Ljavax/microedition/lcdui/Image;II)V",
                (image.clone(), frame_width, frame_height),
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(&this, "com/siemens/mp/color_game/Layer", "setWidth", "(I)V", (frame_width,))
            .await?;
        let _: () = jvm
            .invoke_virtual(&this, "com/siemens/mp/color_game/Layer", "setHeight", "(I)V", (frame_height,))
            .await?;
        jvm.invoke_virtual(
            &this,
            "com/siemens/mp/color_game/Layer",
            "setLayerImage",
            "(Ljavax/microedition/lcdui/Image;)V",
            (image,),
        )
        .await
    }

    #[method(public)]
    async fn set_frame(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, sequence_index: i32) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.color_game.Sprite::setFrame({this:?}, {sequence_index})");

        let sprite = Self::sprite(jvm, &this).await?;
        jvm.invoke_virtual(&sprite, "javax/microedition/lcdui/game/Sprite", "setFrame", "(I)V", (sequence_index,))
            .await
    }

    #[method(public)]
    async fn get_frame(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.color_game.Sprite::getFrame({this:?})");

        let sprite = Self::sprite(jvm, &this).await?;
        jvm.invoke_virtual(&sprite, "javax/microedition/lcdui/game/Sprite", "getFrame", "()I", ())
            .await
    }

    #[method(public)]
    async fn get_raw_frame_count(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.color_game.Sprite::getRawFrameCount({this:?})");

        let sprite = Self::sprite(jvm, &this).await?;
        jvm.invoke_virtual(&sprite, "javax/microedition/lcdui/game/Sprite", "getRawFrameCount", "()I", ())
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
        tracing::debug!("com.siemens.mp.color_game.Sprite::setCollisionRectangle({this:?}, {x}, {y}, {width}, {height})");

        let sprite = Self::sprite(jvm, &this).await?;
        jvm.invoke_virtual(
            &sprite,
            "javax/microedition/lcdui/game/Sprite",
            "defineCollisionRectangle",
            "(IIII)V",
            (x, y, width, height),
        )
        .await
    }

    #[method(public)]
    async fn collides_with(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        other: ClassInstanceRef<Self>,
        pixel_level: bool,
    ) -> JvmResult<bool> {
        tracing::debug!("com.siemens.mp.color_game.Sprite::collidesWith({this:?}, {other:?}, {pixel_level})");

        let sprite = Self::synced_sprite(jvm, &this).await?;
        let other_sprite = Self::synced_sprite(jvm, &other).await?;
        jvm.invoke_virtual(
            &sprite,
            "javax/microedition/lcdui/game/Sprite",
            "collidesWith",
            "(Ljavax/microedition/lcdui/game/Sprite;Z)Z",
            (other_sprite, pixel_level),
        )
        .await
    }

    #[method(public)]
    async fn paint(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, g: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.color_game.Sprite::paint({this:?}, {g:?})");

        let sprite = Self::synced_sprite(jvm, &this).await?;
        jvm.invoke_virtual(
            &sprite,
            "javax/microedition/lcdui/game/Sprite",
            "paint",
            "(Ljavax/microedition/lcdui/Graphics;)V",
            (g,),
        )
        .await
    }

    async fn sprite(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<MidpSprite>> {
        jvm.get_field(
            this,
            "com/siemens/mp/color_game/Sprite",
            "sprite",
            "Ljavax/microedition/lcdui/game/Sprite;",
        )
        .await
    }

    // The wrapped sprite takes the position and visibility the app last set on this layer before it paints or collides.
    async fn synced_sprite(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<MidpSprite>> {
        let sprite = Self::sprite(jvm, this).await?;

        let x: i32 = jvm.invoke_virtual(this, "javax/microedition/lcdui/game/Layer", "getX", "()I", ()).await?;
        let y: i32 = jvm.invoke_virtual(this, "javax/microedition/lcdui/game/Layer", "getY", "()I", ()).await?;
        let visible: bool = jvm
            .invoke_virtual(this, "javax/microedition/lcdui/game/Layer", "isVisible", "()Z", ())
            .await?;
        let _: () = jvm
            .invoke_virtual(&sprite, "javax/microedition/lcdui/game/Layer", "setPosition", "(II)V", (x, y))
            .await?;
        let _: () = jvm
            .invoke_virtual(&sprite, "javax/microedition/lcdui/game/Layer", "setVisible", "(Z)V", (visible,))
            .await?;

        Ok(sprite)
    }
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, vec::Vec};

    use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
    use test_utils::run_jvm_test;
    use wie_midp::classes::javax::microedition::lcdui::{Graphics, Image};

    const LAYER: &str = "com/siemens/mp/color_game/Layer";
    const LAYER_MANAGER: &str = "com/siemens/mp/color_game/LayerManager";
    const SPRITE: &str = "com/siemens/mp/color_game/Sprite";
    const WHITE: i32 = 0xffffffu32 as i32;
    const RED: i32 = 0xff0000;
    const BLUE: i32 = 0x0000ff;

    async fn filled_image(jvm: &Jvm, width: i32, height: i32, color: i32) -> JvmResult<ClassInstanceRef<Image>> {
        let image: ClassInstanceRef<Image> = jvm
            .invoke_static(
                "javax/microedition/lcdui/Image",
                "createImage",
                "(II)Ljavax/microedition/lcdui/Image;",
                (width, height),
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
        let _: () = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "setColor", "(I)V", (color,))
            .await?;
        let _: () = jvm
            .invoke_virtual(
                &graphics,
                "javax/microedition/lcdui/Graphics",
                "fillRect",
                "(IIII)V",
                (0, 0, width, height),
            )
            .await?;

        Ok(image)
    }

    #[test]
    fn layers_paint_and_collide_at_the_position_set_on_the_siemens_layer() {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]), |jvm| async move {
            let red = filled_image(&jvm, 2, 2, RED).await?;
            let sprite = jvm.new_class(SPRITE, "(Ljavax/microedition/lcdui/Image;)V", (red.clone(),)).await?;
            let other = jvm.new_class(SPRITE, "(Ljavax/microedition/lcdui/Image;)V", (red,)).await?;
            let blue = filled_image(&jvm, 2, 2, BLUE).await?;
            let tiled_layer = jvm
                .new_class(
                    "com/siemens/mp/color_game/TiledLayer",
                    "(IILjavax/microedition/lcdui/Image;II)V",
                    (2, 1, blue, 2, 2),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&tiled_layer, "com/siemens/mp/color_game/TiledLayer", "setCell", "(III)V", (1, 0, 1))
                .await?;

            let _: () = jvm.invoke_virtual(&sprite, LAYER, "setPosition", "(II)V", (10, 2)).await?;
            let _: () = jvm.invoke_virtual(&tiled_layer, LAYER, "setPosition", "(II)V", (20, 2)).await?;

            let manager = jvm.new_class(LAYER_MANAGER, "()V", ()).await?;
            for layer in [sprite.clone(), tiled_layer.clone()] {
                assert!(jvm.is_instance(&*layer, LAYER));
                let _: () = jvm
                    .invoke_virtual(&manager, LAYER_MANAGER, "append", "(Lcom/siemens/mp/color_game/Layer;)V", (layer,))
                    .await?;
            }
            let first: ClassInstanceRef<()> = jvm
                .invoke_virtual(&manager, LAYER_MANAGER, "getLayerAt", "(I)Lcom/siemens/mp/color_game/Layer;", (0,))
                .await?;
            assert!(jvm.is_instance(&**first, SPRITE));

            let canvas = filled_image(&jvm, 30, 5, WHITE).await?;
            let graphics: ClassInstanceRef<Graphics> = jvm
                .invoke_virtual(
                    &canvas,
                    "javax/microedition/lcdui/Image",
                    "getGraphics",
                    "()Ljavax/microedition/lcdui/Graphics;",
                    (),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &manager,
                    LAYER_MANAGER,
                    "paint",
                    "(Ljavax/microedition/lcdui/Graphics;II)V",
                    (graphics, 0, 0),
                )
                .await?;
            let row: ClassInstanceRef<Array<i32>> = jvm.instantiate_array("I", 30).await?.into();
            let _: () = jvm
                .invoke_virtual(
                    &canvas,
                    "javax/microedition/lcdui/Image",
                    "getRGB",
                    "([IIIIIII)V",
                    (row.clone(), 0, 30, 0, 2, 30, 1),
                )
                .await?;
            let row: Vec<i32> = jvm.load_array(&row, 0, 30).await?;
            for (x, expected) in [(9, WHITE), (10, RED), (11, RED), (12, WHITE), (20, WHITE), (22, BLUE), (23, BLUE)] {
                assert_eq!(row[x] & 0xffffff, expected, "x={x}");
            }

            for (x, expected) in [(11, true), (12, false)] {
                let _: () = jvm.invoke_virtual(&other, LAYER, "setPosition", "(II)V", (x, 3)).await?;
                let collides: bool = jvm
                    .invoke_virtual(
                        &sprite,
                        SPRITE,
                        "collidesWith",
                        "(Lcom/siemens/mp/color_game/Sprite;Z)Z",
                        (other.clone(), true),
                    )
                    .await?;
                assert_eq!(collides, expected, "x={x}");
            }

            Ok(())
        })
        .unwrap();
    }
}
