use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use super::SoundListener;

const FORMAT_TONE: i32 = 1;
const FORMAT_WAV: i32 = 5;
const SOUND_PLAYING: i32 = 0;
const SOUND_STOPPED: i32 = 1;
const SOUND_UNINITIALIZED: i32 = 3;
const MAX_GAIN: i32 = 255;

// class com.nokia.mid.sound.Sound
#[java_class(name = "com/nokia/mid/sound/Sound", public)]
pub struct Sound {
    #[field(public, static, final)]
    FORMAT_TONE: i32,
    #[field(public, static, final)]
    FORMAT_WAV: i32,
    #[field(public, static, final)]
    SOUND_PLAYING: i32,
    #[field(public, static, final)]
    SOUND_STOPPED: i32,
    #[field(public, static, final)]
    SOUND_UNINITIALIZED: i32,
    #[field(private)]
    state: i32,
    #[field(private)]
    gain: i32,
    #[field(private)]
    started: bool,
}

#[java_methods]
impl Sound {
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("com.nokia.mid.sound.Sound::<clinit>()");

        jvm.put_static_field("com/nokia/mid/sound/Sound", "FORMAT_TONE", "I", FORMAT_TONE).await?;
        jvm.put_static_field("com/nokia/mid/sound/Sound", "FORMAT_WAV", "I", FORMAT_WAV).await?;
        jvm.put_static_field("com/nokia/mid/sound/Sound", "SOUND_PLAYING", "I", SOUND_PLAYING)
            .await?;
        jvm.put_static_field("com/nokia/mid/sound/Sound", "SOUND_STOPPED", "I", SOUND_STOPPED)
            .await?;
        jvm.put_static_field("com/nokia/mid/sound/Sound", "SOUND_UNINITIALIZED", "I", SOUND_UNINITIALIZED)
            .await?;

