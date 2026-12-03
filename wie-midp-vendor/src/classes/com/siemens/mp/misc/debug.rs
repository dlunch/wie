use jvm::{Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class com.siemens.mp.misc.Debug
#[java_class(name = "com/siemens/mp/misc/Debug", public)]
pub struct Debug;

#[java_methods]
impl Debug {
    #[method(public, static)]
    async fn breakpoint(_: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::warn!("stub com.siemens.mp.misc.Debug::breakpoint()");

        Ok(())
    }
}
