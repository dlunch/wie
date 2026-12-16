use jvm::{ClassInstanceRef, Jvm, Result};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// interface javax.wireless.messaging.TextMessage
#[java_class(
    name = "javax/wireless/messaging/TextMessage",
    implements("javax/wireless/messaging/Message"),
    public,
    interface,
    abstract
)]
pub struct TextMessage;

#[java_methods]
impl TextMessage {
    #[method(public)]
    async fn get_payload_text(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<String>>;

    #[method(public)]
    async fn set_payload_text(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, data: ClassInstanceRef<String>) -> Result<()>;
}