        Ok(())
    }

    #[method(constructor, public)]
    async fn new_data(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        data: ClassInstanceRef<Array<i8>>,
        format: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.nokia.mid.sound.Sound::<init>({this:?}, {data:?}, {format})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        jvm.put_field(&mut this, "com/nokia/mid/sound/Sound", "gain", "I", MAX_GAIN).await?;
        jvm.invoke_special(&this, "com/nokia/mid/sound/Sound", "init", "([BI)V", (data, format))
            .await
    }

    #[method(constructor, public)]
    async fn new_tone(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, frequency: i32, duration: i64) -> JvmResult<()> {
        tracing::debug!("com.nokia.mid.sound.Sound::<init>({this:?}, {frequency}, {duration})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        jvm.put_field(&mut this, "com/nokia/mid/sound/Sound", "gain", "I", MAX_GAIN).await?;
        jvm.invoke_special(&this, "com/nokia/mid/sound/Sound", "init", "(IJ)V", (frequency, duration))
            .await
    }

    #[method(name = "init", public, synchronized)]
    async fn init_data(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        data: ClassInstanceRef<Array<i8>>,
        format: i32,
    ) -> JvmResult<()> {
        tracing::warn!("stub com.nokia.mid.sound.Sound::init({this:?}, {data:?}, {format})");

        jvm.put_field(&mut this, "com/nokia/mid/sound/Sound", "state", "I", SOUND_UNINITIALIZED)
            .await?;
        jvm.put_field(&mut this, "com/nokia/mid/sound/Sound", "started", "Z", false).await?;
        if data.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "Sound data is null").await);
        }
        if !matches!(format, FORMAT_TONE | FORMAT_WAV) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Unknown sound format").await);
        }

        jvm.put_field(&mut this, "com/nokia/mid/sound/Sound", "state", "I", SOUND_STOPPED).await
    }

    #[method(name = "init", public, synchronized)]
    async fn init_tone(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, frequency: i32, duration: i64) -> JvmResult<()> {
        tracing::warn!("stub com.nokia.mid.sound.Sound::init({this:?}, {frequency}, {duration})");

        jvm.put_field(&mut this, "com/nokia/mid/sound/Sound", "state", "I", SOUND_UNINITIALIZED)
            .await?;
        jvm.put_field(&mut this, "com/nokia/mid/sound/Sound", "started", "Z", false).await?;
        if frequency < 0 || duration <= 0 {
            return Err(jvm
                .exception("java/lang/IllegalArgumentException", "Invalid tone frequency or duration")
                .await);
        }

        jvm.put_field(&mut this, "com/nokia/mid/sound/Sound", "state", "I", SOUND_STOPPED).await
    }

    #[method(public, synchronized)]
    async fn play(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, loops: i32) -> JvmResult<()> {
        tracing::warn!("stub com.nokia.mid.sound.Sound::play({this:?}, {loops})");

        let state: i32 = jvm.get_field(&this, "com/nokia/mid/sound/Sound", "state", "I").await?;
        if state == SOUND_UNINITIALIZED {
            return Ok(());
        }
        if loops < 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Negative sound loop count").await);
        }

        jvm.put_field(&mut this, "com/nokia/mid/sound/Sound", "started", "Z", true).await?;
        jvm.put_field(&mut this, "com/nokia/mid/sound/Sound", "state", "I", SOUND_PLAYING).await
    }

    #[method(public, synchronized)]
    async fn stop(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::warn!("stub com.nokia.mid.sound.Sound::stop({this:?})");

        let state: i32 = jvm.get_field(&this, "com/nokia/mid/sound/Sound", "state", "I").await?;
        if state != SOUND_PLAYING {
            return Ok(());
        }

        jvm.put_field(&mut this, "com/nokia/mid/sound/Sound", "state", "I", SOUND_STOPPED).await
    }

    #[method(public, synchronized)]
    async fn release(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::warn!("stub com.nokia.mid.sound.Sound::release({this:?})");

        jvm.put_field(&mut this, "com/nokia/mid/sound/Sound", "started", "Z", false).await?;
        jvm.put_field(&mut this, "com/nokia/mid/sound/Sound", "state", "I", SOUND_UNINITIALIZED)
            .await
    }

    #[method(public, synchronized)]
    async fn resume(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::warn!("stub com.nokia.mid.sound.Sound::resume({this:?})");

        let started: bool = jvm.get_field(&this, "com/nokia/mid/sound/Sound", "started", "Z").await?;
        if !started {
            return Ok(());
        }

        jvm.put_field(&mut this, "com/nokia/mid/sound/Sound", "state", "I", SOUND_PLAYING).await
    }

    #[method(public, synchronized)]
    async fn get_state(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.nokia.mid.sound.Sound::getState({this:?})");

        jvm.get_field(&this, "com/nokia/mid/sound/Sound", "state", "I").await
    }

    #[method(public, synchronized)]
    async fn set_gain(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, gain: i32) -> JvmResult<()> {
        tracing::debug!("com.nokia.mid.sound.Sound::setGain({this:?}, {gain})");

        jvm.put_field(&mut this, "com/nokia/mid/sound/Sound", "gain", "I", gain.clamp(0, MAX_GAIN))
            .await
    }

    #[method(public, synchronized)]
    async fn get_gain(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.nokia.mid.sound.Sound::getGain({this:?})");

        jvm.get_field(&this, "com/nokia/mid/sound/Sound", "gain", "I").await
    }

    #[method(public, static)]
    async fn get_concurrent_sound_count(jvm: &Jvm, _: &mut WieJvmContext, format: i32) -> JvmResult<i32> {
        tracing::debug!("com.nokia.mid.sound.Sound::getConcurrentSoundCount({format})");

        if !matches!(format, FORMAT_TONE | FORMAT_WAV) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Unknown sound format").await);
        }

        Ok(0)
    }

    #[method(public, static)]
    async fn get_supported_formats(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<Array<i32>>> {
        tracing::debug!("com.nokia.mid.sound.Sound::getSupportedFormats()");

        Ok(jvm.instantiate_array("I", 0).await?.into())
    }

    #[method(public)]
    async fn set_sound_listener(
        _: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        listener: ClassInstanceRef<SoundListener>,
    ) -> JvmResult<()> {
        tracing::warn!("stub com.nokia.mid.sound.Sound::setSoundListener({this:?}, {listener:?})");

        Ok(())
    }
}
