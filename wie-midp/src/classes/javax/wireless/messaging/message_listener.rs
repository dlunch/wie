use jvm::{ClassInstanceRef, Jvm, Result};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::javax::wireless::messaging::MessageConnection;

// interface javax.wireless.messaging.MessageListener
#[java_class(name = "javax/wireless/messaging/MessageListener", public, interface, abstract)]
pub struct MessageListener;

#[java_methods]
impl MessageListener {
    #[method(public)]
    async fn notify_incoming_message(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        conn: ClassInstanceRef<MessageConnection>,
    ) -> Result<()>;
}
