use alloc::vec::Vec;

use jvm::{ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use wie_midp::classes::net::wie::KeyboardEventType;

use crate::classes::org::kwis::msp::lcdui::InputMethodListener;

// class org.kwis.msp.lcdui.InputMethodHandler
#[java_class(name = "org/kwis/msp/lcdui/InputMethodHandler", public)]
pub struct InputMethodHandler {
    #[field(private)]
    currentMode: i32,
    #[field(private)]
    allowedModes: i32,
    #[field(private)]
    listener: ClassInstanceRef<InputMethodListener>,
}

#[java_methods]
impl InputMethodHandler {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, constraint: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.InputMethodHandler::<init>({this:?}, {constraint})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;

        // Mode indices follow the native supported-mode order: EN/L, EN/S, KO, N123.
        let (allowed_modes, current_mode) = match constraint {
            0 => (0b1111, 0),
            1 | 2 | 5 => (0b1000, 3),
            3 | 4 => (0b1011, 0),
            _ => return Err(jvm.exception("java/lang/IllegalArgumentException", "Unsupported input constraint").await),
        };
        jvm.put_field(&this, "org/kwis/msp/lcdui/InputMethodHandler", "allowedModes", "I", allowed_modes)
            .await?;
        jvm.put_field(&this, "org/kwis/msp/lcdui/InputMethodHandler", "currentMode", "I", current_mode)
            .await?;

        Ok(())
    }

    #[method(public)]
    async fn get_current_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.InputMethodHandler::getCurrentMode({this:?})");
        jvm.get_field(&this, "org/kwis/msp/lcdui/InputMethodHandler", "currentMode", "I").await
    }

    #[method(public)]
    async fn get_current_input_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.InputMethodHandler::getCurrentInputMode({this:?})");
        jvm.get_field(&this, "org/kwis/msp/lcdui/InputMethodHandler", "currentMode", "I").await
    }

    #[method(public)]
    async fn change_current_mode_to_next(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.InputMethodHandler::changeCurrentModeToNext({this:?})");

        let current_mode: i32 = jvm.get_field(&this, "org/kwis/msp/lcdui/InputMethodHandler", "currentMode", "I").await?;
        let allowed_modes: i32 = jvm.get_field(&this, "org/kwis/msp/lcdui/InputMethodHandler", "allowedModes", "I").await?;
        let next_mode = (1..4)
            .map(|step| (current_mode + step) % 4)
            .find(|mode| allowed_modes & (1 << mode) != 0)
            .unwrap_or(current_mode);
        jvm.put_field(&this, "org/kwis/msp/lcdui/InputMethodHandler", "currentMode", "I", next_mode)
            .await
    }

    #[method(public)]
    async fn get_current_mode_code(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<String>> {
        tracing::debug!("org.kwis.msp.lcdui.InputMethodHandler::getCurrentModeCode({this:?})");
        let mode: i32 = jvm.get_field(&this, "org/kwis/msp/lcdui/InputMethodHandler", "currentMode", "I").await?;
        Ok(JavaLangString::from_rust_string(jvm, ["EN/L", "EN/S", "KO", "N123"][mode as usize])
            .await?
            .into())
    }

    #[method(public)]
    async fn set_current_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, mode: i32) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.lcdui.InputMethodHandler::setCurrentMode({this:?}, {mode})");

        if !(0..4).contains(&mode) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Unsupported input mode").await);
        }
        let allowed_modes: i32 = jvm.get_field(&this, "org/kwis/msp/lcdui/InputMethodHandler", "allowedModes", "I").await?;
        if allowed_modes & (1 << mode) == 0 {
            return Ok(false);
        }
        jvm.put_field(&this, "org/kwis/msp/lcdui/InputMethodHandler", "currentMode", "I", mode)
            .await?;

        Ok(true)
    }

    #[method(public, final)]
    async fn notify_key_input(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, key_code: i32, kind: i32) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.lcdui.InputMethodHandler::notifyKeyInput({this:?}, {key_code}, {kind})");

        // Only character keys type text; the title moves, deletes and confirms with the others itself.
        if kind != KeyboardEventType::KeyPressed as i32 || !matches!(u8::try_from(key_code), Ok(b'#' | b'*' | b'0'..=b'9')) {
            return Ok(false);
        }
        let listener: ClassInstanceRef<InputMethodListener> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/InputMethodHandler",
                "listener",
                "Lorg/kwis/msp/lcdui/InputMethodListener;",
            )
            .await?;
        if listener.is_null() {
            return Ok(false);
        }
        let text: Vec<u16> = context
            .system()
            .platform()
            .text_input("")
            .await
            .unwrap_or_default()
            .encode_utf16()
            .collect();
        if text.is_empty() {
            return Ok(false);
        }
        let length = text.len();
        let array = jvm.instantiate_array("C", length).await?;
        jvm.store_array(&array, 0, text).await?;
        // The listener owns the text being edited, so the host input starts empty and -1 inserts its result at the cursor.
        let _: () = jvm
            .invoke_virtual(
                &listener,
                "org/kwis/msp/lcdui/InputMethodListener",
                "notifyTextChanged",
                "([CII)V",
                (array, length as i32, -1),
            )
            .await?;

        Ok(true)
    }

    #[method(public)]
    async fn hide_symbol_card(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::warn!("stub org.kwis.msp.lcdui.InputMethodHandler::hideSymbolCard({this:?})");

        Ok(())
    }

    #[method(public)]
    async fn set_input_method_listener(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        listener: ClassInstanceRef<InputMethodListener>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.InputMethodHandler::setInputMethodListener({this:?}, {listener:?})");

        jvm.put_field(
            &this,
            "org/kwis/msp/lcdui/InputMethodHandler",
            "listener",
            "Lorg/kwis/msp/lcdui/InputMethodListener;",
            listener,
        )
        .await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use jvm::{Array, ClassInstanceRef, JavaChar, JavaError, Jvm, Result as JvmResult};
    use jvm_class_proto::{java_class, java_methods};
    use test_utils::{TestPlatform, run_jvm_test, run_jvm_test_with_system};
    use wie_jvm_support::WieJvmContext;
    use wie_util::Result;

    use crate::get_protos;

    #[java_class(
        name = "org/kwis/msp/lcdui/TestRecordingInputMethodListener",
        implements("org/kwis/msp/lcdui/InputMethodListener"),
        public
    )]
    struct RecordingListener {
        #[field(public)]
        count: i32,
    }

    #[java_methods]
    impl RecordingListener {
        #[method(constructor, public)]
        async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
            jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
        }

        #[method(public)]
        async fn notify_text_changed(
            jvm: &Jvm,
            _: &mut WieJvmContext,
            this: ClassInstanceRef<Self>,
            _text: ClassInstanceRef<Array<JavaChar>>,
            _length: i32,
            _mode: i32,
        ) -> JvmResult<()> {
            const CLASS: &str = "org/kwis/msp/lcdui/TestRecordingInputMethodListener";
            let count: i32 = jvm.get_field(&this, CLASS, "count", "I").await?;
            jvm.put_field(&this, CLASS, "count", "I", count + 1).await
        }
    }

    #[test]
    fn only_character_keys_ask_for_text() -> Result<()> {
        let protos = Box::new([get_protos().into(), [RecordingListener::as_proto()].into()]);
        run_jvm_test_with_system(protos, Box::new(TestPlatform::new().with_text_input("가")), |jvm, _| async move {
            const CLASS: &str = "org/kwis/msp/lcdui/InputMethodHandler";
            const LISTENER: &str = "org/kwis/msp/lcdui/TestRecordingInputMethodListener";
            let handler = jvm.new_class(CLASS, "(I)V", (0,)).await?;
            let listener = jvm.new_class(LISTENER, "()V", ()).await?;
            let _: () = jvm
                .invoke_virtual(
                    &handler,
                    CLASS,
                    "setInputMethodListener",
                    "(Lorg/kwis/msp/lcdui/InputMethodListener;)V",
                    (listener.clone(),),
                )
                .await?;
            // Navigation, clear and released keys stay with the title; a pressed character key brings the text.
            for (key, kind, consumed) in [(-2, 1, false), (-16, 1, false), (b'2' as i32, 2, false), (b'2' as i32, 1, true)] {
                let result: bool = jvm.invoke_virtual(&handler, CLASS, "notifyKeyInput", "(II)Z", (key, kind)).await?;
                assert_eq!(result, consumed);
            }
            assert_eq!(jvm.get_field::<i32>(&listener, LISTENER, "count", "I").await?, 1);
            Ok(())
        })
    }

    #[test]
    fn input_modes_respect_constructor_constraints() -> Result<()> {
        run_jvm_test(Box::new([get_protos().into()]), |jvm| async move {
            let class = "org/kwis/msp/lcdui/InputMethodHandler";
            for (constraint, initial, mode, accepted) in [
                (0, 0, 2, true),
                (1, 3, 0, false),
                (2, 3, 0, false),
                (5, 3, 0, false),
                (3, 0, 2, false),
                (4, 0, 2, false),
                (3, 0, 1, true),
                (4, 0, 3, true),
            ] {
                let handler = jvm.new_class(class, "(I)V", (constraint,)).await?;
                assert_eq!(jvm.invoke_virtual::<_, i32>(&handler, class, "getCurrentMode", "()I", ()).await?, initial);
                assert_eq!(
                    jvm.invoke_virtual::<_, bool>(&handler, class, "setCurrentMode", "(I)Z", (mode,)).await?,
                    accepted
                );
                assert_eq!(
                    jvm.invoke_virtual::<_, i32>(&handler, class, "getCurrentMode", "()I", ()).await?,
                    if accepted { mode } else { initial }
                );
            }
            // The next mode skips the modes the constraint does not allow and wraps around.
            for (constraint, modes) in [(3, [1, 3, 0]), (1, [3, 3, 3])] {
                let handler = jvm.new_class(class, "(I)V", (constraint,)).await?;
                for mode in modes {
                    let _: () = jvm.invoke_virtual(&handler, class, "changeCurrentModeToNext", "()V", ()).await?;
                    assert_eq!(
                        jvm.invoke_virtual::<_, i32>(&handler, class, "getCurrentInputMode", "()I", ()).await?,
                        mode
                    );
                }
            }
            let handler = jvm.new_class(class, "(I)V", (0,)).await?;
            for mode in [-1, 4] {
                let result: JvmResult<bool> = jvm.invoke_virtual(&handler, class, "setCurrentMode", "(I)Z", (mode,)).await;
                let Err(JavaError::JavaException(exception)) = result else {
                    panic!("unsupported input mode was accepted");
                };
                assert!(jvm.is_instance(&*exception, "java/lang/IllegalArgumentException"));
                assert_eq!(jvm.invoke_virtual::<_, i32>(&handler, class, "getCurrentMode", "()I", ()).await?, 0);
            }
            let result = jvm.new_class(class, "(I)V", (6,)).await;
            let Err(JavaError::JavaException(exception)) = result else {
                panic!("unsupported input constraint was accepted");
            };
            assert!(jvm.is_instance(&*exception, "java/lang/IllegalArgumentException"));
            Ok(())
        })
    }
}
