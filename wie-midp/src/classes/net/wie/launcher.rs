use alloc::boxed::Box;

use jvm::{ClassInstanceRef, JavaError, JavaValue, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{MethodBody, java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use crate::classes::{javax::microedition::midlet::MIDlet, net::wie::EventQueue};

// class net.wie.Launcher
#[java_class(name = "net/wie/Launcher", public)]
pub struct Launcher;

#[java_methods]
impl Launcher {
    #[method(public, static)]
    async fn start(jvm: &Jvm, _context: &mut WieJvmContext, main_class: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("net.wie.Launcher::start({main_class:?})");

        let midlet: ClassInstanceRef<MIDlet> = jvm
            .invoke_static(
                "net/wie/Launcher",
                "createMIDlet",
                "(Ljava/lang/String;)Ljavax/microedition/midlet/MIDlet;",
                (main_class,),
            )
            .await?;

        jvm.invoke_static(
            "net/wie/Launcher",
            "startMIDlet",
            "(Ljavax/microedition/midlet/MIDlet;Z)V",
            (midlet, true),
        )
        .await
    }

    /// Creates the MIDlet the application manager runs. MIDlets the application constructs itself do not replace it.
    #[method(name = "createMIDlet", public, static)]
    async fn create_midlet(jvm: &Jvm, _context: &mut WieJvmContext, class_name: ClassInstanceRef<String>) -> JvmResult<ClassInstanceRef<MIDlet>> {
        tracing::debug!("net.wie.Launcher::createMIDlet({class_name:?})");

        let class_name = JavaLangString::to_rust_string(jvm, &class_name).await?;
        let midlet: ClassInstanceRef<MIDlet> = jvm.new_class(&class_name, "()V", ()).await?.into();
        jvm.put_static_field(
            "javax/microedition/midlet/MIDlet",
            "currentMIDlet",
            "Ljavax/microedition/midlet/MIDlet;",
            midlet.clone(),
        )
        .await?;

        Ok(midlet)
    }

    #[method(name = "startMIDlet", public, static)]
    async fn start_midlet(jvm: &Jvm, context: &mut WieJvmContext, midlet: ClassInstanceRef<MIDlet>, dispatch_during_start: bool) -> JvmResult<()> {
        tracing::debug!("net.wie.Launcher::startMIDlet({midlet:?}, {dispatch_during_start})");

        // A MIDlet can wait for serialized paints and keys from inside startApp.
        if dispatch_during_start {
            context.spawn(jvm, Box::new(EventLoopRunner))?;
        }

        let _: () = jvm
            .invoke_virtual(&midlet, "javax/microedition/midlet/MIDlet", "startApp", "()V", ())
            .await?;

        if !dispatch_during_start {
            context.spawn(jvm, Box::new(EventLoopRunner))?;
        }
        Ok(())
    }
}

struct EventLoopRunner;

#[async_trait::async_trait]
impl MethodBody<JavaError, WieJvmContext> for EventLoopRunner {
    async fn call(&self, jvm: &Jvm, _context: &mut WieJvmContext, _args: Box<[JavaValue]>) -> Result<JavaValue, JavaError> {
        jvm.attach_thread(None).await?;

        // event loop
        let event_queue: ClassInstanceRef<EventQueue> = jvm
            .invoke_static("net/wie/EventQueue", "getEventQueue", "()Lnet/wie/EventQueue;", ())
            .await?;

        let event = jvm.instantiate_array("I", 4).await?;
        loop {
            let _: () = jvm
                .invoke_virtual(&event_queue, "net/wie/EventQueue", "getNextEvent", "([I)V", (event.clone(),))
                .await?;
            let _: () = jvm
                .invoke_virtual(&event_queue, "net/wie/EventQueue", "dispatchEvent", "([I)V", (event.clone(),))
                .await?;
        }
    }
}

#[cfg(test)]
mod test {
    use alloc::{boxed::Box, vec::Vec};

    use jvm::{ClassInstanceRef, JavaValue, Jvm, Result as JvmResult, runtime::JavaLangString};
    use jvm_class_proto::{java_class, java_methods};

    use test_utils::{TestPlatform, run_jvm_test_with_system};
    use wie_backend::{Event, KeyCode};
    use wie_jvm_support::WieJvmContext;
    use wie_util::Result;

    use crate::{
        classes::javax::microedition::{
            lcdui::{Canvas, Display, Graphics},
            midlet::MIDlet,
        },
        get_protos,
    };

    #[java_class(name = "test/StartWaitCanvas", extends = "javax/microedition/lcdui/Canvas", public)]
    struct StartWaitCanvas {
        #[field(private)]
        painted: bool,
        #[field(private)]
        pressed: bool,
    }

    #[java_methods]
    impl StartWaitCanvas {
        #[method(protected)]
        async fn paint(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, _graphics: ClassInstanceRef<Graphics>) -> JvmResult<()> {
            jvm.put_field(&mut this, "test/StartWaitCanvas", "painted", "Z", true).await
        }

        #[method(protected)]
        async fn key_pressed(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, _key: i32) -> JvmResult<()> {
            jvm.put_field(&mut this, "test/StartWaitCanvas", "pressed", "Z", true).await
        }
    }

    #[java_class(name = "test/StartWaitMidlet", extends = "javax/microedition/midlet/MIDlet", public)]
    struct StartWaitMidlet {
        #[field(private)]
        dispatchAfterStart: bool,
    }

    #[java_methods]
    impl StartWaitMidlet {
        #[method(protected)]
        async fn start_app(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
            let dispatch_after_start: bool = jvm.get_field(&this, "test/StartWaitMidlet", "dispatchAfterStart", "Z").await?;
            let canvas: ClassInstanceRef<Canvas> = jvm.instantiate_class("test/StartWaitCanvas").await?.into();
            let _: () = jvm
                .invoke_special(&canvas, "javax/microedition/lcdui/Canvas", "<init>", "()V", ())
                .await?;
            let display: ClassInstanceRef<Display> = jvm
                .invoke_static(
                    "javax/microedition/lcdui/Display",
                    "getDisplay",
                    "(Ljavax/microedition/midlet/MIDlet;)Ljavax/microedition/lcdui/Display;",
                    (this,),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &display,
                    "javax/microedition/lcdui/Display",
                    "setCurrent",
                    "(Ljavax/microedition/lcdui/Displayable;)V",
                    (canvas.clone(),),
                )
                .await?;
            // The frontend answers the repaint request with a redraw.
            let _: () = jvm
                .invoke_virtual(&canvas, "javax/microedition/lcdui/Canvas", "repaint", "()V", ())
                .await?;
            context.system().event_queue().push(Event::Redraw);
            context.system().event_queue().push(Event::Keydown(KeyCode::NUM1));

            if dispatch_after_start {
                context.system().yield_now().await;
                assert!(!jvm.get_field::<bool>(&canvas, "test/StartWaitCanvas", "painted", "Z").await?);
                assert!(!jvm.get_field::<bool>(&canvas, "test/StartWaitCanvas", "pressed", "Z").await?);
                return Ok(());
            }

            wait_for_events_on_canvas(jvm, &canvas).await
        }
    }

    async fn wait_for_events_on_canvas(jvm: &Jvm, canvas: &ClassInstanceRef<Canvas>) -> JvmResult<()> {
        // The event loop runs on another task and needs a turn to deliver the key and the paint.
        for _ in 0..10 {
            let painted: bool = jvm.get_field(canvas, "test/StartWaitCanvas", "painted", "Z").await?;
            let pressed: bool = jvm.get_field(canvas, "test/StartWaitCanvas", "pressed", "Z").await?;
            if painted && pressed {
                return Ok(());
            }
            let _: () = jvm.invoke_static("java/lang/Thread", "sleep", "(J)V", (10i64,)).await?;
        }
        panic!("Event loop did not deliver both paint and key")
    }

    #[java_class(name = "test/SecondInstanceMidlet", extends = "test/StartWaitMidlet", public)]
    struct SecondInstanceMidlet;

    #[java_methods]
    impl SecondInstanceMidlet {
        #[method(constructor, public)]
        async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
            jvm.invoke_special(&this, "javax/microedition/midlet/MIDlet", "<init>", "()V", ()).await
        }

        #[method(protected)]
        async fn start_app(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
            // Some games construct another instance of their MIDlet class, e.g. as a Runnable or to restart.
            let second: ClassInstanceRef<MIDlet> = jvm.new_class("test/SecondInstanceMidlet", "()V", ()).await?.into();

            let current: ClassInstanceRef<MIDlet> = jvm
                .get_static_field("javax/microedition/midlet/MIDlet", "currentMIDlet", "Ljavax/microedition/midlet/MIDlet;")
                .await?;
            assert_eq!(current.identity(), this.identity());
            let mut displays = Vec::new();
            for midlet in [JavaValue::from(this.clone()).into(), second] {
                let display: ClassInstanceRef<Display> = jvm
                    .invoke_static(
                        "javax/microedition/lcdui/Display",
                        "getDisplay",
                        "(Ljavax/microedition/midlet/MIDlet;)Ljavax/microedition/lcdui/Display;",
                        (midlet,),
                    )
                    .await?;
                displays.push(display.identity());
            }
            assert_eq!(displays[0], displays[1]);

            jvm.invoke_special(&this, "test/StartWaitMidlet", "startApp", "()V", ()).await
        }
    }

    #[test]
    fn a_second_midlet_instance_shares_the_display_the_event_loop_serves() -> Result<()> {
        run_jvm_test_with_system(
            Box::new([
                get_protos().into(),
                Box::new([StartWaitCanvas::as_proto(), StartWaitMidlet::as_proto(), SecondInstanceMidlet::as_proto()]),
            ]),
            Box::new(TestPlatform::new()),
            |jvm, _system| async move {
                let main_class = JavaLangString::from_rust_string(&jvm, "test/SecondInstanceMidlet").await?;

                jvm.invoke_static("net/wie/Launcher", "start", "(Ljava/lang/String;)V", (main_class,))
                    .await
            },
        )
    }

    #[test]
    fn startup_order_controls_paint_and_key_dispatch() -> Result<()> {
        for dispatch_during_start in [true, false] {
            run_jvm_test_with_system(
                Box::new([get_protos().into(), Box::new([StartWaitCanvas::as_proto(), StartWaitMidlet::as_proto()])]),
                Box::new(TestPlatform::new()),
                move |jvm, _system| async move {
                    let mut midlet = jvm.instantiate_class("test/StartWaitMidlet").await?;
                    let _: () = jvm
                        .invoke_special(&midlet, "javax/microedition/midlet/MIDlet", "<init>", "()V", ())
                        .await?;
                    jvm.put_field(&mut midlet, "test/StartWaitMidlet", "dispatchAfterStart", "Z", !dispatch_during_start)
                        .await?;

                    let _: () = jvm
                        .invoke_static(
                            "net/wie/Launcher",
                            "startMIDlet",
                            "(Ljavax/microedition/midlet/MIDlet;Z)V",
                            (midlet.clone(), dispatch_during_start),
                        )
                        .await?;
                    if !dispatch_during_start {
                        let display: ClassInstanceRef<Display> = jvm
                            .invoke_static(
                                "javax/microedition/lcdui/Display",
                                "getDisplay",
                                "(Ljavax/microedition/midlet/MIDlet;)Ljavax/microedition/lcdui/Display;",
                                (midlet,),
                            )
                            .await?;
                        let canvas = jvm
                            .invoke_virtual(
                                &display,
                                "javax/microedition/lcdui/Display",
                                "getCurrent",
                                "()Ljavax/microedition/lcdui/Displayable;",
                                (),
                            )
                            .await?;
                        wait_for_events_on_canvas(&jvm, &canvas).await?;
                    }
                    Ok(())
                },
            )?;
        }
        Ok(())
    }
}
