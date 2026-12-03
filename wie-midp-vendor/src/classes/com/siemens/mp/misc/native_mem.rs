use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class com.siemens.mp.misc.NativeMem
#[java_class(name = "com/siemens/mp/misc/NativeMem", public)]
pub struct NativeMem;

#[java_methods]
impl NativeMem {
    #[method(constructor, protected)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.misc.NativeMem::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }
}
