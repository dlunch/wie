use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::midi;
use wie_jvm_support::WieJvmContext;

use crate::siemens_playback::{NOTE_VELOCITY, replace_playback};

const SOUND_MIDI_CHANNEL: u8 = 1;

// class com.siemens.mp.game.Sound
#[java_class(name = "com/siemens/mp/game/Sound", public)]
pub struct Sound {
    #[field(private, static)]
    audioHandle: i64,
}

#[java_methods]
impl Sound {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.Sound::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(public, static)]
    async fn play_tone(jvm: &Jvm, context: &mut WieJvmContext, frequency: i32, duration: i32) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.Sound::playTone({frequency}, {duration})");

        if frequency <= 0 || duration <= 0 {
            return Ok(());
        }
        let sequence = midi::tone(SOUND_MIDI_CHANNEL, midi::SQUARE_LEAD, NOTE_VELOCITY, frequency as u32, duration as u64);
        replace_playback(jvm, context, "com/siemens/mp/game/Sound", Some((sequence, false))).await
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use alloc::{boxed::Box, sync::Arc, vec::Vec};
    use std::sync::Mutex;

    use test_utils::{TestPlatform, run_jvm_test_with_system};
    use wie_backend::{AudioCommand, AudioEventData};
    use wie_util::Result;

    use crate::get_protos;

    #[test]
    fn play_tone_schedules_the_requested_pitch_and_duration() -> Result<()> {
        let commands = Arc::new(Mutex::new(Vec::new()));
        let platform = TestPlatform::new().with_audio_handler({
            let commands = commands.clone();
            move |command| commands.lock().unwrap().push(command)
        });

        run_jvm_test_with_system(Box::new([get_protos().into()]), Box::new(platform), move |jvm, _| async move {
            let _: () = jvm.invoke_static("com/siemens/mp/game/Sound", "playTone", "(II)V", (400, 250)).await?;

            let commands = commands.lock().unwrap();
            let [AudioCommand::Play { sequence, repeat: false, .. }] = &commands[..] else {
                panic!("expected one playback");
            };
            let events: Vec<_> = sequence
                .events
                .iter()
                .filter_map(|event| match &event.data {
                    AudioEventData::Midi(data) => Some((event.time, &data[..])),
                    _ => None,
                })
                .collect();
            assert_eq!(sequence.duration, 250);
            assert_eq!(
                events,
                [
                    (0, &[0xc1, 80][..]),
                    (0, &[0xe1, 25, 75]),
                    (0, &[0x91, 67, 100]),
                    (250, &[0x81, 67, 0]),
                    (250, &[0xe1, 0, 64]),
                ]
            );

            Ok(())
        })
    }
}
