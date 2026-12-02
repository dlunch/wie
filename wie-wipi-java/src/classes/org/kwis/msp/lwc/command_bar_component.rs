use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::Object;

use wie_jvm_support::WieJvmContext;

use crate::classes::org::kwis::msp::lwc::CommandListener;

// class org.kwis.msp.lwc.CommandBarComponent
#[java_class(name = "org/kwis/msp/lwc/CommandBarComponent", extends = "org/kwis/msp/lwc/Component", public)]
pub struct CommandBarComponent {
    cl: ClassInstanceRef<CommandListener>,
    clObj: ClassInstanceRef<Object>,
}

#[java_methods]
impl CommandBarComponent {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.CommandBarComponent::<init>({this:?})");
        jvm.invoke_special(&this, "org/kwis/msp/lwc/Component", "<init>", "()V", ()).await
    }

    #[method(public)]
    async fn set_command_listener(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        listener: ClassInstanceRef<CommandListener>,
        object: ClassInstanceRef<Object>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.CommandBarComponent::setCommandListener({this:?}, {listener:?}, {object:?})");
        jvm.put_field(
            &mut this,
            "org/kwis/msp/lwc/CommandBarComponent",
            "cl",
            "Lorg/kwis/msp/lwc/CommandListener;",
            listener,
        )
        .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/CommandBarComponent", "clObj", "Ljava/lang/Object;", object)
            .await
    }
}
