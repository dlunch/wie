use jvm::{
    Array, ClassInstanceRef, Jvm, Result,
    runtime::{JavaIoInputStream, JavaLangString},
};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::{io::InputStream, lang::String};

use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::media::{Control, PlayerListener};

// class net.wie.SequencePlayer
#[java_class(name = "net/wie/SequencePlayer", implements("javax/microedition/media/Player"), public)]
pub struct SequencePlayer {
    #[field(private)]
    audioHandle: i32,
    #[field(private)]
    contentType: ClassInstanceRef<String>,
}

#[java_methods]
impl SequencePlayer {
    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        stream: ClassInstanceRef<InputStream>,
        content_type: ClassInstanceRef<String>,
    ) -> Result<()> {
        tracing::debug!("net.wie.SequencePlayer::<init>({this:?}, {stream:?}, {content_type:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;

        let data = JavaIoInputStream::read_until_end(jvm, &stream).await?;
        // A null content type is determined from the data signature.
        let content_type_string = if !content_type.is_null() {
            JavaLangString::to_rust_string(jvm, &content_type).await?
        } else if data.starts_with(b"MMMD") {
            "application/vnd.smaf".into()
        } else if data.starts_with(b"MThd") {
            "audio/midi".into()
        } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WAVE") {
            "audio/x-wav".into()
        } else {
            return Err(jvm.exception("javax/microedition/media/MediaException", "Unknown media type").await);
        };
        let audio_handle = match content_type_string.as_str() {
            "application/vnd.smaf" => context.system().audio().load_smaf(&data),
            "audio/midi" | "audio/mid" | "audio/x-midi" | "audio/x-mid" => context.system().audio().load_midi(&data),
            "audio/x-wav" | "audio/wav" => context.system().audio().load_wav(&data),
            _ => return Err(jvm.exception("javax/microedition/media/MediaException", "Unsupported media type").await),
        };
        let Ok(audio_handle) = audio_handle else {
            return Err(jvm.exception("javax/microedition/media/MediaException", "Invalid media data").await);
        };

        jvm.put_field(&this, "net/wie/SequencePlayer", "audioHandle", "I", audio_handle as i32)
            .await?;
        let content_type: ClassInstanceRef<String> = JavaLangString::from_rust_string(jvm, &content_type_string).await?.into();
        jvm.put_field(&this, "net/wie/SequencePlayer", "contentType", "Ljava/lang/String;", content_type)
            .await?;

        Ok(())
    }

    #[method(public)]
    async fn start(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        Self::start_with_repeat(jvm, context, this, false).await
    }

    #[method(name = "start", public)]
    async fn start_with_repeat(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, repeat: bool) -> Result<()> {
        tracing::debug!("net.wie.SequencePlayer::start({this:?}, {repeat})");

        let audio_handle: i32 = jvm.get_field(&this, "net/wie/SequencePlayer", "audioHandle", "I").await?;

        context.system().audio().play(audio_handle as u32, repeat).unwrap();

        Ok(())
    }

    #[method(public)]
    async fn stop(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::debug!("net.wie.SequencePlayer::stop({this:?})");

        let audio_handle: i32 = jvm.get_field(&this, "net/wie/SequencePlayer", "audioHandle", "I").await?;

        let system = context.system();

        system.audio().stop(audio_handle as u32);

        Ok(())
    }

    #[method(public)]
    async fn close(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::debug!("net.wie.SequencePlayer::close({this:?})");

        let audio_handle: i32 = jvm.get_field(&this, "net/wie/SequencePlayer", "audioHandle", "I").await?;

        let system = context.system();

        system.audio().close(audio_handle as u32).unwrap();

        Ok(())
    }

    #[method(public)]
    async fn realize(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::warn!("stub net.wie.SequencePlayer::realize({this:?})");

        Ok(())
    }

    #[method(public)]
    async fn prefetch(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::warn!("stub net.wie.SequencePlayer::prefetch({this:?})");

        Ok(())
    }

    #[method(public)]
    async fn deallocate(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::warn!("stub net.wie.SequencePlayer::deallocate({this:?})");

        Ok(())
    }

    #[method(public)]
    async fn set_media_time(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, now: i64) -> Result<i64> {
        tracing::warn!("stub net.wie.SequencePlayer::setMediaTime({this:?}, {now})");

        Err(jvm.exception("javax/microedition/media/MediaException", "Seeking is not supported").await)
    }

    #[method(public)]
    async fn get_media_time(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<i64> {
        tracing::warn!("stub net.wie.SequencePlayer::getMediaTime({this:?})");

        Ok(-1)
    }

    #[method(public)]
    async fn get_state(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<i32> {
        tracing::warn!("stub net.wie.SequencePlayer::getState({this:?})");

        Ok(300)
    }

    #[method(public)]
    async fn get_duration(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<i64> {
        tracing::warn!("stub net.wie.SequencePlayer::getDuration({this:?})");

        Ok(-1)
    }

    #[method(public)]
    async fn get_content_type(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<String>> {
        tracing::debug!("net.wie.SequencePlayer::getContentType({this:?})");

        jvm.get_field(&this, "net/wie/SequencePlayer", "contentType", "Ljava/lang/String;").await
    }

    #[method(public)]
    async fn set_loop_count(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, count: i32) -> Result<()> {
        tracing::warn!("stub net.wie.SequencePlayer::setLoopCount({this:?}, {count})");

        if count == 0 || count < -1 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Invalid loop count").await);
        }

        Ok(())
    }

    #[method(public)]
    async fn add_player_listener(
        _jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        listener: ClassInstanceRef<PlayerListener>,
    ) -> Result<()> {
        tracing::warn!("stub net.wie.SequencePlayer::addPlayerListener({this:?}, {listener:?})");

        Ok(())
    }

    #[method(public)]
    async fn remove_player_listener(
        _jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        listener: ClassInstanceRef<PlayerListener>,
    ) -> Result<()> {
        tracing::warn!("stub net.wie.SequencePlayer::removePlayerListener({this:?}, {listener:?})");

        Ok(())
    }

    #[method(public)]
    async fn get_control(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        control_type: ClassInstanceRef<String>,
    ) -> Result<ClassInstanceRef<Control>> {
        tracing::warn!("stub net.wie.SequencePlayer::getControl({this:?}, {control_type:?})");

        if control_type.is_null() {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Control type is null").await);
        }

        Ok(None.into())
    }

    #[method(public)]
    async fn get_controls(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<Array<Control>>> {
        tracing::warn!("stub net.wie.SequencePlayer::getControls({this:?})");

        Ok(jvm.instantiate_array("Ljavax/microedition/media/Control;", 0).await?.into())
    }
}
