use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::{Graphics, Image, game::Layer as MidpLayer};

const LAYER_CLASS: &str = "com/siemens/mp/color_game/Layer";
const MIDP_LAYER: &str = "javax/microedition/lcdui/game/Layer";
const MIDP_SPRITE: &str = "javax/microedition/lcdui/game/Sprite";
const MIDP_MANAGER: &str = "javax/microedition/lcdui/game/LayerManager";

#[java_class(
    name = "com/siemens/mp/color_game/GameCanvas",
    extends = "javax/microedition/lcdui/game/GameCanvas",
    public,
    abstract
)]
pub struct GameCanvas;

#[java_methods]
impl GameCanvas {
    #[method(constructor, protected)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, suppress_key_events: bool) -> JvmResult<()> {
        jvm.invoke_special(
            &this,
            "javax/microedition/lcdui/game/GameCanvas",
            "<init>",
            "(Z)V",
            (suppress_key_events,),
        )
        .await
    }
}

#[java_class(name = "com/siemens/mp/color_game/Layer", public, abstract)]
pub struct Layer {
    #[field(private)]
    delegate: ClassInstanceRef<MidpLayer>,
}

impl Layer {
    pub async fn delegate<T: Sync>(jvm: &Jvm, this: &ClassInstanceRef<T>) -> JvmResult<ClassInstanceRef<MidpLayer>> {
        jvm.get_field(this, LAYER_CLASS, "delegate", "Ljavax/microedition/lcdui/game/Layer;")
            .await
    }
}

#[java_methods]
impl Layer {
    #[method(constructor, protected)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, delegate: ClassInstanceRef<MidpLayer>) -> JvmResult<()> {
        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        jvm.put_field(&mut this, LAYER_CLASS, "delegate", "Ljavax/microedition/lcdui/game/Layer;", delegate)
            .await
    }

    #[method(public)]
    async fn set_position(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32) -> JvmResult<()> {
        jvm.invoke_virtual(&Self::delegate(jvm, &this).await?, MIDP_LAYER, "setPosition", "(II)V", (x, y))
            .await
    }

    #[method(public)]
    async fn set_visible(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, visible: bool) -> JvmResult<()> {
        jvm.invoke_virtual(&Self::delegate(jvm, &this).await?, MIDP_LAYER, "setVisible", "(Z)V", (visible,))
            .await
    }

    #[method(public)]
    async fn is_visible(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        jvm.invoke_virtual(&Self::delegate(jvm, &this).await?, MIDP_LAYER, "isVisible", "()Z", ())
            .await
    }
}

#[java_class(name = "com/siemens/mp/color_game/Sprite", extends = "com/siemens/mp/color_game/Layer", public)]
pub struct Sprite;

#[java_methods]
impl Sprite {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, image: ClassInstanceRef<Image>) -> JvmResult<()> {
        let sprite: ClassInstanceRef<MidpLayer> = jvm.new_class(MIDP_SPRITE, "(Ljavax/microedition/lcdui/Image;)V", (image,)).await?.into();
        jvm.invoke_special(&this, LAYER_CLASS, "<init>", "(Ljavax/microedition/lcdui/game/Layer;)V", (sprite,))
            .await
    }

    #[method(constructor, public)]
    async fn init_frames(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        image: ClassInstanceRef<Image>,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        let sprite: ClassInstanceRef<MidpLayer> = jvm
            .new_class(MIDP_SPRITE, "(Ljavax/microedition/lcdui/Image;II)V", (image, width, height))
            .await?
            .into();
        jvm.invoke_special(&this, LAYER_CLASS, "<init>", "(Ljavax/microedition/lcdui/game/Layer;)V", (sprite,))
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
    async fn collides_with(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        other: ClassInstanceRef<Self>,
        pixel: bool,
    ) -> JvmResult<bool> {
        let other = Layer::delegate(jvm, &other).await?;
        jvm.invoke_virtual(
            &Layer::delegate(jvm, &this).await?,
            MIDP_SPRITE,
            "collidesWith",
            "(Ljavax/microedition/lcdui/game/Sprite;Z)Z",
            (other, pixel),
        )
        .await
    }
}

