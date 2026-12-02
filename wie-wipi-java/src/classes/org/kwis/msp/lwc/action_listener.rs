use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::Object;

use wie_jvm_support::WieJvmContext;

use crate::classes::org::kwis::msp::lwc::Component;

// interface org.kwis.msp.lwc.ActionListener
#[java_class(name = "org/kwis/msp/lwc/ActionListener", public, interface, abstract)]
pub struct ActionListener;

#[java_methods]
impl ActionListener {
    #[method(public)]
    async fn action(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        component: ClassInstanceRef<Component>,
        object: ClassInstanceRef<Object>,
    ) -> JvmResult<()>;
}
