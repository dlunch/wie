use alloc::{string::ToString, vec::Vec};

use jvm::{
    Array, ClassInstanceRef, Jvm, Result,
    runtime::{JavaIoInputStream, JavaLangString},
};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::{JvmSupport, WieJvmContext};

// class mmpp.media.MediaPlayer
#[java_class(name = "mmpp/media/MediaPlayer", public)]
pub struct MediaPlayer {
    #[field(private)]
    audioHandle: i64,
    #[field(private)]
    playBackLoop: bool,
}

#[java_methods]
impl MediaPlayer {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::debug!("mmpp.media.MediaPlayer::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        jvm.put_field(&this, "mmpp/media/MediaPlayer", "audioHandle", "J", -1i64).await
    }

    #[method(public, synchronized)]
    async fn set_media_location(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        location: ClassInstanceRef<String>,
    ) -> Result<()> {
        tracing::debug!("mmpp.media.MediaPlayer::setMediaLocation({this:?}, {location:?})");

        if location.is_null() {
            return Err(jvm.exception("java/io/IOException", "Missing media location").await);
        }
        let location = JavaLangString::to_rust_string(jvm, &location).await?;
        let Some(stream) = JvmSupport::open_resource(jvm, &location).await? else {
            return Err(jvm.exception("java/io/IOException", &location).await);
        };
        let bytes = JavaIoInputStream::read_until_end(jvm, &stream).await?;
        Self::replace_source(jvm, context, &this, &bytes).await
    }

