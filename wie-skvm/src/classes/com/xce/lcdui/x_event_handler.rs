use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class com.xce.lcdui.XEventHandler
#[java_class(name = "com/xce/lcdui/XEventHandler", public)]
pub struct XEventHandler {
    #[field(public, static)]
    eventHandler: ClassInstanceRef<Self>,
}

#[java_methods]
impl XEventHandler {
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("com.xce.lcdui.XEventHandler::<clinit>()");

        let event_handler = jvm.new_class("com/xce/lcdui/XEventHandler", "()V", ()).await?;
        jvm.put_static_field(
            "com/xce/lcdui/XEventHandler",
            "eventHandler",
            "Lcom/xce/lcdui/XEventHandler;",
            event_handler,
        )
        .await
    }

    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.xce.lcdui.XEventHandler::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(public)]
    async fn restore_display(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::warn!("stub com.xce.lcdui.XEventHandler::restoreDisplay({this:?})");

        Ok(())
    }
}
