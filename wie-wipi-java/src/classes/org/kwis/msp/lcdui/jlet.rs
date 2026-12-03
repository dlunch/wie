use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::midlet::MIDlet;

use crate::classes::{
    net::wie::WIPIMIDlet,
    org::kwis::msp::lcdui::{Display, EventQueue},
};

// class org.kwis.msp.lcdui.Jlet
#[java_class(name = "org/kwis/msp/lcdui/Jlet", public, abstract)]
pub struct Jlet {
    #[field(private)]
    wipiMidlet: ClassInstanceRef<WIPIMIDlet>,
    #[field(private)]
    dis: ClassInstanceRef<Display>,
    #[field(private)]
    eq: ClassInstanceRef<EventQueue>,
    #[field(private, static)]
    currentJlet: ClassInstanceRef<Self>,
}

#[java_methods]
impl Jlet {
    #[method(constructor, protected)]
    async fn init(jvm: &Jvm, _context: &mut WieJvmContext, mut this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Jlet::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;

        let midlet: ClassInstanceRef<MIDlet> = jvm
            .get_static_field("javax/microedition/midlet/MIDlet", "currentMIDlet", "Ljavax/microedition/midlet/MIDlet;")
            .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lcdui/Jlet", "wipiMidlet", "Lnet/wie/WIPIMIDlet;", midlet.clone())
            .await?;
        let _: () = jvm
            .invoke_virtual(
                &midlet,
                "net/wie/WIPIMIDlet",
                "setCurrentJlet",
                "(Lorg/kwis/msp/lcdui/Jlet;)V",
                (this.clone(),),
            )
            .await?;

        let display = jvm
            .new_class(
                "org/kwis/msp/lcdui/Display",
                "(Lorg/kwis/msp/lcdui/Jlet;Lorg/kwis/msp/lcdui/DisplayProxy;)V",
                (this.clone(), None),
            )
            .await?;

        jvm.put_field(&mut this, "org/kwis/msp/lcdui/Jlet", "dis", "Lorg/kwis/msp/lcdui/Display;", display)
            .await?;

        let event_queue = jvm
            .new_class("org/kwis/msp/lcdui/EventQueue", "(Lorg/kwis/msp/lcdui/Jlet;)V", (this.clone(),))
            .await?;

        jvm.put_field(&mut this, "org/kwis/msp/lcdui/Jlet", "eq", "Lorg/kwis/msp/lcdui/EventQueue;", event_queue)
            .await?;

        jvm.put_static_field("org/kwis/msp/lcdui/Jlet", "currentJlet", "Lorg/kwis/msp/lcdui/Jlet;", this.clone())
            .await?;

        Ok(())
    }

