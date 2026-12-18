use jvm::{ClassInstanceRef, Jvm, Result};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class javax.bluetooth.DataElement
#[java_class(name = "javax/bluetooth/DataElement", public)]
pub struct DataElement;

#[java_methods]
impl DataElement {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value_type: i32) -> Result<()> {
        tracing::warn!("stub javax.bluetooth.DataElement::<init>({this:?}, {value_type})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }
}
