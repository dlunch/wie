use jvm::{ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::{Object, String};

use wie_jvm_support::WieJvmContext;

use crate::classes::{
    com::ktf::kfc::GMenuBar,
    org::kwis::msp::lwc::{Command, TextComponent},
};

// class com.ktf.kfc.GMenubarForm
#[java_class(
    name = "com/ktf/kfc/GMenubarForm",
    extends = "com/ktf/kfc/GFormBase",
    implements("org/kwis/msp/lwc/CommandListener", "com/ktf/kfc/GTextModeListener"),
    public
)]
pub struct GMenubarForm {
    #[field]
    IME_Btn_Pos: i32,
    #[field(public)]
    m_menubar: ClassInstanceRef<GMenuBar>,
}

#[java_methods]
impl GMenubarForm {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMenubarForm::<init>({this:?})");
        jvm.invoke_special(&this, "com/ktf/kfc/GMenubarForm", "<init>", "(Ljava/lang/String;)V", (None,))
            .await
    }

    #[method(constructor, public)]
    async fn init_with_title(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, title: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMenubarForm::<init>({this:?}, {title:?})");
        let _: () = jvm
            .invoke_special(&this, "com/ktf/kfc/GFormBase", "<init>", "(Ljava/lang/String;)V", (title,))
            .await?;
        jvm.put_field(&mut this, "com/ktf/kfc/GMenubarForm", "IME_Btn_Pos", "I", -1).await?;
        jvm.invoke_virtual(&this, "com/ktf/kfc/GMenubarForm", "initializeUI", "()V", ()).await
    }

    #[method(protected, name = "initializeUI")]
    async fn initialize_ui(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMenubarForm::initializeUI({this:?})");
        let bar: ClassInstanceRef<GMenuBar> = jvm
            .invoke_virtual(&this, "com/ktf/kfc/GMenubarForm", "getBaseGMenuBar", "()Lcom/ktf/kfc/GMenuBar;", ())
            .await?;
        jvm.invoke_virtual(&this, "com/ktf/kfc/GMenubarForm", "setMenuBar", "(Lcom/ktf/kfc/GMenuBar;)V", (bar,))
            .await
    }

    #[method(protected, name = "getBaseGMenuBar")]
    async fn get_base_g_menu_bar(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<GMenuBar>> {
        tracing::debug!("com.ktf.kfc.GMenubarForm::getBaseGMenuBar({this:?})");
        Ok(jvm.new_class("com/ktf/kfc/GMenuBar", "()V", ()).await?.into())
    }

    #[method(public, name = "getGMenuBar")]
    async fn get_g_menu_bar(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<GMenuBar>> {
        tracing::debug!("com.ktf.kfc.GMenubarForm::getGMenuBar({this:?})");
        jvm.get_field(&this, "com/ktf/kfc/GMenubarForm", "m_menubar", "Lcom/ktf/kfc/GMenuBar;")
            .await
    }

    #[method(public)]
    async fn set_menu_bar(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, bar: ClassInstanceRef<GMenuBar>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMenubarForm::setMenuBar({this:?}, {bar:?})");
        jvm.invoke_virtual(
            &this,
            "com/ktf/kfc/GMenubarForm",
            "setMenuBar",
            "(Lcom/ktf/kfc/GMenuBar;Z)V",
            (bar, false),
        )
        .await
    }

    #[method(public, name = "setMenuBar")]
    async fn set_menu_bar_with_grab(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        bar: ClassInstanceRef<GMenuBar>,
        grab: bool,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMenubarForm::setMenuBar({this:?}, {bar:?}, {grab})");
        let _: () = jvm
            .invoke_virtual(
                &this,
                "org/kwis/msp/lwc/ShellComponent",
                "setCommand",
                "(Lorg/kwis/msp/lwc/Component;Z)V",
                (bar.clone(), grab),
            )
            .await?;
        if !bar.is_null() {
            let _: () = jvm
                .invoke_virtual(
                    &bar,
                    "com/ktf/kfc/GMenuBar",
                    "setCommandListener",
                    "(Lorg/kwis/msp/lwc/CommandListener;Ljava/lang/Object;)V",
                    (this.clone(), None),
                )
                .await?;
        }
        jvm.put_field(&mut this, "com/ktf/kfc/GMenubarForm", "m_menubar", "Lcom/ktf/kfc/GMenuBar;", bar)
            .await
    }

    #[method(public, name = "setIMEButtonPos")]
    async fn set_ime_button_pos(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, pos: i32) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMenubarForm::setIMEButtonPos({this:?}, {pos})");
        jvm.put_field(&mut this, "com/ktf/kfc/GMenubarForm", "IME_Btn_Pos", "I", pos).await
    }

    #[method(public, name = "getIMEButtonPos")]
    async fn get_ime_button_pos(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.ktf.kfc.GMenubarForm::getIMEButtonPos({this:?})");
        jvm.get_field(&this, "com/ktf/kfc/GMenubarForm", "IME_Btn_Pos", "I").await
    }

    #[method(public)]
    async fn input_mode_changed(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        mode: ClassInstanceRef<String>,
        text: ClassInstanceRef<TextComponent>,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMenubarForm::inputModeChanged({this:?}, {mode:?}, {text:?})");
        let pos: i32 = jvm.get_field(&this, "com/ktf/kfc/GMenubarForm", "IME_Btn_Pos", "I").await?;
        if !(0..3).contains(&pos) || mode.is_null() {
            return Ok(());
        }
        let bar: ClassInstanceRef<GMenuBar> = jvm
            .invoke_virtual(&this, "com/ktf/kfc/GMenubarForm", "getGMenuBar", "()Lcom/ktf/kfc/GMenuBar;", ())
            .await?;
        if bar.is_null() {
            return Ok(());
        }
        let mode_code = JavaLangString::to_rust_string(jvm, &mode).await?;
        let label = match mode_code.trim() {
            "EN/S" => JavaLangString::from_rust_string(jvm, "영소").await?.into(),
            "EN/L" => JavaLangString::from_rust_string(jvm, "영대").await?.into(),
            "N123" => JavaLangString::from_rust_string(jvm, "숫자").await?.into(),
            "KO" => JavaLangString::from_rust_string(jvm, "한글").await?.into(),
            _ => mode,
        };
        jvm.invoke_virtual(&bar, "com/ktf/kfc/GMenuBar", "setItem", "(ILjava/lang/String;)V", (pos, label))
            .await
    }

    #[method(public)]
    async fn command_action(
        _: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        command: ClassInstanceRef<Command>,
        kind: i32,
        object: ClassInstanceRef<Object>,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMenubarForm::commandAction({this:?}, {command:?}, {kind}, {object:?})");
        Ok(())
    }
}

