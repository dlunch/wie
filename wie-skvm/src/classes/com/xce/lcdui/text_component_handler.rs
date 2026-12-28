use alloc::{vec, vec::Vec};

use jvm::{ClassInstanceRef, JavaChar, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::Object;

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::net::wie::MIDPKeyCode;

use super::TextComponent;

const ENG_CAPITAL: i32 = 1;
const ENG_SMALL: i32 = 2;
pub const NUMBER: i32 = 4;
const SYMBOL: i32 = 8;
const HANGUL: i32 = 16;

// class com.xce.lcdui.TextComponentHandler
#[java_class(name = "com/xce/lcdui/TextComponentHandler", public, abstract)]
pub struct TextComponentHandler {
    #[field(private, static)]
    instance: ClassInstanceRef<Self>,
    #[field(private)]
    target: ClassInstanceRef<Object>,
    #[field(private)]
    inputMode: i32,
}

#[java_methods]
impl TextComponentHandler {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.xce.lcdui.TextComponentHandler::<init>({this:?})");
        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        jvm.put_field(&this, "com/xce/lcdui/TextComponentHandler", "inputMode", "I", HANGUL).await
    }

    #[method(name = "getTextComponentHandler", public, static)]
    async fn get_handler(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<Self>> {
        tracing::debug!("com.xce.lcdui.TextComponentHandler::getTextComponentHandler()");
        let instance: ClassInstanceRef<Self> = jvm
            .get_static_field("com/xce/lcdui/TextComponentHandler", "instance", "Lcom/xce/lcdui/TextComponentHandler;")
            .await?;
        if !instance.is_null() {
            return Ok(instance);
        }
        let instance = jvm.new_class("net/wie/WieTextComponentHandler", "()V", ()).await?;
        jvm.put_static_field(
            "com/xce/lcdui/TextComponentHandler",
            "instance",
            "Lcom/xce/lcdui/TextComponentHandler;",
            instance.clone(),
        )
        .await?;
        Ok(instance.into())
    }

    #[method(public, static)]
    async fn is_loaded(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<bool> {
        tracing::debug!("com.xce.lcdui.TextComponentHandler::isLoaded()");
        let instance: ClassInstanceRef<Self> = jvm
            .get_static_field("com/xce/lcdui/TextComponentHandler", "instance", "Lcom/xce/lcdui/TextComponentHandler;")
            .await?;
        Ok(!instance.is_null())
    }

    #[method(public)]
    async fn get_text_component(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<TextComponent>> {
        tracing::debug!("com.xce.lcdui.TextComponentHandler::getTextComponent({this:?})");
        jvm.get_field(&this, "com/xce/lcdui/TextComponentHandler", "target", "Ljava/lang/Object;")
            .await
    }

    #[method(name = "setTextComponent", public)]
    async fn set_component(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        component: ClassInstanceRef<TextComponent>,
    ) -> JvmResult<()> {
        tracing::debug!("com.xce.lcdui.TextComponentHandler::setTextComponent({this:?}, {component:?})");
        jvm.put_field(
            &this,
            "com/xce/lcdui/TextComponentHandler",
            "target",
            "Ljava/lang/Object;",
            component.clone(),
        )
        .await?;
        if component.is_null() {
            return Ok(());
        }
        let constraints: i32 = jvm
            .invoke_virtual(&component, "com/xce/lcdui/TextComponent", "getConstraints", "()I", ())
            .await?;
        Self::reset_input_mode(jvm, &this, constraints).await
    }

    pub async fn reset_input_mode(jvm: &Jvm, this: &ClassInstanceRef<Self>, constraints: i32) -> JvmResult<()> {
        let input_mode = if Self::is_numeric(constraints) { NUMBER } else { HANGUL };
        jvm.put_field(this, "com/xce/lcdui/TextComponentHandler", "inputMode", "I", input_mode)
            .await
    }

    // MIDP NUMERIC, PHONENUMBER, and DECIMAL fields take the typed character directly.
    pub fn is_numeric(constraints: i32) -> bool {
        matches!(constraints & 0xffff, 2 | 3 | 5)
    }

    #[method(public)]
    async fn get_input_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.xce.lcdui.TextComponentHandler::getInputMode({this:?})");
        jvm.get_field(&this, "com/xce/lcdui/TextComponentHandler", "inputMode", "I").await
    }

    // Apps press the mode key until getInputMode returns the mode they want, and find the key by
    // expecting ENG_CAPITAL right after HANGUL.
    pub async fn switch_input_mode(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<()> {
        let input_mode: i32 = jvm.get_field(this, "com/xce/lcdui/TextComponentHandler", "inputMode", "I").await?;
        let next_mode = match input_mode {
            HANGUL => ENG_CAPITAL,
            ENG_CAPITAL => ENG_SMALL,
            ENG_SMALL => NUMBER,
            NUMBER => SYMBOL,
            _ => HANGUL,
        };
        jvm.put_field(this, "com/xce/lcdui/TextComponentHandler", "inputMode", "I", next_mode)
            .await
    }

    #[method(public)]
    async fn clear(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::warn!("stub com.xce.lcdui.TextComponentHandler::clear({this:?})");
        Ok(())
    }

    #[method(public)]
    async fn key_pressed(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, key: i32) -> JvmResult<bool> {
        tracing::debug!("com.xce.lcdui.TextComponentHandler::keyPressed({this:?}, {key})");

        let component: ClassInstanceRef<Object> = jvm
            .get_field(&this, "com/xce/lcdui/TextComponentHandler", "target", "Ljava/lang/Object;")
            .await?;
        if component.is_null() {
            return Ok(false);
        }
        if !jvm.is_instance(&**component, "com/xce/lcdui/TextComponent") {
            let editing_key = (MIDPKeyCode::KEY_NUM0 as i32..=MIDPKeyCode::KEY_NUM9 as i32).contains(&key)
                || matches!(
                    MIDPKeyCode::from_raw(key),
                    Some(MIDPKeyCode::KEY_STAR | MIDPKeyCode::KEY_POUND | MIDPKeyCode::CLEAR)
                );
            if editing_key {
                // A subclass can forward its own keyPressed to the handler. Dispatch to the built-in editor.
                let _: () = jvm
                    .invoke_special(&component, "com/xce/lcdui/XTextField", "keyPressed", "(I)V", (key,))
                    .await?;
            }
            return Ok(editing_key);
        }
        let constraints: i32 = jvm
            .invoke_virtual(&component, "com/xce/lcdui/TextComponent", "getConstraints", "()I", ())
            .await?;
        let digit = (MIDPKeyCode::KEY_NUM0 as i32..=MIDPKeyCode::KEY_NUM9 as i32).contains(&key);
        if constraints & 0x20000 != 0 {
            return Ok(key == MIDPKeyCode::CLEAR as i32 || digit);
        }
        if matches!(
            MIDPKeyCode::from_raw(key),
            Some(MIDPKeyCode::UP | MIDPKeyCode::DOWN | MIDPKeyCode::LEFT | MIDPKeyCode::RIGHT)
        ) {
            let _: () = jvm
                .invoke_virtual(&component, "com/xce/lcdui/TextComponent", "moveCursor", "(I)V", (key,))
                .await?;
            return Ok(false);
        }

        let size: i32 = jvm.invoke_virtual(&component, "com/xce/lcdui/TextComponent", "size", "()I", ()).await?;
        if key == MIDPKeyCode::CLEAR as i32 {
            if size > 0 {
                let _: () = jvm.invoke_virtual(&component, "com/xce/lcdui/TextComponent", "delete", "()V", ()).await?;
                let _: () = jvm
                    .invoke_virtual(&component, "com/xce/lcdui/TextComponent", "repaint", "()V", ())
                    .await?;
            }
            return Ok(true);
        }
        let numeric = Self::is_numeric(constraints);
        if key == MIDPKeyCode::KEY_POUND as i32 && !numeric {
            Self::switch_input_mode(jvm, &this).await?;
            let _: () = jvm
                .invoke_virtual(&component, "com/xce/lcdui/TextComponent", "repaintIM", "()V", ())
                .await?;
            return Ok(true);
        }
        let typing_key = digit || (key == MIDPKeyCode::KEY_STAR as i32 && !numeric);
        let max_size: i32 = jvm
            .invoke_virtual(&component, "com/xce/lcdui/TextComponent", "getMaxSize", "()I", ())
            .await?;
        if size >= max_size || !typing_key {
            return Ok(typing_key);
        }
        let input_mode: i32 = jvm
            .invoke_virtual(&this, "com/xce/lcdui/TextComponentHandler", "getInputMode", "()I", ())
            .await?;
        let text: Vec<JavaChar> = if input_mode == NUMBER {
            vec![key as JavaChar]
        } else {
            // TextComponent cannot be read back, so the host input starts empty and its result is inserted.
            context
                .system()
                .platform()
                .text_input("")
                .await
                .unwrap_or_default()
                .encode_utf16()
                .collect()
        };
        if text.is_empty() {
            return Ok(true);
        }
        for character in text.into_iter().take((max_size - size) as usize) {
            let _: () = jvm
                .invoke_virtual(&component, "com/xce/lcdui/TextComponent", "insert", "(C)V", (character,))
                .await?;
        }
        let _: () = jvm
            .invoke_virtual(&component, "com/xce/lcdui/TextComponent", "repaint", "()V", ())
            .await?;
        Ok(true)
    }

    #[method(public)]
    async fn key_repeated(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, key: i32) -> JvmResult<bool> {
        tracing::debug!("com.xce.lcdui.TextComponentHandler::keyRepeated({this:?}, {key})");

        // Key repeats are ignored, so a held key types its character once.
        Ok(false)
    }

    #[method(public)]
    async fn key_released(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, key: i32) -> JvmResult<bool> {
        tracing::warn!("stub com.xce.lcdui.TextComponentHandler::keyReleased({this:?}, {key})");
        Ok(false)
    }
}
