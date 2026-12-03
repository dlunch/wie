use jvm::{ClassInstanceRef, Jvm, Result};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// interface com.siemens.mp.media.control.VolumeControl
#[java_class(
    name = "com/siemens/mp/media/control/VolumeControl",
    implements("com/siemens/mp/media/Control"),
    public,
    interface,
    abstract
)]
pub struct VolumeControl;

#[java_methods]
impl VolumeControl {
    #[method(public)]
    async fn set_level(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, level: i32) -> Result<i32>;
}
