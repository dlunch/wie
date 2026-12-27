use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// interface com.siemens.mp.lcdui.KeyDispatcher
#[java_class(name = "com/siemens/mp/lcdui/KeyDispatcher", public, interface, abstract)]
pub struct KeyDispatcher;

#[java_methods]
impl KeyDispatcher {
    #[method(public)]
    async fn key_event(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, key: i32) -> JvmResult<bool>;
}
