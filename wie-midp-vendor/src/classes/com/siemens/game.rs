use alloc::vec;

use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::{lang::Integer, util::Vector};

use wie_backend::{AudioEventData, AudioSequence, TimedAudioEvent};
use wie_jvm_support::WieJvmContext;

#[java_class(name = "com/siemens/mp/game/Light", public)]
pub struct Light;

#[java_methods]
impl Light {
    #[method(public, static)]
    async fn set_light_on(_: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        Ok(())
    }

    #[method(public, static)]
    async fn set_light_off(_: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        Ok(())
    }
}

#[java_class(name = "com/siemens/mp/game/Vibrator", public)]
pub struct Vibrator;

#[java_methods]
impl Vibrator {
    #[method(public, static)]
    async fn trigger_vibrator(_: &Jvm, context: &mut WieJvmContext, duration: i32) -> JvmResult<()> {
        context.system().platform().vibrate(duration.max(0) as u64, 100);
        Ok(())
    }
}

#[java_class(name = "com/siemens/mp/game/Sound", public)]
pub struct Sound;

#[java_methods]
impl Sound {
    #[method(public, static)]
    async fn play_tone(_: &Jvm, context: &mut WieJvmContext, frequency: i32, duration: i32) -> JvmResult<()> {
        if frequency <= 0 || duration <= 0 {
            return Ok(());
        }
        let mut frequency = i64::from(frequency);
        let mut octave = 60;
        while frequency < 262 {
            frequency *= 2;
            octave -= 12;
        }
        while frequency >= 523 {
            frequency = (frequency + 1) / 2;
            octave += 12;
        }
        let semitone = [262_i64, 277, 294, 311, 330, 349, 370, 392, 415, 440, 466, 494, 523]
            .iter()
            .enumerate()
            .min_by_key(|(_, hz)| (*hz - frequency).abs())
            .unwrap()
            .0 as i32;
        let note = octave + semitone;
        let note = note.clamp(0, 127) as u8;
        let duration = duration as u64;
        context.system().audio().play_transient(AudioSequence {
            duration,
            events: vec![note_on(note, 0), note_off(note, duration)],
        });
        Ok(())
    }
}

fn note_on(note: u8, time: u64) -> TimedAudioEvent {
    TimedAudioEvent {
        time,
        data: AudioEventData::Midi(vec![0x90, note, 100]),
    }
}

fn note_off(note: u8, time: u64) -> TimedAudioEvent {
    TimedAudioEvent {
        time,
        data: AudioEventData::Midi(vec![0x80, note, 0]),
    }
}

const COMPOSER: &str = "com/siemens/mp/game/MelodyComposer";
const MELODY: &str = "com/siemens/mp/game/Melody";

#[java_class(name = "com/siemens/mp/game/MelodyComposer", public)]
pub struct MelodyComposer {
    #[field(private)]
    bpm: i32,
    #[field(private)]
    notes: ClassInstanceRef<Vector>,
}

