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

        // create main class
        let main_class = JavaLangString::to_rust_string(jvm, &main_class).await?;
        let main_class = jvm.new_class(&main_class, "()V", ()).await?;

        jvm.invoke_static("net/wie/Launcher", "startMIDlet", "(Ljavax/microedition/midlet/MIDlet;)V", (main_class,))
            .await
    }

    #[method(name = "startMIDlet", public, static)]
    async fn start_midlet(jvm: &Jvm, context: &mut WieJvmContext, midlet: ClassInstanceRef<MIDlet>) -> JvmResult<()> {
        tracing::debug!("net.wie.Launcher::startMIDlet({midlet:?})");

        // Lifecycle methods are not UI callbacks: a startApp that keeps running still receives serialized paints and keys.
        context.spawn(jvm, Box::new(EventLoopRunner))?;

        jvm.invoke_virtual(&midlet, "javax/microedition/midlet/MIDlet", "startApp", "()V", ())
            .await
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
    use alloc::boxed::Box;

    use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
    use jvm_class_proto::{java_class, java_methods};

    use test_utils::{TestPlatform, run_jvm_test_with_system};
    use wie_backend::{Event, KeyCode};
    use wie_jvm_support::WieJvmContext;
    use wie_util::Result;

    use crate::{
        classes::javax::microedition::lcdui::{Canvas, Display, Graphics},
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
    struct StartWaitMidlet;

    #[java_methods]
    impl StartWaitMidlet {
        #[method(protected)]
        async fn start_app(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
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

            // Each sleep lets other tasks run once; the event loop needs one turn to deliver the key and the paint.
            for _ in 0..10 {
                let painted: bool = jvm.get_field(&canvas, "test/StartWaitCanvas", "painted", "Z").await?;
                let pressed: bool = jvm.get_field(&canvas, "test/StartWaitCanvas", "pressed", "Z").await?;
                if painted && pressed {
                    return Ok(());
                }
                let _: () = jvm.invoke_static("java/lang/Thread", "sleep", "(J)V", (10i64,)).await?;
            }
            panic!("startApp received no paint or key while it was running")
        }
    }

    #[test]
    fn running_start_app_receives_paint_and_key_events() -> Result<()> {
        run_jvm_test_with_system(
            Box::new([get_protos().into(), Box::new([StartWaitCanvas::as_proto(), StartWaitMidlet::as_proto()])]),
            Box::new(TestPlatform::new()),
            |jvm, _system| async move {
                let midlet = jvm.instantiate_class("test/StartWaitMidlet").await?;
                let _: () = jvm
                    .invoke_special(&midlet, "javax/microedition/midlet/MIDlet", "<init>", "()V", ())
                    .await?;

                jvm.invoke_static("net/wie/Launcher", "startMIDlet", "(Ljavax/microedition/midlet/MIDlet;)V", (midlet,))
                    .await
            },
        )
    }
}
