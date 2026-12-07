use alloc::vec;

use wie_backend::{AudioHandle, AudioSequence, ScopedTask, System, TimedAudioEvent, midi};
use wie_util::Result;

use super::memory::media;
use crate::{emulator::Events, vm::Vm};

struct Playing {
    audio: AudioHandle,
    _completion: Option<ScopedTask>,
}

#[derive(Default)]
pub struct Sound {
    channels: [Option<Playing>; 5],
}

impl Sound {
    pub fn call(&mut self, name: &str, a: &[i32], vm: &Vm, system: &System, events: &Events) -> Result<()> {
        let explicit = name.ends_with("Ex");
        let play = name.starts_with("Play");
        let mut channel = if explicit { a[0] } else { 0xff };
        let body = if play {
            let body = media(vm, a[usize::from(explicit)])?;
            if !explicit
                && matches!(body.first(), Some(5 | 6))
                && let Some(c @ 1..=4) = body.get(1).map(|b| b & 0x7f)
            {
                channel = i32::from(c);
            }
            body
        } else {
            &[]
        };
        let index = match channel {
            0xff => 0,
            1..=4 => channel as usize,
            _ => return Ok(()),
        };
        let mut audio = system.audio();
        if let Some(old) = self.channels[index].take() {
            let _ = audio.close(old.audio);
        }
        if !play {
            return Ok(());
        }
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
        let completion = if vm.gnex {
            let events = events.clone();
            let sleep = system.sleep(duration);
            Some(system.spawn_scoped(move || async move {
                sleep.await;
                events.result(23, index as i32);
                Ok(())
            }))
        } else {
            None
        };
        self.channels[index] = Some(Playing {
            audio: handle,
            _completion: completion,
        });
        Ok(())
    }
}