    #[method(public, static)]
    async fn get_active_jlet(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<Jlet>> {
        tracing::debug!("org.kwis.msp.lcdui.Jlet::getActiveJlet()");

        let jlet = jvm
            .get_static_field("org/kwis/msp/lcdui/Jlet", "currentJlet", "Lorg/kwis/msp/lcdui/Jlet;")
            .await?;

        Ok(jlet)
    }

    #[method(public, static)]
    async fn get_current_jlet(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<Jlet>> {
        tracing::debug!("org.kwis.msp.lcdui.Jlet::getCurrentJlet()");
        jvm.get_static_field("org/kwis/msp/lcdui/Jlet", "currentJlet", "Lorg/kwis/msp/lcdui/Jlet;")
            .await
    }

    #[method(public, final)]
    async fn get_event_queue(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<EventQueue>> {
        tracing::debug!("org.kwis.msp.lcdui.Jlet::getEventQueue({this:?})");

        let eq = jvm
            .get_field(&this, "org/kwis/msp/lcdui/Jlet", "eq", "Lorg/kwis/msp/lcdui/EventQueue;")
            .await?;

        Ok(eq)
    }

    #[method(public, final)]
    async fn get_app_property(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        key: ClassInstanceRef<String>,
    ) -> JvmResult<ClassInstanceRef<String>> {
        tracing::debug!("org.kwis.msp.lcdui.Jlet::getAppProperty({this:?}, {key:?})");

        let midlet: ClassInstanceRef<WIPIMIDlet> = jvm
            .get_field(&this, "org/kwis/msp/lcdui/Jlet", "wipiMidlet", "Lnet/wie/WIPIMIDlet;")
            .await?;
        let value = jvm
            .invoke_virtual(
                &midlet,
                "net/wie/WIPIMIDlet",
                "getAppProperty",
                "(Ljava/lang/String;)Ljava/lang/String;",
                (key,),
            )
            .await?;

        Ok(value)
    }

    #[method(public, final)]
    async fn notify_destroyed(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Jlet::notifyDestroyed({this:?})");

        let midlet: ClassInstanceRef<WIPIMIDlet> = jvm
            .get_field(&this, "org/kwis/msp/lcdui/Jlet", "wipiMidlet", "Lnet/wie/WIPIMIDlet;")
            .await?;
        // WIPI runs the Jlet's destroyApp before the MIDlet notification ends the application.
        Self::destroy(jvm, midlet.clone(), this, false).await?;

        jvm.invoke_virtual(&midlet, "net/wie/WIPIMIDlet", "notifyDestroyed", "()V", ()).await
    }

    pub async fn destroy(jvm: &Jvm, mut midlet: ClassInstanceRef<WIPIMIDlet>, jlet: ClassInstanceRef<Self>, unconditional: bool) -> JvmResult<()> {
        if jvm.get_field::<bool>(&midlet, "net/wie/WIPIMIDlet", "destroyed", "Z").await? {
            return Ok(());
        }
        // WIPI enters Destroyed before calling the app, which may notify again during cleanup.
        jvm.put_field(&mut midlet, "net/wie/WIPIMIDlet", "destroyed", "Z", true).await?;
        jvm.invoke_virtual(&jlet, "org/kwis/msp/lcdui/Jlet", "destroyApp", "(Z)V", (unconditional,))
            .await
    }

    pub async fn midlet(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<MIDlet>> {
        jvm.get_field(this, "org/kwis/msp/lcdui/Jlet", "wipiMidlet", "Lnet/wie/WIPIMIDlet;").await
    }

    pub async fn display(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Display>> {
        jvm.get_field(this, "org/kwis/msp/lcdui/Jlet", "dis", "Lorg/kwis/msp/lcdui/Display;")
            .await
    }

    #[method(protected)]
    async fn start_app(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, args: ClassInstanceRef<Array<String>>) -> JvmResult<()>;

    #[method(protected)]
    async fn pause_app(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Jlet::pauseApp({this:?})");

        Ok(())
    }

    #[method(protected)]
    async fn resume_app(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Jlet::resumeApp({this:?})");

        Ok(())
    }

    #[method(protected)]
    async fn destroy_app(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, unconditional: bool) -> JvmResult<()>;
}

#[cfg(test)]
mod test {
    use alloc::{boxed::Box, sync::Arc};
    use core::sync::atomic::{AtomicU32, Ordering};

    use jvm::{ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
    use jvm_class_proto::{java_class, java_methods};

    use test_utils::{TestPlatform, TestPlatformEvent, run_jvm_test_with_system};
    use wie_jvm_support::WieJvmContext;
    use wie_midp::classes::javax::microedition::midlet::MIDlet;
    use wie_util::Result;

    use crate::get_protos;

    use super::Jlet;

    #[java_class(name = "test/NotifyingJlet", extends = "org/kwis/msp/lcdui/Jlet", public)]
    struct NotifyingJlet {
        #[field(static)]
        calls: i32,
    }

    #[java_methods]
    impl NotifyingJlet {
        #[method(protected)]
        async fn destroy_app(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Jlet>, _unconditional: bool) -> JvmResult<()> {
            let calls: i32 = jvm.get_static_field("test/NotifyingJlet", "calls", "I").await?;
            assert_eq!(calls, 0, "destroyApp re-entered");
            jvm.put_static_field("test/NotifyingJlet", "calls", "I", calls + 1).await?;
            context.system().platform().write_stdout(b"cleanup");

            jvm.invoke_virtual(&this, "org/kwis/msp/lcdui/Jlet", "notifyDestroyed", "()V", ()).await
        }
    }

    #[test]
    fn destroy_app_runs_once_before_notify_destroyed_ends_the_application() -> Result<()> {
        // Counts exits; a cleanup after an exit marks the ordering violation.
        let exits = Arc::new(AtomicU32::new(0));
        let recorded = exits.clone();
        let platform = TestPlatform::with_event_handler(move |event| match event {
            TestPlatformEvent::Stdout(_) => assert_eq!(recorded.load(Ordering::SeqCst), 0, "the application ended before destroyApp"),
            TestPlatformEvent::Exit => {
                recorded.fetch_add(1, Ordering::SeqCst);
            }
        });
        let observed = exits.clone();
        run_jvm_test_with_system(
            Box::new([wie_midp::get_protos().into(), get_protos().into(), Box::new([NotifyingJlet::as_proto()])]),
            Box::new(platform),
            move |jvm, _system| async move {
                for platform_requested in [false, true] {
                    jvm.put_static_field("test/NotifyingJlet", "calls", "I", 0).await?;
                    let wipi_midlet_class = JavaLangString::from_rust_string(&jvm, "net/wie/WIPIMIDlet").await?;
                    let midlet: ClassInstanceRef<MIDlet> = jvm
                        .invoke_static(
                            "net/wie/Launcher",
                            "createMIDlet",
                            "(Ljava/lang/String;)Ljavax/microedition/midlet/MIDlet;",
                            (wipi_midlet_class,),
                        )
                        .await?;
                    let jlet = jvm.instantiate_class("test/NotifyingJlet").await?;
                    let _: () = jvm.invoke_special(&jlet, "org/kwis/msp/lcdui/Jlet", "<init>", "()V", ()).await?;

                    if platform_requested {
                        let _: () = jvm
                            .invoke_virtual(&midlet, "javax/microedition/midlet/MIDlet", "destroyApp", "(Z)V", (true,))
                            .await?;
                    } else {
                        let _: () = jvm.invoke_virtual(&jlet, "org/kwis/msp/lcdui/Jlet", "notifyDestroyed", "()V", ()).await?;
                    }

                    let calls: i32 = jvm.get_static_field("test/NotifyingJlet", "calls", "I").await?;
                    assert_eq!(calls, 1);
                    assert!(observed.swap(0, Ordering::SeqCst) > 0);
                }

                Ok(())
            },
        )
    }
}