    #[method(public)]
    async fn set_media_source(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, buffer: ClassInstanceRef<Array<i8>>) -> Result<()> {
        tracing::debug!("mmpp.media.MediaPlayer::setMediaSource({this:?}, {buffer:?})");

        if buffer.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "Missing media source").await);
        }
        let length = jvm.array_length(&buffer).await?;
        jvm.invoke_virtual(&this, "mmpp/media/MediaPlayer", "setMediaSource", "([BII)V", (buffer, 0, length as i32))
            .await
    }

    #[method(name = "setMediaSource", public, synchronized)]
    async fn set_media_source_slice(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        buffer: ClassInstanceRef<Array<i8>>,
        offset: i32,
        length: i32,
    ) -> Result<()> {
        tracing::debug!("mmpp.media.MediaPlayer::setMediaSource({this:?}, {buffer:?}, {offset}, {length})");

        if buffer.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "Missing media source").await);
        }
        let bytes: Vec<i8> = jvm.load_array(&buffer, offset as usize, length as usize).await?;
        let bytes: Vec<u8> = bytes.into_iter().map(|byte| byte as u8).collect();
        Self::replace_source(jvm, context, &this, &bytes).await
    }

    #[method(public)]
    async fn is_play_back_loop(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<bool> {
        tracing::debug!("mmpp.media.MediaPlayer::isPlayBackLoop({this:?})");

        jvm.get_field(&this, "mmpp/media/MediaPlayer", "playBackLoop", "Z").await
    }

    #[method(public)]
    async fn set_play_back_loop(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, val: bool) -> Result<()> {
        tracing::debug!("mmpp.media.MediaPlayer::setPlayBackLoop({this:?}, {val})");

        jvm.put_field(&this, "mmpp/media/MediaPlayer", "playBackLoop", "Z", val).await
    }

    #[method(public)]
    async fn get_volume_level(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<String>> {
        tracing::debug!("mmpp.media.MediaPlayer::getVolumeLevel({this:?})");

        let level = context.system().audio().volume() / 20;
        Ok(JavaLangString::from_rust_string(jvm, &level.to_string()).await?.into())
    }

    #[method(public)]
    async fn set_volume_level(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, volume: ClassInstanceRef<String>) -> Result<()> {
        tracing::debug!("mmpp.media.MediaPlayer::setVolumeLevel({this:?}, {volume:?})");

        if volume.is_null() {
            return Ok(());
        }
        let volume = JavaLangString::to_rust_string(jvm, &volume).await?;
        let Ok(level @ 0..=5) = volume.parse::<u8>() else { return Ok(()) };
        context.system().audio().set_volume(level * 20);
        Ok(())
    }

    #[method(public, synchronized)]
    async fn start(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::debug!("mmpp.media.MediaPlayer::start({this:?})");

        let handle: i64 = jvm.get_field(&this, "mmpp/media/MediaPlayer", "audioHandle", "J").await?;
        if handle < 0 {
            return Ok(());
        }
        let repeat = jvm.get_field(&this, "mmpp/media/MediaPlayer", "playBackLoop", "Z").await?;
        if context.system().audio().play(handle as u32, repeat).is_err() {
            return Err(jvm.exception("java/io/IOException", "Cannot play media source").await);
        }
        Ok(())
    }

    #[method(public, synchronized)]
    async fn stop(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::debug!("mmpp.media.MediaPlayer::stop({this:?})");

        let handle: i64 = jvm.get_field(&this, "mmpp/media/MediaPlayer", "audioHandle", "J").await?;
        if handle >= 0 {
            context.system().audio().stop(handle as u32);
        }
        Ok(())
    }

    #[method(public)]
    async fn pause(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::warn!("stub mmpp.media.MediaPlayer::pause({this:?})");

        Ok(())
    }

    #[method(public)]
    async fn resume(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::warn!("stub mmpp.media.MediaPlayer::resume({this:?})");

        Ok(())
    }

    async fn replace_source(jvm: &Jvm, context: &mut WieJvmContext, this: &ClassInstanceRef<Self>, bytes: &[u8]) -> Result<()> {
        let previous: i64 = jvm.get_field(this, "mmpp/media/MediaPlayer", "audioHandle", "J").await?;
        let Ok(handle) = context.system().audio().load_smaf(bytes) else {
            return Err(jvm.exception("java/io/IOException", "Invalid media source").await);
        };
        if previous >= 0 && context.system().audio().close(previous as u32).is_err() {
            return Err(jvm.exception("java/io/IOException", "Cannot close previous media source").await);
        }
        jvm.put_field(this, "mmpp/media/MediaPlayer", "audioHandle", "J", i64::from(handle)).await
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use alloc::{boxed::Box, sync::Arc, vec::Vec};
    use std::sync::Mutex;

    use jvm::{JavaError, Result as JvmResult, runtime::JavaLangString};
    use test_utils::{TestPlatform, run_jvm_test_with_system};
    use wie_backend::AudioCommand;
    use wie_util::Result;

    #[test]
    fn replaces_playing_source_and_stops_loop() -> Result<()> {
        let commands = Arc::new(Mutex::new(Vec::new()));
        let recorded = commands.clone();
        let platform = TestPlatform::new().with_audio_handler(move |command| recorded.lock().unwrap().push(command));
        run_jvm_test_with_system(
            Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]),
            Box::new(platform),
            move |jvm, _| async move {
                let player = jvm.new_class("mmpp/media/MediaPlayer", "()V", ()).await?;
                let smaf = b"MMMD\0\0\0\x0dSEQU\0\0\0\x03\0\x21\x01\0\0";
                let data = jvm.instantiate_array("B", smaf.len()).await?;
                jvm.store_array(&data, 0, smaf.iter().map(|&byte| byte as i8)).await?;
                let _: () = jvm
                    .invoke_virtual(&player, "mmpp/media/MediaPlayer", "setMediaSource", "([B)V", (data.clone(),))
                    .await?;
                let _: () = jvm.invoke_virtual(&player, "mmpp/media/MediaPlayer", "start", "()V", ()).await?;
                let missing = JavaLangString::from_rust_string(&jvm, "/missing.mmf").await?;
                let result: JvmResult<()> = jvm
                    .invoke_virtual(&player, "mmpp/media/MediaPlayer", "setMediaLocation", "(Ljava/lang/String;)V", (missing,))
                    .await;
                let Err(JavaError::JavaException(exception)) = result else {
                    panic!("expected a missing resource error")
                };
                assert!(jvm.is_instance(&*exception, "java/io/IOException"));
                let _: () = jvm
                    .invoke_virtual(&player, "mmpp/media/MediaPlayer", "setMediaSource", "([B)V", (data,))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(&player, "mmpp/media/MediaPlayer", "setPlayBackLoop", "(Z)V", (true,))
                    .await?;
                let _: () = jvm.invoke_virtual(&player, "mmpp/media/MediaPlayer", "start", "()V", ()).await?;
                let _: () = jvm.invoke_virtual(&player, "mmpp/media/MediaPlayer", "stop", "()V", ()).await?;

                let commands = commands.lock().unwrap();
                let [
                    AudioCommand::Play {
                        handle: first,
                        repeat: false,
                        ..
                    },
                    AudioCommand::Stop { handle: replaced },
                    AudioCommand::Play {
                        handle: second,
                        repeat: true,
                        ..
                    },
                    AudioCommand::Stop { handle: stopped },
                ] = commands.as_slice()
                else {
                    panic!("unexpected playback commands: {commands:?}")
                };
                assert_eq!(first, replaced);
                assert_ne!(first, second);
                assert_eq!(second, stopped);
                Ok(())
            },
        )
    }
}