#[java_class(
    name = "com/siemens/mp/color_game/LayerManager",
    extends = "javax/microedition/lcdui/game/LayerManager",
    public
)]
pub struct LayerManager;

#[java_methods]
impl LayerManager {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        jvm.invoke_special(&this, MIDP_MANAGER, "<init>", "()V", ()).await
    }

    #[method(public)]
    async fn append(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, layer: ClassInstanceRef<Layer>) -> JvmResult<()> {
        let delegate = Layer::delegate(jvm, &layer).await?;
        jvm.invoke_special(&this, MIDP_MANAGER, "append", "(Ljavax/microedition/lcdui/game/Layer;)V", (delegate,))
            .await
    }

    #[method(public)]
    async fn paint(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        graphics: ClassInstanceRef<Graphics>,
        x: i32,
        y: i32,
    ) -> JvmResult<()> {
        jvm.invoke_special(&this, MIDP_MANAGER, "paint", "(Ljavax/microedition/lcdui/Graphics;II)V", (graphics, x, y))
            .await
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use test_utils::run_jvm_test;

    use super::*;

    #[test]
    fn color_game_layer_manager_paints_the_selected_sprite_frame() {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]), |jvm| async move {
            let image_class = "javax/microedition/lcdui/Image";
            let mut pixels = jvm.instantiate_array("I", 2).await?;
            let red = 0xffff0000_u32;
            let green = 0xff00ff00_u32;
            jvm.store_array(&mut pixels, 0, [red as i32, green as i32]).await?;
            let atlas: ClassInstanceRef<Image> = jvm
                .invoke_static(
                    image_class,
                    "createRGBImage",
                    "([IIIZ)Ljavax/microedition/lcdui/Image;",
                    (pixels, 2, 1, true),
                )
                .await?;
            let sprite_class = "com/siemens/mp/color_game/Sprite";
            let manager_class = "com/siemens/mp/color_game/LayerManager";
            let manager = jvm.new_class(manager_class, "()V", ()).await?;
            let front = jvm
                .new_class(sprite_class, "(Ljavax/microedition/lcdui/Image;II)V", (atlas.clone(), 1, 1))
                .await?;
            let back = jvm
                .new_class(sprite_class, "(Ljavax/microedition/lcdui/Image;II)V", (atlas, 1, 1))
                .await?;
            jvm.invoke_virtual::<_, ()>(&front, sprite_class, "setFrame", "(I)V", (1,)).await?;
            for sprite in [&front, &back] {
                jvm.invoke_virtual::<_, ()>(sprite, sprite_class, "setPosition", "(II)V", (1, 0)).await?;
                jvm.invoke_virtual::<_, ()>(
                    &manager,
                    manager_class,
                    "append",
                    "(Lcom/siemens/mp/color_game/Layer;)V",
                    (sprite.clone(),),
                )
                .await?;
            }
            let target: ClassInstanceRef<Image> = jvm
                .invoke_static(image_class, "createImage", "(II)Ljavax/microedition/lcdui/Image;", (4, 1))
                .await?;
            let graphics: ClassInstanceRef<Graphics> = jvm
                .invoke_virtual(&target, image_class, "getGraphics", "()Ljavax/microedition/lcdui/Graphics;", ())
                .await?;

            // The front sprite selects green from the atlas. Hiding it exposes the red sprite behind it.
            for (visible, expected) in [(true, (0, 255, 0)), (false, (255, 0, 0))] {
                jvm.invoke_virtual::<_, ()>(&front, sprite_class, "setVisible", "(Z)V", (visible,))
                    .await?;
                jvm.invoke_virtual::<_, ()>(
                    &manager,
                    manager_class,
                    "paint",
                    "(Ljavax/microedition/lcdui/Graphics;II)V",
                    (graphics.clone(), 1, 0),
                )
                .await?;
                let image = Image::image(&jvm, &target).await?;
                let sprite_pixel = image.get_pixel(2, 0);
                assert_eq!((sprite_pixel.r, sprite_pixel.g, sprite_pixel.b), expected);
                let edge = image.get_pixel(1, 0);
                assert_eq!((edge.r, edge.g, edge.b), (255, 255, 255));
            }
            Ok(())
        })
        .unwrap();
    }
}
