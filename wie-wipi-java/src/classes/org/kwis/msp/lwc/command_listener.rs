use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::Object;

use wie_jvm_support::WieJvmContext;

use crate::classes::org::kwis::msp::lwc::Command;

// interface org.kwis.msp.lwc.CommandListener
#[java_class(name = "org/kwis/msp/lwc/CommandListener", public, interface, abstract)]
pub struct CommandListener {
    #[field(public, static, final)]
    FOCUS_CHANGE: i32,
    #[field(public, static, final)]
    SELECT: i32,
}

#[java_methods]
impl CommandListener {
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.CommandListener::<clinit>()");
        jvm.put_static_field("org/kwis/msp/lwc/CommandListener", "FOCUS_CHANGE", "I", 1).await?;
        jvm.put_static_field("org/kwis/msp/lwc/CommandListener", "SELECT", "I", 2).await
    }

    #[method(public)]
    async fn command_action(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        command: ClassInstanceRef<Command>,
        event: i32,
        object: ClassInstanceRef<Object>,
    ) -> JvmResult<()>;
}
