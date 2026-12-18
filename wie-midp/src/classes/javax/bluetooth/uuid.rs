use jvm::{ClassInstanceRef, Jvm, Result};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// class javax.bluetooth.UUID
#[java_class(name = "javax/bluetooth/UUID", public)]
pub struct UUID;

#[java_methods]
impl UUID {
    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        uuid_value: ClassInstanceRef<String>,
        short_uuid: bool,
    ) -> Result<()> {
        tracing::warn!("stub javax.bluetooth.UUID::<init>({this:?}, {uuid_value:?}, {short_uuid})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }
}
