use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::{lcdui::Display, midlet::MIDlet};

// class org.kwis.msp.lcdui.Main
#[java_class(name = "org/kwis/msp/lcdui/Main", public)]
pub struct Main;

#[java_methods]
impl Main {
    #[method(public, static)]
    async fn main(jvm: &Jvm, _: &mut WieJvmContext, args: ClassInstanceRef<Array<String>>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Main::main({args:?})");

        Self::launch(jvm, args, false).await
    }

    #[method(public, static)]
    async fn start_clet(jvm: &Jvm, _: &mut WieJvmContext, args: ClassInstanceRef<Array<String>>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Main::startClet({args:?})");

        Self::launch(jvm, args, true).await
    }

    async fn launch(jvm: &Jvm, args: ClassInstanceRef<Array<String>>, clet: bool) -> JvmResult<()> {
        let wipi_midlet_class = JavaLangString::from_rust_string(jvm, "net/wie/WIPIMIDlet").await?;
        // The Jlet constructor finds its WIPIMIDlet as the current MIDlet.
        let wipi_midlet: ClassInstanceRef<MIDlet> = jvm
            .invoke_static(
                "net/wie/Launcher",
                "createMIDlet",
                "(Ljava/lang/String;)Ljavax/microedition/midlet/MIDlet;",
                (wipi_midlet_class,),
            )
            .await?;

        let main_class_name = JavaLangString::to_rust_string(jvm, &jvm.load_array::<ClassInstanceRef<String>>(&args, 0, 1).await?[0]).await?;
        let _main_class = jvm.new_class(&main_class_name, "()V", ()).await?;

        if clet {
            // Clets present their own framebuffer from the paint callback.
            let display: ClassInstanceRef<Display> = jvm
                .invoke_static(
                    "javax/microedition/lcdui/Display",
                    "getDisplay",
                    "(Ljavax/microedition/midlet/MIDlet;)Ljavax/microedition/lcdui/Display;",
                    (wipi_midlet.clone(),),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&display, "javax/microedition/lcdui/Display", "disablePaint", "()V", ())
                .await?;
        }

        // The first Clet event can use state initialized by startClet.
        jvm.invoke_static(
            "net/wie/Launcher",
            "startMIDlet",
            "(Ljavax/microedition/midlet/MIDlet;Z)V",
            (wipi_midlet, !clet),
        )
        .await
    }
}
