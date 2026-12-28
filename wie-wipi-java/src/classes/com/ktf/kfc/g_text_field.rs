use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::net::wie::KeyboardEventType;

use crate::classes::{
    com::ktf::kfc::{GMenuBar, GMenubarForm, GTextListener},
    net::wie::WIPIKeyCode,
    org::kwis::msp::lcdui::InputMethodHandler,
};

// class com.ktf.kfc.GTextField
#[java_class(name = "com/ktf/kfc/GTextField", extends = "org/kwis/msp/lwc/TextFieldComponent", public)]
pub struct GTextField {
    m_gmbf: ClassInstanceRef<GMenubarForm>,
    gtxtListener: ClassInstanceRef<GTextListener>,
}

#[java_methods]
impl GTextField {
    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        form: ClassInstanceRef<GMenubarForm>,
        text: ClassInstanceRef<String>,
        constraint: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GTextField::<init>({this:?}, {form:?}, {text:?}, {constraint})");
        let _: () = jvm
            .invoke_special(
                &this,
                "org/kwis/msp/lwc/TextFieldComponent",
                "<init>",
                "(Ljava/lang/String;I)V",
                (text, constraint),
            )
            .await?;
        let handler: ClassInstanceRef<InputMethodHandler> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lwc/TextComponent",
                "imHandler",
                "Lorg/kwis/msp/lcdui/InputMethodHandler;",
            )
            .await?;
        let listener = jvm
            .new_class(
                "com/ktf/kfc/GTextListener",
                "(Lorg/kwis/msp/lwc/TextComponent;Lorg/kwis/msp/lcdui/InputMethodHandler;I)V",
                (this.clone(), handler, constraint),
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(
                &listener,
                "com/ktf/kfc/GTextListener",
                "setGTextModeListener",
                "(Lcom/ktf/kfc/GTextModeListener;)V",
                (form.clone(),),
            )
            .await?;
        jvm.put_field(&this, "com/ktf/kfc/GTextField", "m_gmbf", "Lcom/ktf/kfc/GMenubarForm;", form)
            .await?;
        jvm.put_field(&this, "com/ktf/kfc/GTextField", "gtxtListener", "Lcom/ktf/kfc/GTextListener;", listener)
            .await
    }

    #[method(public, name = "getGTextListener")]
    async fn get_g_text_listener(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<GTextListener>> {
        tracing::debug!("com.ktf.kfc.GTextField::getGTextListener({this:?})");
        jvm.get_field(&this, "com/ktf/kfc/GTextField", "gtxtListener", "Lcom/ktf/kfc/GTextListener;")
            .await
    }

    #[method(public)]
    async fn set_caret_position(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, pos: i32) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GTextField::setCaretPosition({this:?}, {pos})");
        let length: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/TextComponent", "charCount", "I").await?;
        jvm.put_field(&this, "org/kwis/msp/lwc/TextComponent", "m_cPos", "I", pos.clamp(0, length))
            .await
    }

    #[method(public)]
    async fn focus_notify(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, focused: bool) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GTextField::focusNotify({this:?}, {focused})");
        let _: () = jvm
            .invoke_special(&this, "org/kwis/msp/lwc/TextFieldComponent", "focusNotify", "(Z)V", (focused,))
            .await?;
        if focused {
            let listener: ClassInstanceRef<GTextListener> = jvm
                .invoke_virtual(&this, "com/ktf/kfc/GTextField", "getGTextListener", "()Lcom/ktf/kfc/GTextListener;", ())
                .await?;
            GTextListener::select_mode(jvm, &listener, false).await?;
        }
        Ok(())
    }

    #[method(public)]
    async fn key_notify(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, kind: i32, key: i32) -> JvmResult<bool> {
        tracing::debug!("com.ktf.kfc.GTextField::keyNotify({this:?}, {kind}, {key})");
        let slot = match WIPIKeyCode::from_raw(key) {
            Some(WIPIKeyCode::LEFT_SOFT_KEY) => Some(0),
            Some(WIPIKeyCode::FIRE) => Some(1),
            Some(WIPIKeyCode::RIGHT_SOFT_KEY) => Some(2),
            _ => None,
        };
        if let Some(slot) = slot {
            let form: ClassInstanceRef<GMenubarForm> = jvm
                .get_field(&this, "com/ktf/kfc/GTextField", "m_gmbf", "Lcom/ktf/kfc/GMenubarForm;")
                .await?;
            if !form.is_null()
                && jvm
                    .invoke_virtual::<_, i32>(&form, "com/ktf/kfc/GMenubarForm", "getIMEButtonPos", "()I", ())
                    .await?
                    == slot
            {
                if kind == KeyboardEventType::KeyPressed as i32 {
                    let listener: ClassInstanceRef<GTextListener> = jvm
                        .invoke_virtual(&this, "com/ktf/kfc/GTextField", "getGTextListener", "()Lcom/ktf/kfc/GTextListener;", ())
                        .await?;
                    let _: () = jvm
                        .invoke_virtual(&listener, "com/ktf/kfc/GTextListener", "changeIMEMode", "()V", ())
                        .await?;
                }
                return Ok(true);
            }
            if !form.is_null() {
                let bar: ClassInstanceRef<GMenuBar> = jvm
                    .invoke_virtual(&form, "com/ktf/kfc/GMenubarForm", "getGMenuBar", "()Lcom/ktf/kfc/GMenuBar;", ())
                    .await?;
                // The field can be placed in a shell other than its form, where only the field passes keys to the form's menu bar.
                if !bar.is_null() {
                    return jvm.invoke_virtual(&bar, "com/ktf/kfc/GMenuBar", "keyNotify", "(II)Z", (kind, key)).await;
                }
            }
        }
        jvm.invoke_special(&this, "org/kwis/msp/lwc/TextFieldComponent", "keyNotify", "(II)Z", (kind, key))
            .await
    }
}

