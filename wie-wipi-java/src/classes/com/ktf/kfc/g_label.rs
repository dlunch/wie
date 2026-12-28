use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// class com.ktf.kfc.GLabel
#[java_class(name = "com/ktf/kfc/GLabel", extends = "org/kwis/msp/lwc/LabelComponent", public)]
pub struct GLabel;

#[java_methods]
impl GLabel {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, label: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GLabel::<init>({this:?}, {label:?})");
        jvm.invoke_special(&this, "org/kwis/msp/lwc/LabelComponent", "<init>", "(Ljava/lang/String;)V", (label,))
            .await
    }
}
