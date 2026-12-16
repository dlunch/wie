use jvm::{ClassInstanceRef, Jvm, Result};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// interface javax.wireless.messaging.Message
#[java_class(name = "javax/wireless/messaging/Message", public, interface, abstract)]
pub struct Message;

#[java_methods]
impl Message {
    #[method(public)]
    async fn get_address(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<String>>;

    #[method(public)]
    async fn set_address(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, address: ClassInstanceRef<String>) -> Result<()>;
}
