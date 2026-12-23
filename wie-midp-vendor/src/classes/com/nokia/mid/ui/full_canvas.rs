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