#[java_methods]
impl MelodyComposer {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>) -> JvmResult<()> {
        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        let notes = jvm.new_class("java/util/Vector", "()V", ()).await?;
        jvm.put_field(&mut this, COMPOSER, "notes", "Ljava/util/Vector;", notes).await?;
        jvm.put_field(&mut this, COMPOSER, "bpm", "I", 120_i32).await
    }

    #[method(name = "setBPM", public)]
    async fn set_bpm(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, bpm: i32) -> JvmResult<()> {
        if bpm <= 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "BPM must be positive").await);
        }
        jvm.put_field(&mut this, COMPOSER, "bpm", "I", bpm).await
    }

    #[method(public)]
    async fn append_note(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, note: i32, length: i32) -> JvmResult<()> {
        if !(0..=255).contains(&note) || !(0..=15).contains(&length) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Invalid melody note").await);
        }
        let notes: ClassInstanceRef<Vector> = jvm.get_field(&this, COMPOSER, "notes", "Ljava/util/Vector;").await?;
        let value = jvm.new_class("java/lang/Integer", "(I)V", ((note << 8) | length,)).await?;
        jvm.invoke_virtual(&notes, "java/util/Vector", "addElement", "(Ljava/lang/Object;)V", (value,))
            .await
    }

    #[method(public)]
    async fn get_melody(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Melody>> {
        let notes: ClassInstanceRef<Vector> = jvm.get_field(&this, COMPOSER, "notes", "Ljava/util/Vector;").await?;
        let bpm: i32 = jvm.get_field(&this, COMPOSER, "bpm", "I").await?;
        let count: i32 = jvm.invoke_virtual(&notes, "java/util/Vector", "size", "()I", ()).await?;
        let mut events = alloc::vec::Vec::new();
        let mut time = 0;
        for index in 0..count {
            let value: ClassInstanceRef<Integer> = jvm
                .invoke_virtual(&notes, "java/util/Vector", "elementAt", "(I)Ljava/lang/Object;", (index,))
                .await?;
            let packed: i32 = jvm.invoke_virtual(&value, "java/lang/Integer", "intValue", "()I", ()).await?;
            let note = (packed >> 8) as u8;
            let length = packed & 0xff;
            let duration = (480_000 / u64::from(bpm as u32) / (1 << length)).max(1);
            if note <= 127 {
                events.push(note_on(note, time));
                events.push(note_off(note, time + duration));
            }
            time += duration;
        }
        let handle = context.system().audio().load_sequence(AudioSequence { duration: time, events });
        Ok(jvm.new_class(MELODY, "(I)V", (handle as i32,)).await?.into())
    }
}

#[java_class(name = "com/siemens/mp/game/Melody", public)]
pub struct Melody {
    #[field(private, static)]
    playingHandle: i32,
    #[field(private)]
    handle: i32,
}

#[java_methods]
impl Melody {
    #[method(static_initializer)]
    async fn init_class(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        jvm.put_static_field(MELODY, "playingHandle", "I", -1_i32).await
    }

    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, handle: i32) -> JvmResult<()> {
        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        jvm.put_field(&mut this, MELODY, "handle", "I", handle).await
    }

    #[method(public)]
    async fn play(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        Self::stop(jvm, context).await?;
        let handle: i32 = jvm.get_field(&this, MELODY, "handle", "I").await?;
        let played = context.system().audio().play(handle as u32, false);
        if played.is_err() {
            return Err(jvm.exception("java/lang/IllegalStateException", "Melody is unavailable").await);
        }
        jvm.put_static_field(MELODY, "playingHandle", "I", handle).await
    }

    #[method(public, static)]
    async fn stop(jvm: &Jvm, context: &mut WieJvmContext) -> JvmResult<()> {
        let handle: i32 = jvm.get_static_field(MELODY, "playingHandle", "I").await?;
        if handle >= 0 {
            context.system().audio().stop(handle as u32);
            jvm.put_static_field(MELODY, "playingHandle", "I", -1_i32).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use alloc::{boxed::Box, sync::Arc, vec::Vec};
    use std::sync::Mutex;

    use test_utils::{TestPlatform, run_jvm_test_with_system};
    use wie_backend::AudioCommand;

    use super::*;

    #[test]
    fn static_melody_stop_stops_the_active_playback() {
        let audio = Arc::new(Mutex::new(Vec::new()));
        let platform = TestPlatform::new().with_audio_handler({
            let audio = audio.clone();
            move |event| audio.lock().unwrap().push(event)
        });
        run_jvm_test_with_system(
            Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]),
            Box::new(platform),
            move |jvm, _| async move {
                let composer = jvm.new_class(COMPOSER, "()V", ()).await?;
                jvm.invoke_virtual::<_, ()>(&composer, COMPOSER, "appendNote", "(II)V", (60, 3)).await?;
                let melody: ClassInstanceRef<Melody> = jvm
                    .invoke_virtual(&composer, COMPOSER, "getMelody", "()Lcom/siemens/mp/game/Melody;", ())
                    .await?;
                jvm.invoke_virtual::<_, ()>(&melody, MELODY, "play", "()V", ()).await?;
                jvm.invoke_static::<_, ()>(MELODY, "stop", "()V", ()).await?;
                let events = audio.lock().unwrap();
                let [AudioCommand::Play { handle: playing, .. }, AudioCommand::Stop { handle: stopped }] = events.as_slice() else {
                    panic!("Expected one play and one stop command");
                };
                assert_eq!(playing, stopped);
                Ok(())
            },
        )
        .unwrap();
    }
}
