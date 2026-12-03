use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// class com.siemens.mp.gsm.SMS
#[java_class(name = "com/siemens/mp/gsm/SMS", public)]
pub struct SMS;

#[java_methods]
impl SMS {
    #[method(name = "send", public, static)]
    async fn send_text(_: &Jvm, _: &mut WieJvmContext, number: ClassInstanceRef<String>, data: ClassInstanceRef<String>) -> JvmResult<i32> {
        tracing::warn!("stub com.siemens.mp.gsm.SMS::send({number:?}, {data:?})");

        Ok(0)
    }

    #[method(name = "send", public, static)]
    async fn send_data(_: &Jvm, _: &mut WieJvmContext, number: ClassInstanceRef<String>, data: ClassInstanceRef<Array<i8>>) -> JvmResult<i32> {
        tracing::warn!("stub com.siemens.mp.gsm.SMS::send({number:?}, {data:?})");

        Ok(0)
    }
}
