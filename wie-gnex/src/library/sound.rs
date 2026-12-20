use alloc::{sync::Arc, vec};

use spin::Mutex;

use wie_backend::{AudioHandle, AudioSequence, TimedAudioEvent, midi};
use wie_util::Result;

use super::Context;

#[derive(Default)]
pub struct Sound {
    channels: Arc<Mutex<[Option<AudioHandle>; 5]>>,
}

pub async fn play_sound(context: &mut Context<'_>, sound: i32) -> Result<()> {
    tracing::debug!("PlaySound({sound})");

    let body = context.vm.media.body(sound)?;
    // Without an explicit channel, a SMAF body selects its own channel.
    let mut channel = 0xff;
    if matches!(body.first(), Some(5 | 6))
        && let Some(c @ 1..=4) = body.get(1).map(|b| b & 0x7f)
    {
        channel = i32::from(c);
    }
    play(context, channel, sound)
}

pub async fn play_sound_ex(context: &mut Context<'_>, channel: i32, sound: i32) -> Result<()> {
    tracing::debug!("PlaySoundEx({channel}, {sound})");

    // An invalid sound fails before the channel's current sound is stopped.
    context.vm.media.body(sound)?;
    play(context, channel, sound)
}

pub async fn stop_sound(context: &mut Context<'_>) -> Result<()> {
    tracing::debug!("StopSound()");

    stop(context, 0xff);
    Ok(())
}

pub async fn stop_sound_ex(context: &mut Context<'_>, channel: i32) -> Result<()> {
    tracing::debug!("StopSoundEx({channel})");

    stop(context, channel);
    Ok(())
}

/// Closes the sound on `channel` (0xff is the default channel) and returns its slot, or `None` for an invalid channel.
fn stop(context: &mut Context<'_>, channel: i32) -> Option<usize> {
    let index = match channel {
        0xff => 0,
        1..=4 => channel as usize,
        _ => return None,
    };
    if let Some(old) = context.library.sound.channels.lock()[index].take() {
        let _ = context.system.audio().close(old);
    }
    Some(index)
}

/// Starts sound media on `channel`, replacing what it played; GNEX scripts get a completion event.
fn play(context: &mut Context<'_>, channel: i32, sound: i32) -> Result<()> {
    let Some(index) = stop(context, channel) else {
        return Ok(());
    };
    let (system, events) = (context.system, context.events);
    let body = context.vm.media.body(sound)?;
    let mut audio = system.audio();
    let Some((&kind, data)) = body.split_first().and_then(|(kind, rest)| Some((kind, rest.get(1..)?))) else {
        return Ok(());
    };
    let handle = match kind {
        0 => {
            let mut sequence = AudioSequence {
                duration: 0,
                events: vec![TimedAudioEvent {
                    time: 0,
                    data: midi::program_change(0, midi::SQUARE_LEAD),
                }],
            };
            for note in data.as_chunks::<2>().0 {
                let end = sequence.duration + u64::from(note[1]) * 3;
                match note[0] {
                    pitch @ 0..=36 => {
                        sequence.events.push(TimedAudioEvent {
                            time: sequence.duration,
                            data: midi::note_on(0, 55 + pitch, 100),
                        });
                        sequence.events.push(TimedAudioEvent {
                            time: end,
                            data: midi::note_off(0, 55 + pitch, 0),
                        });
                    }
                    37 => {}
                    _ => break,
                }
                sequence.duration = end;
            }
            audio.load_sequence(sequence)
        }
        2 | 5 | 6 if data.starts_with(b"MMMD") => {
            let Some(size) = data
                .get(4..8)
                .and_then(|b| <[u8; 4]>::try_from(b).ok())
                .and_then(|b| (u32::from_be_bytes(b) as usize).checked_add(8))
            else {
                return Ok(());
            };
            let Some(payload) = data.get(..size) else { return Ok(()) };
            let Ok(handle) = audio.load_smaf(payload) else { return Ok(()) };
            handle
        }
        4 => {
            let Ok(handle) = audio.load_midi(data) else { return Ok(()) };
            handle
        }
        _ => {
            tracing::warn!("Unsupported SGS sound format {kind}");
            return Ok(());
        }
    };
    let Ok(duration) = audio.play(handle, false) else {
        let _ = audio.close(handle);
        return Ok(());
    };
    context.library.sound.channels.lock()[index] = Some(handle);
    if context.vm.gnex {
        let channels = context.library.sound.channels.clone();
        let events = events.clone();
        let sleep = system.sleep(duration);
        system.spawn(move || async move {
            sleep.await;
            if channels.lock()[index] == Some(handle) {
                events.result(23, index as i32);
            }
            Ok(())
        });
    }
    Ok(())
}
