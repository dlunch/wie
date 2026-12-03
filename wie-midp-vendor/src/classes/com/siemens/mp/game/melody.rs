use alloc::{vec, vec::Vec};

use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::{AudioEventData, AudioSequence, TimedAudioEvent};
use wie_jvm_support::WieJvmContext;

use super::{
    audio::{NOTE_OFF, NOTE_ON, NOTE_VELOCITY, PROGRAM_CHANGE, SQUARE_LEAD, replace_playback},
    melody_composer::{
        NO_TONE, TONE_A4, TONE_C0, TONE_MARK, TONE_REPEAT, TONE_REPEAT_MARK, TONE_REPEV, TONE_REPEV_MARK, TONE_REPON, TONE_REPON_MARK, TONE_STOP,
        TONELENGTH_DOTTED_1_1,
    },
};

const C0_MIDI_NOTE: u8 = 12;
const MILLIS_PER_MINUTE: u64 = 60_000;
const TICKS_PER_WHOLE_NOTE: u64 = 128;

// class com.siemens.mp.game.Melody
#[java_class(name = "com/siemens/mp/game/Melody", public)]
pub struct Melody {
    #[field(private)]
    notes: ClassInstanceRef<Array<i32>>,
    #[field(private)]
    bpm: i32,
    #[field(private, static)]
    audioHandle: i64,
}

#[java_methods]
impl Melody {
    #[method(constructor)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        notes: ClassInstanceRef<Array<i32>>,
        bpm: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.Melody::<init>({this:?}, {notes:?}, {bpm})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        jvm.put_field(&mut this, "com/siemens/mp/game/Melody", "notes", "[I", notes).await?;
        jvm.put_field(&mut this, "com/siemens/mp/game/Melody", "bpm", "I", bpm).await
    }

    #[method(public)]
    async fn play(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.Melody::play({this:?})");

        let notes: ClassInstanceRef<Array<i32>> = jvm.get_field(&this, "com/siemens/mp/game/Melody", "notes", "[I").await?;
        let bpm: i32 = jvm.get_field(&this, "com/siemens/mp/game/Melody", "bpm", "I").await?;
        let notes = jvm.load_array::<i32>(&notes, 0, jvm.array_length(&notes).await?).await?;
        let (sequence, repeat) = Self::render(&notes, bpm as u64);
        let playback = (sequence.duration != 0).then_some((sequence, repeat));
        replace_playback(jvm, context, "com/siemens/mp/game/Melody", playback).await
    }

    #[method(public, static)]
    async fn stop(jvm: &Jvm, context: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.Melody::stop()");

        replace_playback(jvm, context, "com/siemens/mp/game/Melody", None).await
    }
}

impl Melody {
    fn render(notes: &[i32], bpm: u64) -> (AudioSequence, bool) {
        let mut events = Vec::new();
        let mut ticks = 0u64;
        let mut mark = (0, 0);
        let mut repeat = false;

        for &[note, length] in notes.as_chunks::<2>().0 {
            match note {
                TONE_C0..=NO_TONE => {
                    let start = ticks;
                    // A sixty-fourth note occupies two ticks so its dotted form is exact.
                    let note_ticks = if length < TONELENGTH_DOTTED_1_1 {
                        TICKS_PER_WHOLE_NOTE >> length
                    } else {
                        (TICKS_PER_WHOLE_NOTE * 3 / 2) >> (length - TONELENGTH_DOTTED_1_1)
                    };
                    ticks += note_ticks;
                    if note <= TONE_A4 {
                        let pitch = C0_MIDI_NOTE + note as u8;
                        events.push(TimedAudioEvent {
                            time: start,
                            data: AudioEventData::Midi(vec![NOTE_ON, pitch, NOTE_VELOCITY]),
                        });
                        events.push(TimedAudioEvent {
                            time: ticks,
                            data: AudioEventData::Midi(vec![NOTE_OFF, pitch, 0]),
                        });
                    }
                }
                TONE_STOP => break,
                TONE_MARK => mark = (events.len(), ticks),
                TONE_REPEV | TONE_REPEV_MARK => {
                    // shortcut: marked infinite repeats loop the whole sequence until the audio backend supports a loop start.
                    repeat = note == TONE_REPEV || mark.1 != ticks;
                    break;
                }
                TONE_REPEAT | TONE_REPON | TONE_REPEAT_MARK | TONE_REPON_MARK => {
                    let (first_event, first_tick) = if matches!(note, TONE_REPEAT_MARK | TONE_REPON_MARK) {
                        mark
                    } else {
                        (0, 0)
                    };
                    let segment_ticks = ticks - first_tick;
                    let segment_end = events.len();
                    if first_event == segment_end {
                        ticks += segment_ticks * length as u64;
                    } else {
                        for _ in 0..length {
                            let start = events.len();
                            events.extend_from_within(first_event..segment_end);
                            for event in &mut events[start..] {
                                event.time += ticks - first_tick;
                            }
                            ticks += segment_ticks;
                        }
                    }
                    if matches!(note, TONE_REPEAT | TONE_REPEAT_MARK) {
                        break;
                    }
                }
                _ => unreachable!("MelodyComposer validates each tone"),
            }
        }

        let ticks_per_minute = bpm * (TICKS_PER_WHOLE_NOTE / 4);
        let to_millis = |time| time * MILLIS_PER_MINUTE / ticks_per_minute;
        for event in &mut events {
            event.time = to_millis(event.time);
        }
        if !events.is_empty() {
            events.insert(
                0,
                TimedAudioEvent {
                    time: 0,
                    data: AudioEventData::Midi(vec![PROGRAM_CHANGE, SQUARE_LEAD]),
                },
            );
        }
        (
            AudioSequence {
                duration: to_millis(ticks),
                events,
            },
            repeat,
        )
    }
}
