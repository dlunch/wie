use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use super::Sound;

// interface com.nokia.mid.sound.SoundListener
#[java_class(name = "com/nokia/mid/sound/SoundListener", public, interface, abstract)]
pub struct SoundListener;

#[java_methods]
impl SoundListener {
    #[method(public)]
    async fn sound_state_changed(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        sound: ClassInstanceRef<Sound>,
        event: i32,
    ) -> JvmResult<()>;
}