#[cfg(test)]
mod test {
    use alloc::boxed::Box;

    use jvm::{ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
    use jvm_class_proto::{java_class, java_methods};
    use rustjava_runtime::classes::java::lang::{Object, String};
    use test_utils::{TestPlatform, run_jvm_test, run_jvm_test_with_system};
    use wie_jvm_support::WieJvmContext;
    use wie_midp::classes::{javax::microedition::midlet::MIDlet, net::wie::MIDPKeyCode};
    use wie_util::Result;

    use crate::classes::{
        com::ktf::kfc::{GMenuBar, GTextListener},
        net::wie::CardCanvas,
        org::kwis::msp::{lcdui::Display, lwc::Command},
    };
    use crate::get_protos;

    #[java_class(name = "test/TextFieldJlet", extends = "org/kwis/msp/lcdui/Jlet", public)]
    struct TextFieldJlet;

    #[java_methods]
    impl TextFieldJlet {}

    #[java_class(name = "test/SearchForm", extends = "com/ktf/kfc/GMenubarForm", public)]
    struct SearchForm {
        #[field(private)]
        chosen: ClassInstanceRef<Command>,
    }

    #[java_methods]
    impl SearchForm {
        #[method(public)]
        async fn command_action(
            jvm: &Jvm,
            _: &mut WieJvmContext,
            this: ClassInstanceRef<Self>,
            command: ClassInstanceRef<Command>,
            _: i32,
            _: ClassInstanceRef<Object>,
        ) -> JvmResult<()> {
            jvm.put_field(&this, "test/SearchForm", "chosen", "Lorg/kwis/msp/lwc/Command;", command)
                .await
        }
    }

    #[test]
    fn text_field_shows_its_input_mode_and_accepts_host_text() -> Result<()> {
        run_jvm_test_with_system(
            Box::new([wie_midp::get_protos().into(), get_protos().into(), Box::new([TextFieldJlet::as_proto()])]),
            Box::new(TestPlatform::new().with_text_input("가나다")),
            |jvm, _| async move {
                let wipi_midlet_class = JavaLangString::from_rust_string(&jvm, "net/wie/WIPIMIDlet").await?;
                let _midlet: ClassInstanceRef<MIDlet> = jvm
                    .invoke_static(
                        "net/wie/Launcher",
                        "createMIDlet",
                        "(Ljava/lang/String;)Ljavax/microedition/midlet/MIDlet;",
                        (wipi_midlet_class,),
                    )
                    .await?;
                let jlet = jvm.instantiate_class("test/TextFieldJlet").await?;
                let _: () = jvm.invoke_special(&jlet, "org/kwis/msp/lcdui/Jlet", "<init>", "()V", ()).await?;
                let display: ClassInstanceRef<Display> = jvm
                    .invoke_static("org/kwis/msp/lcdui/Display", "getDefaultDisplay", "()Lorg/kwis/msp/lcdui/Display;", ())
                    .await?;
                let canvas: ClassInstanceRef<CardCanvas> = jvm
                    .get_field(&display, "org/kwis/msp/lcdui/Display", "cardCanvas", "Lnet/wie/CardCanvas;")
                    .await?;

                let menu_class = "com/ktf/kfc/GMenubarForm";
                let menu = jvm.new_class(menu_class, "()V", ()).await?;
                let _: () = jvm.invoke_virtual(&menu, menu_class, "setIMEButtonPos", "(I)V", (0,)).await?;
                let field_class = "com/ktf/kfc/GTextField";
                let field = jvm
                    .new_class(field_class, "(Lcom/ktf/kfc/GMenubarForm;Ljava/lang/String;I)V", (menu.clone(), None, 0))
                    .await?;
                let listener: ClassInstanceRef<GTextListener> = jvm
                    .invoke_virtual(&field, field_class, "getGTextListener", "()Lcom/ktf/kfc/GTextListener;", ())
                    .await?;
                let order = jvm.instantiate_array("I", 2).await?;
                jvm.store_array(&order, 0, [3, 0]).await?;
                let _: () = jvm
                    .invoke_virtual(&listener, "com/ktf/kfc/GTextListener", "setIMEModes", "([I)V", (order,))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(&menu, menu_class, "setWorkComponent", "(Lorg/kwis/msp/lwc/Component;)V", (field.clone(),))
                    .await?;
                let _: () = jvm.invoke_virtual(&menu, menu_class, "show", "()V", ()).await?;
                let bar: ClassInstanceRef<GMenuBar> = jvm
                    .invoke_virtual(&menu, menu_class, "getGMenuBar", "()Lcom/ktf/kfc/GMenuBar;", ())
                    .await?;
                for (key, label) in [(MIDPKeyCode::KEY_NUM1, "한글"), (MIDPKeyCode::LEFT_SOFT_KEY, "영소")] {
                    let key = key as i32;
                    for method in ["keyPressed", "keyReleased"] {
                        let _: () = jvm.invoke_virtual(&canvas, "net/wie/CardCanvas", method, "(I)V", (key,)).await?;
                    }
                    let command: ClassInstanceRef<Command> = jvm
                        .invoke_virtual(&bar, "com/ktf/kfc/GMenuBar", "itemAt", "(I)Lorg/kwis/msp/lwc/Command;", (0,))
                        .await?;
                    let value: ClassInstanceRef<String> = jvm
                        .invoke_virtual(&command, "org/kwis/msp/lwc/Command", "getString", "()Ljava/lang/String;", ())
                        .await?;
                    assert_eq!(JavaLangString::to_rust_string(&jvm, &value).await?, label);
                }
                let text: ClassInstanceRef<String> = jvm.invoke_virtual(&field, field_class, "getString", "()Ljava/lang/String;", ()).await?;
                assert_eq!(JavaLangString::to_rust_string(&jvm, &text).await?, "가나다");

                Ok(())
            },
        )
    }

    #[test]
    fn action_key_runs_the_form_command_when_the_field_is_in_another_shell() -> Result<()> {
        run_jvm_test(
            Box::new([
                wie_midp::get_protos().into(),
                get_protos().into(),
                Box::new([TextFieldJlet::as_proto(), SearchForm::as_proto()]),
            ]),
            |jvm| async move {
                let wipi_midlet_class = JavaLangString::from_rust_string(&jvm, "net/wie/WIPIMIDlet").await?;
                let _midlet: ClassInstanceRef<MIDlet> = jvm
                    .invoke_static(
                        "net/wie/Launcher",
                        "createMIDlet",
                        "(Ljava/lang/String;)Ljavax/microedition/midlet/MIDlet;",
                        (wipi_midlet_class,),
                    )
                    .await?;
                let jlet = jvm.instantiate_class("test/TextFieldJlet").await?;
                let _: () = jvm.invoke_special(&jlet, "org/kwis/msp/lcdui/Jlet", "<init>", "()V", ()).await?;
                let display: ClassInstanceRef<Display> = jvm
                    .invoke_static("org/kwis/msp/lcdui/Display", "getDefaultDisplay", "()Lorg/kwis/msp/lcdui/Display;", ())
                    .await?;
                let canvas: ClassInstanceRef<CardCanvas> = jvm
                    .get_field(&display, "org/kwis/msp/lcdui/Display", "cardCanvas", "Lnet/wie/CardCanvas;")
                    .await?;

                let form = jvm.instantiate_class("test/SearchForm").await?;
                let _: () = jvm.invoke_special(&form, "com/ktf/kfc/GMenubarForm", "<init>", "()V", ()).await?;
                let bar: ClassInstanceRef<GMenuBar> = jvm
                    .invoke_virtual(&form, "com/ktf/kfc/GMenubarForm", "getGMenuBar", "()Lcom/ktf/kfc/GMenuBar;", ())
                    .await?;
                let label = JavaLangString::from_rust_string(&jvm, "Search").await?;
                let _: () = jvm
                    .invoke_virtual(&bar, "com/ktf/kfc/GMenuBar", "setItem", "(ILjava/lang/String;)V", (1, label))
                    .await?;
                let field = jvm
                    .new_class(
                        "com/ktf/kfc/GTextField",
                        "(Lcom/ktf/kfc/GMenubarForm;Ljava/lang/String;I)V",
                        (form.clone(), None, 0),
                    )
                    .await?;
                let shell_class = "org/kwis/msp/lwc/ShellComponent";
                let shell = jvm.new_class(shell_class, "()V", ()).await?;
                let _: () = jvm
                    .invoke_virtual(&shell, shell_class, "setWorkComponent", "(Lorg/kwis/msp/lwc/Component;)V", (field,))
                    .await?;
                let _: () = jvm.invoke_virtual(&shell, shell_class, "show", "()V", ()).await?;

                let _: () = jvm
                    .invoke_virtual(&canvas, "net/wie/CardCanvas", "keyPressed", "(I)V", (MIDPKeyCode::FIRE as i32,))
                    .await?;
                let command: ClassInstanceRef<Command> = jvm
                    .invoke_virtual(&bar, "com/ktf/kfc/GMenuBar", "itemAt", "(I)Lorg/kwis/msp/lwc/Command;", (1,))
                    .await?;
                let chosen: ClassInstanceRef<Command> = jvm.get_field(&form, "test/SearchForm", "chosen", "Lorg/kwis/msp/lwc/Command;").await?;
                assert!(chosen.equals(&**command)?);
                Ok(())
            },
        )
    }
}