#[cfg(test)]
mod test {
    use alloc::boxed::Box;

    use jvm::{ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
    use jvm_class_proto::{java_class, java_methods};
    use rustjava_runtime::classes::java::lang::{Object, String};
    use test_utils::run_jvm_test;

    use wie_jvm_support::WieJvmContext;
    use wie_midp::classes::{javax::microedition::lcdui::Image, net::wie::MIDPKeyCode};
    use wie_util::Result;

    use crate::{
        classes::{
            com::ktf::kfc::GMenuBar,
            net::wie::CardCanvas,
            org::kwis::msp::{
                lcdui::{Display, Image as WipiImage},
                lwc::{Command, LabelComponent},
            },
        },
        get_protos,
    };

    #[java_class(name = "test/MenuJlet", extends = "org/kwis/msp/lcdui/Jlet", public)]
    struct MenuJlet;

    #[java_methods]
    impl MenuJlet {}

    #[java_class(name = "test/MenuForm", extends = "com/ktf/kfc/GMenubarForm", public)]
    struct MenuForm {
        #[field(private)]
        chosen: ClassInstanceRef<String>,
        #[field(private)]
        event: i32,
    }

    #[java_methods]
    impl MenuForm {
        #[method(public)]
        async fn command_action(
            jvm: &Jvm,
            _: &mut WieJvmContext,
            mut this: ClassInstanceRef<Self>,
            command: ClassInstanceRef<Command>,
            event: i32,
            _: ClassInstanceRef<Object>,
        ) -> JvmResult<()> {
            let label: ClassInstanceRef<String> = jvm
                .invoke_virtual(&command, "org/kwis/msp/lwc/Command", "getString", "()Ljava/lang/String;", ())
                .await?;
            jvm.put_field(&mut this, "test/MenuForm", "chosen", "Ljava/lang/String;", label).await?;
            jvm.put_field(&mut this, "test/MenuForm", "event", "I", event).await
        }
    }

    #[test]
    fn menubar_form_paints_its_command_and_dispatches_the_soft_key() -> Result<()> {
        run_jvm_test(
            Box::new([
                wie_midp::get_protos().into(),
                get_protos().into(),
                Box::new([MenuForm::as_proto(), MenuJlet::as_proto()]),
            ]),
            |jvm| async move {
                let _midlet = jvm.new_class("net/wie/WIPIMIDlet", "()V", ()).await?;
                let jlet = jvm.instantiate_class("test/MenuJlet").await?;
                let _: () = jvm.invoke_special(&jlet, "org/kwis/msp/lcdui/Jlet", "<init>", "()V", ()).await?;
                let display: ClassInstanceRef<Display> = jvm
                    .invoke_static("org/kwis/msp/lcdui/Display", "getDefaultDisplay", "()Lorg/kwis/msp/lcdui/Display;", ())
                    .await?;
                let canvas: ClassInstanceRef<CardCanvas> = jvm
                    .get_field(&display, "org/kwis/msp/lcdui/Display", "cardCanvas", "Lnet/wie/CardCanvas;")
                    .await?;

                let form = jvm.instantiate_class("test/MenuForm").await?;
                let form_class = "com/ktf/kfc/GMenubarForm";
                let bar_class = "com/ktf/kfc/GMenuBar";
                let _: () = jvm.invoke_special(&form, form_class, "<init>", "()V", ()).await?;
                let caption = JavaLangString::from_rust_string(&jvm, "Name").await?;
                let _: () = jvm
                    .invoke_virtual(
                        &form,
                        form_class,
                        "setTitleData",
                        "(Ljava/lang/String;Lorg/kwis/msp/lcdui/Image;)V",
                        (caption.clone(), None),
                    )
                    .await?;
                let title: ClassInstanceRef<LabelComponent> = jvm
                    .invoke_virtual(&form, form_class, "getTitle", "()Lorg/kwis/msp/lwc/Component;", ())
                    .await?;
                let icon: ClassInstanceRef<WipiImage> = jvm
                    .invoke_static("org/kwis/msp/lcdui/Image", "createImage", "(II)Lorg/kwis/msp/lcdui/Image;", (4, 35))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        &form,
                        form_class,
                        "setTitleData",
                        "(Ljava/lang/String;Lorg/kwis/msp/lcdui/Image;)V",
                        (caption, icon),
                    )
                    .await?;
                let updated: ClassInstanceRef<LabelComponent> = jvm
                    .invoke_virtual(&form, form_class, "getTitle", "()Lorg/kwis/msp/lwc/Component;", ())
                    .await?;
                assert!(title.equals(&**updated)?);
                let bar: ClassInstanceRef<GMenuBar> = jvm
                    .invoke_virtual(&form, form_class, "getGMenuBar", "()Lcom/ktf/kfc/GMenuBar;", ())
                    .await?;
                let label = JavaLangString::from_rust_string(&jvm, "Menu").await?;
                let left: i32 = jvm.get_static_field(bar_class, "LEFT", "I").await?;
                let _: () = jvm
                    .invoke_virtual(&bar, bar_class, "setItem", "(ILjava/lang/String;)V", (left, label))
                    .await?;
                let _: () = jvm.invoke_virtual(&form, form_class, "show", "()V", ()).await?;
                let _: () = jvm.invoke_virtual(&form, form_class, "serviceRepaints", "()V", ()).await?;
                let height: i32 = jvm.invoke_virtual(&display, "org/kwis/msp/lcdui/Display", "getHeight", "()I", ()).await?;
                assert!(
                    jvm.invoke_virtual::<_, i32>(&title, "org/kwis/msp/lwc/Component", "getHeight", "()I", ())
                        .await?
                        >= 35
                );
                let row_height: i32 = jvm.invoke_virtual(&bar, bar_class, "getHeight", "()I", ()).await?;
                assert!(row_height > 0);
                let screen: ClassInstanceRef<Image> = jvm
                    .get_static_field("javax/microedition/lcdui/Display", "screenImage", "Ljavax/microedition/lcdui/Image;")
                    .await?;
                let len = 32 * row_height as usize;
                let pixels = jvm.instantiate_array("I", len).await?;
                let _: () = jvm
                    .invoke_virtual(
                        &screen,
                        "javax/microedition/lcdui/Image",
                        "getRGB",
                        "([IIIIIII)V",
                        (pixels.clone(), 0, 32, 0, height - row_height, 32, row_height),
                    )
                    .await?;
                let colors = jvm.load_array::<i32>(&pixels, 0, len).await?;
                assert!(
                    colors.iter().any(|color| *color != colors[0]),
                    "the bottom-left slot should show its command text"
                );

                for method in ["keyPressed", "keyReleased"] {
                    let _: () = jvm
                        .invoke_virtual(&canvas, "net/wie/CardCanvas", method, "(I)V", (MIDPKeyCode::LEFT_SOFT_KEY as i32,))
                        .await?;
                }
                let chosen: ClassInstanceRef<String> = jvm.get_field(&form, "test/MenuForm", "chosen", "Ljava/lang/String;").await?;
                assert_eq!(JavaLangString::to_rust_string(&jvm, &chosen).await?, "Menu");
                assert_eq!(jvm.get_field::<i32>(&form, "test/MenuForm", "event", "I").await?, 2);
                Ok(())
            },
        )
    }
}
