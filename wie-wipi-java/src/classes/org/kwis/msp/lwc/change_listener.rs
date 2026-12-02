use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::Object;

use wie_jvm_support::WieJvmContext;

use crate::classes::org::kwis::msp::lwc::Component;

// interface org.kwis.msp.lwc.ChangeListener
#[java_class(name = "org/kwis/msp/lwc/ChangeListener", public, interface, abstract)]
pub struct ChangeListener;

#[java_methods]
impl ChangeListener {
    #[method(public)]
    async fn changed(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        component: ClassInstanceRef<Component>,
        object: ClassInstanceRef<Object>,
    ) -> JvmResult<()>;
}
