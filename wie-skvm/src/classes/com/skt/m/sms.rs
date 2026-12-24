use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use super::{SMSListener, SMSMessage};

// class com.skt.m.SMS
#[java_class(name = "com/skt/m/SMS", public, final)]
pub struct SMS {
    #[field(private, static)]
    listener: ClassInstanceRef<SMSListener>,
}

#[java_methods]
impl SMS {
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _context: &mut WieJvmContext) -> JvmResult<()> {
        jvm.put_static_field(
            "com/skt/m/SMS",
            "listener",
            "Lcom/skt/m/SMSListener;",
            ClassInstanceRef::<SMSListener>::new(None),
        )
        .await
    }

    #[method(public, static)]
    async fn get(jvm: &Jvm, _context: &mut WieJvmContext, index: i32) -> JvmResult<ClassInstanceRef<SMSMessage>> {
        tracing::warn!("stub com.skt.m.SMS::get({index})");

        if index != 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "index must be zero").await);
        }

        Ok(ClassInstanceRef::new(None))
    }

    #[method(name = "get", public, static)]
    async fn get_into_message(_jvm: &Jvm, _context: &mut WieJvmContext, index: i32, message: ClassInstanceRef<SMSMessage>) -> JvmResult<bool> {
        tracing::warn!("stub com.skt.m.SMS::get({index}, {message:?})");

        Ok(false)
    }

    #[method(name = "getSMSListener", public, static)]
    async fn get_sms_listener(jvm: &Jvm, _context: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<SMSListener>> {
        jvm.get_static_field("com/skt/m/SMS", "listener", "Lcom/skt/m/SMSListener;").await
    }

    #[method(public, static)]
    async fn send(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        receiver: ClassInstanceRef<String>,
        message: ClassInstanceRef<SMSMessage>,
    ) -> JvmResult<bool> {
        tracing::warn!("stub com.skt.m.SMS::send({receiver:?}, {message:?})");

        if receiver.is_null() || message.is_null() {
            return Err(jvm
                .exception("java/lang/NullPointerException", "receiver and message must not be null")
                .await);
        }

        Ok(false)
    }

    #[method(name = "setSMSListener", public, static)]
    async fn set_sms_listener(jvm: &Jvm, _context: &mut WieJvmContext, listener: ClassInstanceRef<SMSListener>) -> JvmResult<()> {
        if listener.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "listener must not be null").await);
        }

        jvm.put_static_field("com/skt/m/SMS", "listener", "Lcom/skt/m/SMSListener;", listener)
            .await
    }
}
