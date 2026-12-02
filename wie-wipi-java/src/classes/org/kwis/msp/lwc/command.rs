use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::{Object, String};

use wie_jvm_support::WieJvmContext;

// class org.kwis.msp.lwc.Command
#[java_class(name = "org/kwis/msp/lwc/Command", public)]
pub struct Command {
    str: ClassInstanceRef<String>,
    obj: ClassInstanceRef<Object>,
}

#[java_methods]
impl Command {
    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        label: ClassInstanceRef<String>,
        object: ClassInstanceRef<Object>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.Command::<init>({this:?}, {label:?}, {object:?})");
        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/Command", "str", "Ljava/lang/String;", label)
            .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/Command", "obj", "Ljava/lang/Object;", object)
            .await
    }

    #[method(public)]
    async fn get_string(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<String>> {
        tracing::debug!("org.kwis.msp.lwc.Command::getString({this:?})");
        jvm.get_field(&this, "org/kwis/msp/lwc/Command", "str", "Ljava/lang/String;").await
    }
}
