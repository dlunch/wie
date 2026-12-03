use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::lcdui::Command;

// class javax.microedition.lcdui.Spacer
#[java_class(name = "javax/microedition/lcdui/Spacer", extends = "javax/microedition/lcdui/Item", public)]
pub struct Spacer {
    #[field(private)]
    minWidth: i32,
    #[field(private)]
    minHeight: i32,
}

#[java_methods]
impl Spacer {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, min_width: i32, min_height: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Spacer::<init>({this:?}, {min_width}, {min_height})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/lcdui/Item", "<init>", "()V", ()).await?;
        jvm.invoke_special(
            &this,
            "javax/microedition/lcdui/Spacer",
            "setMinimumSize",
            "(II)V",
            (min_width, min_height),
        )
        .await
    }

    #[method(public)]
    async fn set_minimum_size(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        min_width: i32,
        min_height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Spacer::setMinimumSize({this:?}, {min_width}, {min_height})");

        if min_width < 0 || min_height < 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Negative Spacer size").await);
        }

        let min_width = min_width.min(context.system().platform().screen().width() as i32);
        jvm.put_field(&mut this, "javax/microedition/lcdui/Spacer", "minWidth", "I", min_width)
            .await?;
        jvm.put_field(&mut this, "javax/microedition/lcdui/Spacer", "minHeight", "I", min_height)
            .await?;
        jvm.invoke_virtual(&this, "javax/microedition/lcdui/Item", "invalidate", "(Z)V", (true,))
            .await
    }

    #[method(public)]
    async fn set_label(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, label: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Spacer::setLabel({this:?}, {label:?})");

        Err(jvm.exception("java/lang/IllegalStateException", "Spacer cannot have a label").await)
    }

    #[method(public)]
    async fn add_command(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, command: ClassInstanceRef<Command>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Spacer::addCommand({this:?}, {command:?})");

        Err(jvm.exception("java/lang/IllegalStateException", "Spacer cannot have commands").await)
    }

    #[method(public)]
    async fn set_default_command(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        command: ClassInstanceRef<Command>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Spacer::setDefaultCommand({this:?}, {command:?})");

        Err(jvm.exception("java/lang/IllegalStateException", "Spacer cannot have commands").await)
    }

    #[method]
    async fn minimum_content_width(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.Spacer::minimumContentWidth({this:?})");

        jvm.get_field(&this, "javax/microedition/lcdui/Spacer", "minWidth", "I").await
    }

    #[method]
    async fn minimum_content_height(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.Spacer::minimumContentHeight({this:?})");

        jvm.get_field(&this, "javax/microedition/lcdui/Spacer", "minHeight", "I").await
    }

    #[method]
    async fn measure_height(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, width: i32) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.Spacer::measureHeight({this:?}, {width})");

        jvm.invoke_virtual(&this, "javax/microedition/lcdui/Item", "getPreferredHeight", "()I", ())
            .await
    }
}
