use jvm::{ClassInstanceRef, Jvm, Result};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use crate::classes::javax::wireless::messaging::{Message, MessageListener};

// interface javax.wireless.messaging.MessageConnection
#[java_class(
    name = "javax/wireless/messaging/MessageConnection",
    implements("javax/microedition/io/Connection"),
    public,
    interface,
    abstract
)]
pub struct MessageConnection;

#[java_methods]
impl MessageConnection {
    #[method(public)]
    async fn new_message(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        r#type: ClassInstanceRef<String>,
    ) -> Result<ClassInstanceRef<Message>>;

    #[method(public)]
    async fn send(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, msg: ClassInstanceRef<Message>) -> Result<()>;

    #[method(public)]
    async fn receive(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<Message>>;

    #[method(public)]
    async fn set_message_listener(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        listener: ClassInstanceRef<MessageListener>,
    ) -> Result<()>;
}
