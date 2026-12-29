use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::{
    javax::microedition::lcdui::{Canvas, Item},
    net::wie::{KeyboardEventType, MIDPKeyCode},
};

use super::KeyDispatcher;

// class com.siemens.mp.lcdui.Form
#[java_class(name = "com/siemens/mp/lcdui/Form", extends = "javax/microedition/lcdui/Form", public)]
pub struct Form {
    #[field(private)]
    keyDispatcher: ClassInstanceRef<KeyDispatcher>,
}

#[java_methods]
impl Form {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, title: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.lcdui.Form::<init>({this:?}, {title:?})");

        jvm.invoke_special(&this, "javax/microedition/lcdui/Form", "<init>", "(Ljava/lang/String;)V", (title,))
            .await
    }

    #[method(constructor, public)]
    async fn init_with_items(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        title: ClassInstanceRef<String>,
        items: ClassInstanceRef<Array<ClassInstanceRef<Item>>>,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.lcdui.Form::<init>({this:?}, {title:?}, {items:?})");

        jvm.invoke_special(
            &this,
            "javax/microedition/lcdui/Form",
            "<init>",
            "(Ljava/lang/String;[Ljavax/microedition/lcdui/Item;)V",
            (title, items),
        )
        .await
    }

    #[method(public)]
    async fn set_key_dispatcher(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        dispatcher: ClassInstanceRef<KeyDispatcher>,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.lcdui.Form::setKeyDispatcher({this:?}, {dispatcher:?})");

        jvm.put_field(
            &this,
            "com/siemens/mp/lcdui/Form",
            "keyDispatcher",
            "Lcom/siemens/mp/lcdui/KeyDispatcher;",
            dispatcher,
        )
        .await
    }

    #[method(protected)]
    async fn handle_key_event(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, event: i32, code: i32) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.lcdui.Form::handleKeyEvent({this:?}, {event}, {code})");

        if matches!(
            KeyboardEventType::from_raw(event),
            Some(KeyboardEventType::KeyPressed | KeyboardEventType::KeyRepeated)
        ) {
            let dispatcher: ClassInstanceRef<KeyDispatcher> = jvm
                .get_field(
                    &this,
                    "com/siemens/mp/lcdui/Form",
                    "keyDispatcher",
                    "Lcom/siemens/mp/lcdui/KeyDispatcher;",
                )
                .await?;
            if !dispatcher.is_null() {
                // Form dispatchers keep the MIDP codes for editing and phone keys.
                let key = match MIDPKeyCode::from_raw(code) {
                    Some(MIDPKeyCode::CLEAR | MIDPKeyCode::CALL | MIDPKeyCode::HANGUP) => code,
                    _ => Canvas::device_key_code(jvm, code).await?,
                };
                let handled: bool = jvm
                    .invoke_virtual(&dispatcher, "com/siemens/mp/lcdui/KeyDispatcher", "keyEvent", "(I)Z", (key,))
                    .await?;
                if handled {
                    return Ok(());
                }
            }
        }
        jvm.invoke_special(&this, "javax/microedition/lcdui/Form", "handleKeyEvent", "(II)V", (event, code))
            .await
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
    use jvm_class_proto::{java_class, java_methods};
    use test_utils::run_jvm_test;

    use wie_jvm_support::{WieJavaClassProto, WieJvmContext};
    use wie_midp::classes::{
        javax::microedition::lcdui::{Canvas, Display, Form, Item},
        net::wie::{KeyboardEventType, MIDPKeyCode},
    };

    #[java_class(name = "test/KeyDispatcher", implements("com/siemens/mp/lcdui/KeyDispatcher"), public)]
    struct RecordingDispatcher {
        #[field(public)]
        key: i32,
    }

    #[java_methods]
    impl RecordingDispatcher {
        #[method(public)]
        async fn key_event(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, key: i32) -> JvmResult<bool> {
            jvm.put_field(&this, "test/KeyDispatcher", "key", "I", key).await?;
            Ok(key == -61)
        }
    }

    fn test_protos() -> Box<[Box<[WieJavaClassProto]>]> {
        Box::new([
            wie_midp::get_protos().into(),
            crate::get_protos().into(),
            [RecordingDispatcher::as_proto()].into(),
        ])
    }

    async fn set_dispatcher(jvm: &Jvm, form: &ClassInstanceRef<Form>, dispatcher: ClassInstanceRef<RecordingDispatcher>) -> JvmResult<()> {
        jvm.invoke_virtual(
            form,
            "com/siemens/mp/lcdui/Form",
            "setKeyDispatcher",
            "(Lcom/siemens/mp/lcdui/KeyDispatcher;)V",
            (dispatcher,),
        )
        .await
    }

    async fn show_with_dispatcher(
        jvm: &Jvm,
        form: &ClassInstanceRef<Form>,
    ) -> JvmResult<(ClassInstanceRef<Display>, ClassInstanceRef<RecordingDispatcher>)> {
        let display: ClassInstanceRef<Display> = jvm.new_class("javax/microedition/lcdui/Display", "()V", ()).await?.into();
        let dispatcher: ClassInstanceRef<RecordingDispatcher> = jvm.instantiate_class("test/KeyDispatcher").await?.into();
        set_dispatcher(jvm, form, dispatcher.clone()).await?;
        let _: () = jvm
            .invoke_virtual(
                &display,
                "javax/microedition/lcdui/Display",
                "setCurrent",
                "(Ljavax/microedition/lcdui/Displayable;)V",
                (form.clone(),),
            )
            .await?;

        Ok((display, dispatcher))
    }

    async fn send_key(jvm: &Jvm, display: &ClassInstanceRef<Display>, event: KeyboardEventType, key: MIDPKeyCode) -> JvmResult<()> {
        jvm.invoke_virtual(
            display,
            "javax/microedition/lcdui/Display",
            "handleKeyEvent",
            "(II)V",
            (event as i32, key as i32),
        )
        .await
    }

    #[test]
    fn dispatches_keys_before_the_focused_item() -> wie_util::Result<()> {
        run_jvm_test(test_protos(), |jvm| async move {
            Canvas::set_key_codes(&jvm, [(MIDPKeyCode::LEFT, -61), (MIDPKeyCode::RIGHT, -62)]).await?;
            let form: ClassInstanceRef<Form> = jvm.new_class("com/siemens/mp/lcdui/Form", "(Ljava/lang/String;)V", (None,)).await?.into();
            let gauge = jvm
                .new_class("javax/microedition/lcdui/Gauge", "(Ljava/lang/String;ZII)V", (None, true, 10, 5))
                .await?;
            let _: i32 = jvm
                .invoke_virtual(
                    &form,
                    "javax/microedition/lcdui/Form",
                    "append",
                    "(Ljavax/microedition/lcdui/Item;)I",
                    (gauge.clone(),),
                )
                .await?;
            let (display, dispatcher) = show_with_dispatcher(&jvm, &form).await?;

            for (event, key, delivered, value) in [
                (KeyboardEventType::KeyPressed, MIDPKeyCode::LEFT, -61, 5),
                (KeyboardEventType::KeyReleased, MIDPKeyCode::LEFT, 0, 5),
                (KeyboardEventType::KeyPressed, MIDPKeyCode::RIGHT, -62, 6),
                (KeyboardEventType::KeyRepeated, MIDPKeyCode::RIGHT, -62, 7),
                (KeyboardEventType::KeyReleased, MIDPKeyCode::RIGHT, 0, 7),
            ] {
                jvm.put_field(&dispatcher, "test/KeyDispatcher", "key", "I", 0).await?;
                send_key(&jvm, &display, event, key).await?;
                assert_eq!(jvm.get_field::<i32>(&dispatcher, "test/KeyDispatcher", "key", "I").await?, delivered);
                assert_eq!(
                    jvm.invoke_virtual::<_, i32>(&gauge, "javax/microedition/lcdui/Gauge", "getValue", "()I", ())
                        .await?,
                    value
                );
            }

            set_dispatcher(&jvm, &form, None.into()).await?;
            send_key(&jvm, &display, KeyboardEventType::KeyPressed, MIDPKeyCode::LEFT).await?;
            assert_eq!(jvm.get_field::<i32>(&dispatcher, "test/KeyDispatcher", "key", "I").await?, 0);
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&gauge, "javax/microedition/lcdui/Gauge", "getValue", "()I", ())
                    .await?,
                6
            );
            Ok(())
        })
    }

    #[test]
    fn dispatcher_uses_the_active_keypad() -> wie_util::Result<()> {
        run_jvm_test(test_protos(), |jvm| async move {
            let form: ClassInstanceRef<Form> = jvm.new_class("com/siemens/mp/lcdui/Form", "(Ljava/lang/String;)V", (None,)).await?.into();
            let (display, dispatcher) = show_with_dispatcher(&jvm, &form).await?;

            send_key(&jvm, &display, KeyboardEventType::KeyPressed, MIDPKeyCode::RIGHT).await?;
            assert_eq!(
                jvm.get_field::<i32>(&dispatcher, "test/KeyDispatcher", "key", "I").await?,
                MIDPKeyCode::RIGHT as i32
            );

            Canvas::set_key_codes(
                &jvm,
                [
                    (MIDPKeyCode::RIGHT, -4),
                    (MIDPKeyCode::RIGHT_SOFT_KEY, -7),
                    (MIDPKeyCode::CLEAR, -8),
                    (MIDPKeyCode::CALL, -10),
                    (MIDPKeyCode::HANGUP, -11),
                ],
            )
            .await?;
            for (key, expected) in [
                (MIDPKeyCode::RIGHT, -4),
                (MIDPKeyCode::RIGHT_SOFT_KEY, -7),
                (MIDPKeyCode::CLEAR, MIDPKeyCode::CLEAR as i32),
                (MIDPKeyCode::CALL, MIDPKeyCode::CALL as i32),
                (MIDPKeyCode::HANGUP, MIDPKeyCode::HANGUP as i32),
                (MIDPKeyCode::KEY_NUM5, 53),
            ] {
                send_key(&jvm, &display, KeyboardEventType::KeyPressed, key).await?;
                assert_eq!(jvm.get_field::<i32>(&dispatcher, "test/KeyDispatcher", "key", "I").await?, expected);
            }
            Ok(())
        })
    }

    #[test]
    fn form_preserves_initial_items() -> wie_util::Result<()> {
        run_jvm_test(test_protos(), |jvm| async move {
            let item = jvm
                .new_class("javax/microedition/lcdui/Gauge", "(Ljava/lang/String;ZII)V", (None, true, 10, 3))
                .await?;
            let items = jvm.instantiate_array("[Ljavax/microedition/lcdui/Item;", 1).await?;
            jvm.store_array(&items, 0, [item.clone()]).await?;
            let form = jvm
                .new_class(
                    "com/siemens/mp/lcdui/Form",
                    "(Ljava/lang/String;[Ljavax/microedition/lcdui/Item;)V",
                    (None, items),
                )
                .await?;
            let first: ClassInstanceRef<Item> = jvm
                .invoke_virtual(&form, "javax/microedition/lcdui/Form", "get", "(I)Ljavax/microedition/lcdui/Item;", (0,))
                .await?;
            assert_eq!(first.identity(), item.identity());
            Ok(())
        })
    }
}
