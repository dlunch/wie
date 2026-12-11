use alloc::sync::Arc;

use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use crate::{CletContext, classes::org::kwis::msp::lcdui::Display};

// class net.wie.CletWrapper
#[java_class(name = "net/wie/CletWrapper", extends = "org/kwis/msp/lcdui/Jlet", public)]
pub struct CletWrapper;

#[java_methods]
impl CletWrapper {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _context: &mut Arc<dyn CletContext>, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("net.wie.CletWrapper::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lcdui/Jlet", "<init>", "()V", ()).await?;

        Ok(())
    }

    #[method(protected)]
    async fn start_app(
        jvm: &Jvm,
        context: &mut Arc<dyn CletContext>,
        this: ClassInstanceRef<Self>,
        args: ClassInstanceRef<Array<String>>,
    ) -> JvmResult<()> {
        tracing::debug!("net.wie.CletWrapper::startApp({this:?}, {args:?})");

        let display: ClassInstanceRef<Display> = jvm
            .invoke_static("org/kwis/msp/lcdui/Display", "getDefaultDisplay", "()Lorg/kwis/msp/lcdui/Display;", ())
            .await?;
        let clet_wrapper_card = jvm.new_class("net/wie/CletWrapperCard", "()V", ()).await?;
        let _: () = jvm
            .invoke_virtual(
                &display,
                "org/kwis/msp/lcdui/Display",
                "pushCard",
                "(Lorg/kwis/msp/lcdui/Card;)V",
                (clet_wrapper_card,),
            )
            .await?;

        context.start(jvm).await
    }

    #[method(protected)]
    async fn pause_app(jvm: &Jvm, context: &mut Arc<dyn CletContext>, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("net.wie.CletWrapper::pauseApp({this:?})");
        context.pause(jvm).await
    }

    #[method(protected)]
    async fn resume_app(jvm: &Jvm, context: &mut Arc<dyn CletContext>, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("net.wie.CletWrapper::resumeApp({this:?})");
        context.resume(jvm).await
    }

    #[method(protected)]
    async fn destroy_app(jvm: &Jvm, context: &mut Arc<dyn CletContext>, this: ClassInstanceRef<Self>, unconditional: bool) -> JvmResult<()> {
        tracing::debug!("net.wie.CletWrapper::destroyApp({this:?}, {unconditional})");
        context.destroy(jvm).await
    }
}
