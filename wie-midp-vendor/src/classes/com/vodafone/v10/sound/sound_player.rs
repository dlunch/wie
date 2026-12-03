use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::com::vodafone::v10::sound::SoundTrack;

// class com.vodafone.v10.sound.SoundPlayer
#[java_class(name = "com/vodafone/v10/sound/SoundPlayer", public)]
pub struct SoundPlayer;

#[java_methods]
impl SoundPlayer {
    #[method(constructor, private)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.vodafone.v10.sound.SoundPlayer::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(public, static)]
    async fn get_player(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<Self>> {
        tracing::debug!("com.vodafone.v10.sound.SoundPlayer::getPlayer()");

        Ok(jvm.new_class("com/vodafone/v10/sound/SoundPlayer", "()V", ()).await?.into())
    }

    // Every track plays on its own MIDP player, so a new track is always available.
    #[method(public)]
    async fn get_track(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<SoundTrack>> {
        tracing::debug!("com.vodafone.v10.sound.SoundPlayer::getTrack({this:?})");

        Ok(jvm.new_class("com/vodafone/v10/sound/SoundTrack", "()V", ()).await?.into())
    }
}
