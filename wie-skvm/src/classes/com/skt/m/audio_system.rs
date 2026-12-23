use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use crate::classes::com::skt::m::audio_clip::AudioClip;

// The handset defines the range. Apps scale by it, some in steps of a tenth, so it must be at least 10.
const MAX_VOLUME: i32 = 10;

// class com.skt.m.AudioSystem
#[java_class(name = "com/skt/m/AudioSystem", public, final)]
pub struct AudioSystem;

#[java_methods]
impl AudioSystem {
    #[method(public, static)]
    async fn get_audio_clip(jvm: &Jvm, _context: &mut WieJvmContext, name: ClassInstanceRef<String>) -> JvmResult<ClassInstanceRef<AudioClip>> {
        tracing::debug!("com.skt.m.AudioSystem::getAudioClip({name:?})");

        if name.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "format is null").await);
        }
        if JavaLangString::to_rust_string(jvm, &name).await? != "mmf" {
            return Err(jvm.exception("com/skt/m/UnsupportedFormatException", "Unsupported audio format").await);
        }

        let audio_clip = jvm.new_class("net/wie/WieAudioClip", "(Ljava/lang/String;)V", (name,)).await?;

        Ok(audio_clip.into())
    }

    #[method(public, static)]
    async fn get_clip_formats(jvm: &Jvm, _context: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<Array<String>>> {
        tracing::debug!("com.skt.m.AudioSystem::getClipFormats()");

        let formats = jvm.instantiate_array("Ljava/lang/String;", 1).await?;
        let format = JavaLangString::from_rust_string(jvm, "mmf").await?;
        jvm.store_array(&formats, 0, [format]).await?;
        Ok(formats.into())
    }

    #[method(public, static)]
    async fn get_max_volume(jvm: &Jvm, _context: &mut WieJvmContext, format: ClassInstanceRef<String>) -> JvmResult<i32> {
        tracing::debug!("com.skt.m.AudioSystem::getMaxVolume({format:?})");

        if format.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "format is null").await);
        }

        Ok(MAX_VOLUME)
    }

    #[method(public, static)]
    async fn get_volume(jvm: &Jvm, context: &mut WieJvmContext, format: ClassInstanceRef<String>) -> JvmResult<i32> {
        tracing::debug!("com.skt.m.AudioSystem::getVolume({format:?})");

        if format.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "format is null").await);
        }

        Ok(context.system().audio().volume() as i32 * MAX_VOLUME / 100)
    }

    #[method(public, static)]
    async fn set_volume(jvm: &Jvm, context: &mut WieJvmContext, format: ClassInstanceRef<String>, level: i32) -> JvmResult<()> {
        tracing::debug!("com.skt.m.AudioSystem::setVolume({format:?}, {level})");

        if format.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "format is null").await);
        }

        context.system().audio().set_volume((level.clamp(0, MAX_VOLUME) * 100 / MAX_VOLUME) as _);

        Ok(())
    }
}
