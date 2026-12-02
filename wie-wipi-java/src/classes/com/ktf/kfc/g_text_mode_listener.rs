use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use crate::classes::org::kwis::msp::lwc::TextComponent;

// interface com.ktf.kfc.GTextModeListener
#[java_class(name = "com/ktf/kfc/GTextModeListener", public, interface, abstract)]
pub struct GTextModeListener;

#[java_methods]
impl GTextModeListener {
    #[method(public)]
    async fn input_mode_changed(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        new_mode: ClassInstanceRef<String>,
        text: ClassInstanceRef<TextComponent>,
    ) -> JvmResult<()>;
}
