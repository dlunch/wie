use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::canvas::Clip;
use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::lcdui::{Display, Graphics, Image};

// class javax.microedition.lcdui.game.GameCanvas
#[java_class(
    name = "javax/microedition/lcdui/game/GameCanvas",
    extends = "javax/microedition/lcdui/Canvas",
    public,
    abstract
)]
pub struct GameCanvas {
    #[field(private)]
    offscreenImage: ClassInstanceRef<Image>,
}

#[java_methods]
impl GameCanvas {
    #[method(constructor, protected)]
    async fn init(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, suppress_key_events: bool) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.GameCanvas::<init>({this:?}, {suppress_key_events})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/lcdui/Canvas", "<init>", "()V", ()).await?;

        // The buffer must cover the full screen even when the reported Canvas area is smaller.
        let screen = context.system().platform().screen();
        let (width, height) = (screen.width() as i32, screen.height() as i32);

        let image: ClassInstanceRef<Image> = jvm
            .invoke_static(
                "javax/microedition/lcdui/Image",
                "createImage",
                "(II)Ljavax/microedition/lcdui/Image;",
                (width, height),
            )
            .await?;

        jvm.put_field(
            &this,
            "javax/microedition/lcdui/game/GameCanvas",
            "offscreenImage",
            "Ljavax/microedition/lcdui/Image;",
            image,
        )
        .await?;

        Ok(())
    }

    async fn offscreen_image(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Image>> {
        jvm.get_field(
            this,
            "javax/microedition/lcdui/game/GameCanvas",
            "offscreenImage",
            "Ljavax/microedition/lcdui/Image;",
        )
        .await
    }

    #[method(protected)]
    async fn get_graphics(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Graphics>> {
        tracing::debug!("javax.microedition.lcdui.game.GameCanvas::getGraphics({this:?})");

        let offscreen_image = Self::offscreen_image(jvm, &this).await?;
        jvm.invoke_virtual(
            &offscreen_image,
            "javax/microedition/lcdui/Image",
            "getGraphics",
            "()Ljavax/microedition/lcdui/Graphics;",
            (),
        )
        .await
    }

    #[method(public)]
    async fn flush_graphics(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.game.GameCanvas::flushGraphics({this:?})");

        let image = Self::offscreen_image(jvm, &this).await?;
        Display::flush_image(jvm, context, this.instance.into(), image, None).await
    }

    #[method(name = "flushGraphics", public)]
    async fn flush_graphics_region(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.game.GameCanvas::flushGraphics({this:?}, {x}, {y}, {width}, {height})");

        if width <= 0 || height <= 0 {
            return Ok(());
        }
        let region = Clip {
            x,
            y,
            width: width as u32,
            height: height as u32,
        };
        let image = Self::offscreen_image(jvm, &this).await?;
        Display::flush_image(jvm, context, this.instance.into(), image, Some(region)).await
    }

    #[method(public)]
    async fn get_key_states(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.game.GameCanvas::getKeyStates({this:?})");

        let held: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Displayable", "heldGameKeys", "I").await?;
        let pressed: i32 = jvm
            .get_field(&this, "javax/microedition/lcdui/Displayable", "pressedGameKeys", "I")
            .await?;
        // Presses since the last call stay reported once, so a quick tap between two polls is not lost.
        jvm.put_field(&this, "javax/microedition/lcdui/Displayable", "pressedGameKeys", "I", 0)
            .await?;

        let shown: bool = jvm
            .invoke_virtual(&this, "javax/microedition/lcdui/Displayable", "isShown", "()Z", ())
            .await?;
        Ok(if shown { held | pressed } else { 0 })
    }

    #[method(public)]
    async fn paint(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, g: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.game.GameCanvas::paint({this:?}, {g:?})");

        let offscreen_image = Self::offscreen_image(jvm, &this).await?;

        let _: () = jvm
            .invoke_virtual(
                &g,
                "javax/microedition/lcdui/Graphics",
                "drawImage",
                "(Ljavax/microedition/lcdui/Image;III)V",
                (offscreen_image, 0, 0, 0),
            )
            .await?;

        Ok(())
    }
}
