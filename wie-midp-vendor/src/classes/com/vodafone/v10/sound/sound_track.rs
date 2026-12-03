use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::media::Player;

use crate::classes::com::vodafone::v10::sound::Sound;

// Track states, which apps compile in. NO_DATA and PLAYING match the values apps compare against;
// READY is assumed to be the value between them.
const NO_DATA: i32 = 0;
const READY: i32 = 1;
const PLAYING: i32 = 2;

// class com.vodafone.v10.sound.SoundTrack
#[java_class(name = "com/vodafone/v10/sound/SoundTrack", public)]
pub struct SoundTrack {
    #[field(private)]
    sound: ClassInstanceRef<Sound>,
    // Null while no sound is set.
    #[field(private)]
    player: ClassInstanceRef<Player>,
}

#[java_methods]
impl SoundTrack {
    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.vodafone.v10.sound.SoundTrack::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    // Vodafone sound data is SMAF, which the MIDP Manager plays.
    #[method(public)]
    async fn set_sound(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, sound: ClassInstanceRef<Sound>) -> JvmResult<()> {
        tracing::debug!("com.vodafone.v10.sound.SoundTrack::setSound({this:?}, {sound:?})");

        if sound.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "sound is null").await);
        }
        let data: ClassInstanceRef<Array<i8>> = jvm.get_field(&sound, "com/vodafone/v10/sound/Sound", "data", "[B").await?;
        let stream = jvm.new_class("java/io/ByteArrayInputStream", "([B)V", (data,)).await?;
        let content_type = JavaLangString::from_rust_string(jvm, "application/vnd.smaf").await?;
        let player: ClassInstanceRef<Player> = jvm
            .invoke_static(
                "javax/microedition/media/Manager",
                "createPlayer",
                "(Ljava/io/InputStream;Ljava/lang/String;)Ljavax/microedition/media/Player;",
                (stream, content_type),
            )
            .await?;

        // A replaced sound releases the playback it held.
        let previous = Self::player(jvm, &this).await?;
        if !previous.is_null() {
            let _: () = jvm
                .invoke_virtual(&previous, "javax/microedition/media/Player", "close", "()V", ())
                .await?;
        }

        jvm.put_field(
            &mut this,
            "com/vodafone/v10/sound/SoundTrack",
            "sound",
            "Lcom/vodafone/v10/sound/Sound;",
            sound,
        )
        .await?;
        jvm.put_field(
            &mut this,
            "com/vodafone/v10/sound/SoundTrack",
            "player",
            "Ljavax/microedition/media/Player;",
            player,
        )
        .await
    }

    #[method(public)]
    async fn get_sound(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Sound>> {
        tracing::debug!("com.vodafone.v10.sound.SoundTrack::getSound({this:?})");

        jvm.get_field(&this, "com/vodafone/v10/sound/SoundTrack", "sound", "Lcom/vodafone/v10/sound/Sound;")
            .await
    }

    #[method(public)]
    async fn remove_sound(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.vodafone.v10.sound.SoundTrack::removeSound({this:?})");

        let player = Self::player(jvm, &this).await?;
        if player.is_null() {
            return Ok(());
        }
        let _: () = jvm.invoke_virtual(&player, "javax/microedition/media/Player", "close", "()V", ()).await?;

        jvm.put_field(
            &mut this,
            "com/vodafone/v10/sound/SoundTrack",
            "sound",
            "Lcom/vodafone/v10/sound/Sound;",
            None,
        )
        .await?;
        jvm.put_field(
            &mut this,
            "com/vodafone/v10/sound/SoundTrack",
            "player",
            "Ljavax/microedition/media/Player;",
            None,
        )
        .await
    }

    // `loop` is 1 to 255 plays, or 0 to repeat until stopped.
    #[method(public)]
    async fn play(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, r#loop: i32) -> JvmResult<()> {
        tracing::debug!("com.vodafone.v10.sound.SoundTrack::play({this:?}, {loop})");

        let player = Self::player(jvm, &this).await?;
        if player.is_null() {
            return Err(jvm.exception("java/lang/IllegalStateException", "No sound is set").await);
        }
        let count = if r#loop == 0 { -1 } else { r#loop };
        let _: () = jvm
            .invoke_virtual(&player, "javax/microedition/media/Player", "setLoopCount", "(I)V", (count,))
            .await?;
        jvm.invoke_virtual(&player, "javax/microedition/media/Player", "start", "()V", ()).await
    }

    #[method(public)]
    async fn stop(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.vodafone.v10.sound.SoundTrack::stop({this:?})");

        let player = Self::player(jvm, &this).await?;
        if player.is_null() {
            return Ok(());
        }
        jvm.invoke_virtual(&player, "javax/microedition/media/Player", "stop", "()V", ()).await
    }

    #[method(public)]
    async fn get_state(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.vodafone.v10.sound.SoundTrack::getState({this:?})");

        let player = Self::player(jvm, &this).await?;
        if player.is_null() {
            return Ok(NO_DATA);
        }
        let state: i32 = jvm
            .invoke_virtual(&player, "javax/microedition/media/Player", "getState", "()I", ())
            .await?;
        let started: i32 = jvm.get_static_field("javax/microedition/media/Player", "STARTED", "I").await?;
        Ok(if state == started { PLAYING } else { READY })
    }

    // MIDP players expose no volume control to apply the level to.
    #[method(public)]
    async fn set_volume(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: i32) -> JvmResult<()> {
        tracing::warn!("stub com.vodafone.v10.sound.SoundTrack::setVolume({this:?}, {value})");

        Ok(())
    }

    async fn player(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Player>> {
        jvm.get_field(this, "com/vodafone/v10/sound/SoundTrack", "player", "Ljavax/microedition/media/Player;")
            .await
    }
}
