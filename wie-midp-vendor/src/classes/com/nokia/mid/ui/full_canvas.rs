use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::{Command, CommandListener};

// abstract class com.nokia.mid.ui.FullCanvas
#[java_class(name = "com/nokia/mid/ui/FullCanvas", extends = "javax/microedition/lcdui/Canvas", public, abstract)]
pub struct FullCanvas {
    #[field(public, static, final)]
    KEY_UP_ARROW: i32,
    #[field(public, static, final)]
    KEY_DOWN_ARROW: i32,
    #[field(public, static, final)]
    KEY_LEFT_ARROW: i32,
    #[field(public, static, final)]
    KEY_RIGHT_ARROW: i32,
    #[field(public, static, final)]
    KEY_SOFTKEY3: i32,
    #[field(public, static, final)]
    KEY_SOFTKEY1: i32,
    #[field(public, static, final)]
    KEY_SOFTKEY2: i32,
    #[field(public, static, final)]
    KEY_SEND: i32,
    #[field(public, static, final)]
    KEY_END: i32,
}

#[java_methods]
impl FullCanvas {
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("com.nokia.mid.ui.FullCanvas::<clinit>()");

        for (name, code) in [
            ("KEY_UP_ARROW", -1),
            ("KEY_DOWN_ARROW", -2),
            ("KEY_LEFT_ARROW", -3),
            ("KEY_RIGHT_ARROW", -4),
            ("KEY_SOFTKEY3", -5),
            ("KEY_SOFTKEY1", -6),
            ("KEY_SOFTKEY2", -7),
            ("KEY_SEND", -10),
            ("KEY_END", -11),
        ] {
            jvm.put_static_field("com/nokia/mid/ui/FullCanvas", name, "I", code).await?;
        }
        Ok(())
    }

    #[method(constructor, protected)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.nokia.mid.ui.FullCanvas::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/lcdui/Canvas", "<init>", "()V", ()).await?;
        jvm.invoke_special(&this, "javax/microedition/lcdui/Canvas", "setFullScreenMode", "(Z)V", (true,))
            .await
    }

    #[method(public)]
    async fn add_command(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, command: ClassInstanceRef<Command>) -> JvmResult<()> {
        tracing::debug!("com.nokia.mid.ui.FullCanvas::addCommand({this:?}, {command:?})");

        Err(jvm
            .exception("java/lang/IllegalStateException", "FullCanvas does not support commands")
            .await)
    }

    #[method(public)]
    async fn set_command_listener(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        listener: ClassInstanceRef<CommandListener>,
    ) -> JvmResult<()> {
        tracing::debug!("com.nokia.mid.ui.FullCanvas::setCommandListener({this:?}, {listener:?})");

        Err(jvm
            .exception("java/lang/IllegalStateException", "FullCanvas does not support commands")
            .await)
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use jvm::{ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
    use jvm_class_proto::{java_class, java_methods};

    use test_utils::run_jvm_test;
    use wie_jvm_support::WieJvmContext;
    use wie_midp::classes::{
        javax::microedition::lcdui::{Canvas, Graphics},
        net::wie::{KeyboardEventType, MIDPKeyCode},
    };

    #[java_class(name = "test/FullCanvas", extends = "com/nokia/mid/ui/FullCanvas", public)]
    struct TestFullCanvas {
        #[field(public)]
        pressed: i32,
    }

    #[java_methods]
    impl TestFullCanvas {
        #[method(constructor, public)]
        async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<()>) -> JvmResult<()> {
            jvm.invoke_special(&this, "com/nokia/mid/ui/FullCanvas", "<init>", "()V", ()).await
        }

        #[method(protected)]
        async fn paint(_: &Jvm, _: &mut WieJvmContext, _: ClassInstanceRef<()>, _: ClassInstanceRef<Graphics>) -> JvmResult<()> {
            Ok(())
        }

        #[method(protected)]
        async fn key_pressed(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<()>, code: i32) -> JvmResult<()> {
            jvm.put_field(&this, "test/FullCanvas", "pressed", "I", code).await
        }
    }

    #[test]
    fn full_canvas_initializes_and_translates_key_events() {
        run_jvm_test(
            Box::new([
                wie_midp::get_protos().into(),
                crate::get_protos().into(),
                [TestFullCanvas::as_proto()].into(),
            ]),
            |jvm| async move {
                Canvas::set_key_codes(&jvm, [(MIDPKeyCode::UP, -1)]).await?;
                let canvas = jvm.new_class("test/FullCanvas", "()V", ()).await?;
                let title = JavaLangString::from_rust_string(&jvm, "Fullscreen canvas").await?;
                let _: () = jvm
                    .invoke_virtual(
                        &canvas,
                        "javax/microedition/lcdui/Displayable",
                        "setTitle",
                        "(Ljava/lang/String;)V",
                        (title,),
                    )
                    .await?;
                assert_eq!(
                    jvm.invoke_virtual::<_, i32>(&canvas, "javax/microedition/lcdui/Canvas", "getHeight", "()I", ())
                        .await?,
                    240
                );

                let display = jvm.new_class("javax/microedition/lcdui/Display", "()V", ()).await?;
                let _: () = jvm
                    .invoke_virtual(
                        &display,
                        "javax/microedition/lcdui/Display",
                        "setCurrent",
                        "(Ljavax/microedition/lcdui/Displayable;)V",
                        (canvas.clone(),),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        &display,
                        "javax/microedition/lcdui/Display",
                        "handleKeyEvent",
                        "(II)V",
                        (KeyboardEventType::KeyPressed as i32, MIDPKeyCode::UP as i32),
                    )
                    .await?;
                assert_eq!(jvm.get_field::<i32>(&canvas, "test/FullCanvas", "pressed", "I").await?, -1);
                let action: i32 = jvm
                    .invoke_virtual(&canvas, "com/nokia/mid/ui/FullCanvas", "getGameAction", "(I)I", (-1,))
                    .await?;
                assert_eq!(action, 1);
                Ok(())
            },
        )
        .unwrap();
    }
}
