use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use crate::classes::{
    com::ktf::kfc::GTextModeListener,
    org::kwis::msp::{lcdui::InputMethodHandler, lwc::TextComponent},
};

const IM_ROMAN_SMALL: i32 = 0;
const IM_ROMAN_CAPS: i32 = 1;
const IM_NUMERIC: i32 = 2;
const IM_KOREAN: i32 = 3;
const IM_SYMBOL: i32 = 99;

// Native input-handler indices follow the handset's supported-mode order.
const NATIVE_MODES: [i32; 4] = [IM_ROMAN_CAPS, IM_ROMAN_SMALL, IM_KOREAN, IM_NUMERIC];

// class com.ktf.kfc.GTextListener
#[java_class(name = "com/ktf/kfc/GTextListener", public)]
pub struct GTextListener {
    changableIndexs: ClassInstanceRef<Array<i32>>,
    #[field(protected)]
    txtCmp: ClassInstanceRef<TextComponent>,
    imHandler: ClassInstanceRef<InputMethodHandler>,
    modeListener: ClassInstanceRef<GTextModeListener>,
}

#[java_methods]
impl GTextListener {
    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        text: ClassInstanceRef<TextComponent>,
        handler: ClassInstanceRef<InputMethodHandler>,
        constraint: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GTextListener::<init>({this:?}, {text:?}, {handler:?}, {constraint})");
        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        let defaults: &[i32] = match constraint {
            1 | 2 | 5 => &[IM_NUMERIC],
            3 | 4 => &[IM_ROMAN_CAPS, IM_ROMAN_SMALL, IM_NUMERIC],
            _ => &NATIVE_MODES,
        };
        let mut modes = jvm.instantiate_array("I", defaults.len()).await?;
        jvm.store_array(&mut modes, 0, defaults.iter().copied()).await?;
        jvm.put_field(&mut this, "com/ktf/kfc/GTextListener", "changableIndexs", "[I", modes)
            .await?;
        jvm.put_field(&mut this, "com/ktf/kfc/GTextListener", "txtCmp", "Lorg/kwis/msp/lwc/TextComponent;", text)
            .await?;
        jvm.put_field(
            &mut this,
            "com/ktf/kfc/GTextListener",
            "imHandler",
            "Lorg/kwis/msp/lcdui/InputMethodHandler;",
            handler,
        )
        .await
    }

    #[method(public, name = "setGTextModeListener")]
    async fn set_g_text_mode_listener(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        listener: ClassInstanceRef<GTextModeListener>,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GTextListener::setGTextModeListener({this:?}, {listener:?})");
        jvm.put_field(
            &mut this,
            "com/ktf/kfc/GTextListener",
            "modeListener",
            "Lcom/ktf/kfc/GTextModeListener;",
            listener,
        )
        .await
    }

    #[method(public)]
    async fn notify_input_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GTextListener::notifyInputMode({this:?})");
        let listener: ClassInstanceRef<GTextModeListener> = jvm
            .get_field(&this, "com/ktf/kfc/GTextListener", "modeListener", "Lcom/ktf/kfc/GTextModeListener;")
            .await?;
        if listener.is_null() {
            return Ok(());
        }
        let text: ClassInstanceRef<TextComponent> = jvm
            .get_field(&this, "com/ktf/kfc/GTextListener", "txtCmp", "Lorg/kwis/msp/lwc/TextComponent;")
            .await?;
        if !jvm
            .invoke_virtual::<_, bool>(&text, "org/kwis/msp/lwc/Component", "hasFocus", "()Z", ())
            .await?
        {
            return Ok(());
        }
        let handler: ClassInstanceRef<InputMethodHandler> = jvm
            .get_field(&this, "com/ktf/kfc/GTextListener", "imHandler", "Lorg/kwis/msp/lcdui/InputMethodHandler;")
            .await?;
        let mode: ClassInstanceRef<String> = jvm
            .invoke_virtual(
                &handler,
                "org/kwis/msp/lcdui/InputMethodHandler",
                "getCurrentModeCode",
                "()Ljava/lang/String;",
                (),
            )
            .await?;
        jvm.invoke_virtual(
            &listener,
            "com/ktf/kfc/GTextModeListener",
            "inputModeChanged",
            "(Ljava/lang/String;Lorg/kwis/msp/lwc/TextComponent;)V",
            (mode, text),
        )
        .await
    }

    #[method(public, name = "setIMEModes")]
    async fn set_ime_modes(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, modes: ClassInstanceRef<Array<i32>>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GTextListener::setIMEModes({this:?}, {modes:?})");
        if modes.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "modes").await);
        }
        let values = jvm.load_array::<i32>(&modes, 0, jvm.array_length(&modes).await?).await?;
        if values.iter().any(|mode| !NATIVE_MODES.contains(mode) && *mode != IM_SYMBOL) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Unknown KFC input mode").await);
        }
        let mut order = jvm.instantiate_array("I", values.len()).await?;
        jvm.store_array(&mut order, 0, values.iter().copied()).await?;
        jvm.put_field(&mut this, "com/ktf/kfc/GTextListener", "changableIndexs", "[I", order)
            .await?;
        Self::select_mode(jvm, &this, false).await
    }

    #[method(name = "changeIMEMode")]
    async fn change_ime_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GTextListener::changeIMEMode({this:?})");
        Self::select_mode(jvm, &this, true).await
    }

    pub async fn select_mode(jvm: &Jvm, this: &ClassInstanceRef<Self>, advance: bool) -> JvmResult<()> {
        let modes: ClassInstanceRef<Array<i32>> = jvm.get_field(this, "com/ktf/kfc/GTextListener", "changableIndexs", "[I").await?;
        let values = jvm.load_array::<i32>(&modes, 0, jvm.array_length(&modes).await?).await?;
        let handler: ClassInstanceRef<InputMethodHandler> = jvm
            .get_field(this, "com/ktf/kfc/GTextListener", "imHandler", "Lorg/kwis/msp/lcdui/InputMethodHandler;")
            .await?;
        let start = if advance {
            let current: i32 = jvm
                .invoke_virtual(&handler, "org/kwis/msp/lcdui/InputMethodHandler", "getCurrentMode", "()I", ())
                .await?;
            values
                .iter()
                .position(|&mode| mode == NATIVE_MODES[current as usize])
                .map_or(0, |i| i + 1)
        } else {
            0
        };
        for &mode in values.iter().cycle().skip(start).take(values.len()) {
            if let Some(index) = NATIVE_MODES.iter().position(|&candidate| candidate == mode)
                && jvm
                    .invoke_virtual::<_, bool>(
                        &handler,
                        "org/kwis/msp/lcdui/InputMethodHandler",
                        "setCurrentMode",
                        "(I)Z",
                        (index as i32,),
                    )
                    .await?
            {
                return jvm.invoke_virtual(this, "com/ktf/kfc/GTextListener", "notifyInputMode", "()V", ()).await;
            }
        }
        Ok(())
    }
}
