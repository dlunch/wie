use alloc::sync::Arc;

use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use crate::{CletContext, classes::org::kwis::msp::lcdui::Graphics};

// class net.wie.CletWrapperCard
#[java_class(name = "net/wie/CletWrapperCard", extends = "org/kwis/msp/lcdui/Card", public)]
pub struct CletWrapperCard;

#[java_methods]
impl CletWrapperCard {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _context: &mut Arc<dyn CletContext>, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("net.wie.CletWrapperCard::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lcdui/Card", "<init>", "()V", ()).await?;

        Ok(())
    }

    #[method(protected)]
    async fn paint(
        jvm: &Jvm,
        context: &mut Arc<dyn CletContext>,
        this: ClassInstanceRef<Self>,
        _graphics: ClassInstanceRef<Graphics>,
    ) -> JvmResult<()> {
        tracing::debug!("net.wie.CletWrapperCard::paint({this:?})");

        context.paint(jvm).await
    }

    #[method(protected)]
    async fn key_notify(jvm: &Jvm, context: &mut Arc<dyn CletContext>, this: ClassInstanceRef<Self>, r#type: i32, key: i32) -> JvmResult<bool> {
        tracing::debug!("net.wie.CletWrapperCard::keyNotify({this:?}, {type}, {key})");

        context.key_notify(jvm, r#type, key).await?;

        Ok(true)
    }

    #[method(public)]
    async fn notify_event(
        jvm: &Jvm,
        context: &mut Arc<dyn CletContext>,
        this: ClassInstanceRef<Self>,
        r#type: i32,
        param1: i32,
        param2: i32,
    ) -> JvmResult<()> {
        tracing::debug!("net.wie.CletWrapperCard::notifyEvent({this:?}, {type}, {param1}, {param2})");

        context.notify_event(jvm, r#type, param1, param2).await
    }
}
