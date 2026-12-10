use alloc::{boxed::Box, collections::BTreeMap, collections::BTreeSet, sync::Arc, vec, vec::Vec};

use bytemuck::{Pod, Zeroable, pod_read_unaligned};
use midly::{Fps, MetaMessage, Smf, Timing, TrackEventKind};
use smaf_player::{SmafEvent, parse_smaf};

use crate::{AudioCommand, AudioEventData, AudioHandle, AudioSequence, AudioSink, TimedAudioEvent, midi};

#[derive(Debug)]
pub enum AudioError {
    InvalidHandle,
    InvalidData,
}

pub struct Audio {
    sink: Box<dyn AudioSink>,
    files: BTreeMap<AudioHandle, Arc<AudioSequence>>,
    playing: BTreeSet<AudioHandle>,
    last_audio_handle: AudioHandle,
    volume: u8,
}

impl Audio {
    pub fn new(sink: Box<dyn AudioSink>) -> Self {
        Self {
            sink,
            files: BTreeMap::new(),
            playing: BTreeSet::new(),
            last_audio_handle: 0,
            volume: 100,
        }
    }

    pub fn load_smaf(&mut self, data: &[u8]) -> Result<AudioHandle, AudioError> {
        Ok(self.load_sequence(convert_smaf_events(parse_smaf(data))))
    }

    pub fn replace_smaf(&mut self, handle: AudioHandle, data: &[u8]) -> Result<(), AudioError> {
        let sequence = self.files.get_mut(&handle).ok_or(AudioError::InvalidHandle)?;
        // An active playback owns its own sequence. The replacement takes effect on the next play.
        *sequence = Arc::new(convert_smaf_events(parse_smaf(data)));

        Ok(())
    }

    pub fn load_midi(&mut self, data: &[u8]) -> Result<AudioHandle, AudioError> {
        let smf = Smf::parse(data).map_err(|_| AudioError::InvalidData)?;

        Ok(self.load_sequence(convert_smf(&smf)?))
    }

    pub fn load_wav(&mut self, data: &[u8]) -> Result<AudioHandle, AudioError> {
        Ok(self.load_sequence(convert_wav(data)?))
    }

    pub fn load_sequence(&mut self, sequence: AudioSequence) -> AudioHandle {
        let audio_handle = self.last_audio_handle;

        self.last_audio_handle += 1;
        self.files.insert(audio_handle, Arc::new(sequence));

        audio_handle
    }

    pub fn play(&mut self, audio_handle: AudioHandle, repeat: bool) -> Result<u64, AudioError> {
        let sequence = self.files.get(&audio_handle).cloned().ok_or(AudioError::InvalidHandle)?;
        let duration = sequence.duration;

        self.stop(audio_handle);
        self.playing.insert(audio_handle);
        self.sink.send(AudioCommand::Play {
            handle: audio_handle,
            sequence,
            repeat,
        });

        Ok(duration)
    }

    pub fn duration(&self, audio_handle: AudioHandle) -> Result<u64, AudioError> {
        self.files
            .get(&audio_handle)
            .map(|sequence| sequence.duration)
            .ok_or(AudioError::InvalidHandle)
    }

    pub fn stop(&mut self, audio_handle: AudioHandle) {
        if self.playing.remove(&audio_handle) {
            self.sink.send(AudioCommand::Stop { handle: audio_handle });
        }
    }

    /// The device volume, 0 (silent) to 100. Every clip plays through it.
    pub fn volume(&self) -> u8 {
        self.volume
    }

    /// Sets the device volume, which applies to the playbacks already playing as well.
    pub fn set_volume(&mut self, volume: u8) {
        let volume = volume.min(100);
        if volume != self.volume {
            self.volume = volume;
            self.sink.send(AudioCommand::Volume { volume });
        }
    }

    pub fn close(&mut self, audio_handle: AudioHandle) -> Result<(), AudioError> {
        self.stop(audio_handle);

        if self.files.remove(&audio_handle).is_none() {
            return Err(AudioError::InvalidHandle);
        }

        Ok(())
    }
}

fn convert_smaf_events(events: Vec<(usize, SmafEvent)>) -> AudioSequence {
    let mut duration = 0;
    let events = events
        .into_iter()
        .filter_map(|(time, event)| {
            let time = time as u64;
            duration = duration.max(time);
            let data = match event {
                SmafEvent::Wave {
                    channel,
                    sampling_rate,
                    data,
                } => {
                    let samples_per_second = u64::from(channel) * u64::from(sampling_rate);
                    if samples_per_second != 0 {
                        let wave_duration = (data.len() as u64 * 1000).div_ceil(samples_per_second);
                        duration = duration.max(time + wave_duration);
                    }
                    AudioEventData::Wave {
                        channels: channel,
                        sampling_rate,
                        samples: data,
                    }
                }
                SmafEvent::MidiNoteOn { channel, note, velocity } => midi::note_on(channel, note, velocity),
                SmafEvent::MidiNoteOff { channel, note, velocity } => midi::note_off(channel, note, velocity),
                SmafEvent::MidiProgramChange { channel, program } => midi::program_change(channel, program),
                SmafEvent::MidiControlChange { channel, control, value } => AudioEventData::Midi(vec![0xb0 | channel, control, value]),
                SmafEvent::MidiPitchBend { channel, value } => midi::pitch_bend(channel, value),
                SmafEvent::MidiSysEx(data) => AudioEventData::Midi(data),
                SmafEvent::End => return None,
            };

            Some(TimedAudioEvent { time, data })
        })
        .collect();

    AudioSequence { duration, events }
}

fn convert_smf(smf: &Smf) -> Result<AudioSequence, AudioError> {
    // A tick lasts `tempo / ticks_per_tempo` microseconds; timecode ticks have a fixed length, so tempo events do not apply to them.
    let (metrical, mut tempo, ticks_per_tempo) = match smf.header.timing {
        Timing::Metrical(ticks_per_beat) => (true, 500_000, u64::from(ticks_per_beat.as_int())),
        Timing::Timecode(fps, subframe) => {
            // 29.97 fps timecode runs at exactly 30000/1001 frames per second.
            let (micros, frames) = match fps {
                Fps::Fps29 => (1_001_000, 30),
                _ => (1_000_000, u64::from(fps.as_int())),
            };
            (false, micros, frames * u64::from(subframe))
        }
    };
    if ticks_per_tempo == 0 {
        return Err(AudioError::InvalidData);
    }

    let mut track_events = smf
        .tracks
        .iter()
        .flat_map(|track| {
            track.iter().scan(0u64, |tick, event| {
                *tick += u64::from(event.delta.as_int());
                Some((*tick, event.kind))
            })
        })
        .collect::<Vec<_>>();
    // Stable sort keeps the track order among simultaneous events, so tempo changes in the first track apply first.
    track_events.sort_by_key(|(tick, _)| *tick);

    let (mut tempo_tick, mut tempo_micros) = (0, 0);
    let mut duration = 0;
    let mut events = Vec::new();
    // A SysEx message may be split into an F0 event and F7 continuation events; it is sent once its final F7 arrives.
    let mut sysex: Option<Vec<u8>> = None;
    for (tick, kind) in track_events {
        let micros = tempo_micros + (tick - tempo_tick) * tempo / ticks_per_tempo;
        duration = micros / 1000;

        let data = match kind {
            TrackEventKind::Meta(MetaMessage::Tempo(new_tempo)) if metrical => {
                (tempo_tick, tempo_micros, tempo) = (tick, micros, u64::from(new_tempo.as_int()));
                continue;
            }
            TrackEventKind::SysEx(data) if data.last() != Some(&0xf7) => {
                sysex = Some([&[0xf0], data].concat());
                continue;
            }
            TrackEventKind::Escape(data) => {
                let Some(mut message) = sysex.take() else {
                    continue;
                };
                message.extend_from_slice(data);
                if data.last() != Some(&0xf7) {
                    sysex = Some(message);
                    continue;
                }
                message
            }
            kind => {
                let Some(event) = kind.as_live_event() else {
                    continue;
                };
                let mut data = Vec::new();
                event.write(&mut data).map_err(|_| AudioError::InvalidData)?;
                data
            }
        };
        events.push(TimedAudioEvent {
            time: duration,
            data: AudioEventData::Midi(data),
        });
    }

    Ok(AudioSequence { duration, events })
}

const WAVE_FORMAT_PCM: u16 = 1;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RiffChunkHeader {
    id: [u8; 4],
    size: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct WaveFormat {
    format_tag: u16,
    channels: u16,
    samples_per_second: u32,
    average_bytes_per_second: u32,
    block_align: u16,
    bits_per_sample: u16,
}

fn convert_wav(data: &[u8]) -> Result<AudioSequence, AudioError> {
    if !data.starts_with(b"RIFF") || data.get(8..12) != Some(b"WAVE") {
        return Err(AudioError::InvalidData);
    }

    let mut format = None;
    let mut samples = None;
    let mut chunks = &data[12..];
    while let Some(header) = chunks.get(..size_of::<RiffChunkHeader>()) {
        let header: RiffChunkHeader = pod_read_unaligned(header);
        let body = &chunks[size_of::<RiffChunkHeader>()..];
        // Truncated files keep the samples that are present.
        let size = (u32::from_le(header.size) as usize).min(body.len());
        match &header.id {
            b"fmt " => {
                format = Some(pod_read_unaligned::<WaveFormat>(
                    body.get(..size_of::<WaveFormat>()).ok_or(AudioError::InvalidData)?,
                ))
            }
            b"data" => samples = Some(&body[..size]),
            _ => {}
        }
        // Chunks are padded to an even size.
        chunks = body.get(size + size % 2..).unwrap_or_default();
    }

    let (Some(format), Some(samples)) = (format, samples) else {
        return Err(AudioError::InvalidData);
    };
    let channels = u8::try_from(u16::from_le(format.channels)).map_err(|_| AudioError::InvalidData)?;
    let sampling_rate = u32::from_le(format.samples_per_second);
    if u16::from_le(format.format_tag) != WAVE_FORMAT_PCM || channels == 0 || sampling_rate == 0 {
        return Err(AudioError::InvalidData);
    }
    let samples: Vec<i16> = match u16::from_le(format.bits_per_sample) {
        8 => samples.iter().map(|&sample| (i16::from(sample) - 128) << 8).collect(),
        16 => samples.as_chunks::<2>().0.iter().map(|&sample| i16::from_le_bytes(sample)).collect(),
        _ => return Err(AudioError::InvalidData),
    };
    let duration = (samples.len() as u64 * 1000).div_ceil(u64::from(channels) * u64::from(sampling_rate));

    Ok(AudioSequence {
        duration,
        events: vec![TimedAudioEvent {
            time: 0,
            data: AudioEventData::Wave {
                channels,
                sampling_rate,
                samples,
            },
        }],
    })
}

#[cfg(test)]
mod tests {
    extern crate std;

    use alloc::{boxed::Box, sync::Arc, vec, vec::Vec};
    use std::sync::Mutex;

    use midly::Smf;
    use smaf_player::SmafEvent;

    use super::{Audio, convert_smaf_events, convert_smf};
    use crate::{AudioCommand, AudioEventData, AudioSequence, AudioSink, TimedAudioEvent};

    struct RecordingSink(Arc<Mutex<Vec<AudioCommand>>>);

    impl AudioSink for RecordingSink {
        fn send(&self, command: AudioCommand) {
            self.0.lock().unwrap().push(command);
        }
    }

    #[test]
    fn converts_smaf_events_to_timed_transport() {
        let sequence = convert_smaf_events(vec![
            (5, SmafEvent::MidiProgramChange { channel: 2, program: 7 }),
            (10, SmafEvent::MidiPitchBend { channel: 3, value: 0x1234 }),
            (15, SmafEvent::End),
        ]);

        assert_eq!(
            sequence,
            AudioSequence {
                duration: 15,
                events: vec![
                    TimedAudioEvent {
                        time: 5,
                        data: AudioEventData::Midi(vec![0xc2, 7]),
                    },
                    TimedAudioEvent {
                        time: 10,
                        data: AudioEventData::Midi(vec![0xe3, 0x34, 0x24]),
                    },
                ],
            }
        );
    }

    #[test]
    fn smaf_duration_includes_the_full_wave_tail() {
        let sequence = convert_smaf_events(vec![
            (
                20,
                SmafEvent::Wave {
                    channel: 2,
                    sampling_rate: 8_000,
                    data: vec![0; 802],
                },
            ),
            (30, SmafEvent::End),
        ]);

        assert_eq!(sequence.duration, 71);
    }

    #[test]
    fn converts_merged_smf_tracks_with_tempo_change_to_milliseconds() {
        #[rustfmt::skip]
        let data = [
            b'M', b'T', b'h', b'd', 0, 0, 0, 6, 0, 1, 0, 2, 0, 96,
            // Tempo track: 500000us per beat, then 250000us per beat from tick 96.
            b'M', b'T', b'r', b'k', 0, 0, 0, 18,
            0, 0xff, 0x51, 3, 0x07, 0xa1, 0x20,
            96, 0xff, 0x51, 3, 0x03, 0xd0, 0x90,
            0, 0xff, 0x2f, 0,
            // Note track with a SysEx message split into a continuation event, then notes using running status.
            b'M', b'T', b'r', b'k', 0, 0, 0, 29,
            0, 0xf0, 3, 0x7e, 0x7f, 0x09,
            0, 0xf7, 2, 0x01, 0xf7,
            0, 0x90, 60, 100,
            96, 60, 0,
            0, 64, 100,
            96, 0x80, 64, 0,
            0, 0xff, 0x2f, 0,
        ];

        let sequence = convert_smf(&Smf::parse(&data).unwrap()).unwrap();

        let midi = |time, data| TimedAudioEvent {
            time,
            data: AudioEventData::Midi(data),
        };
        assert_eq!(
            sequence,
            AudioSequence {
                duration: 750,
                events: vec![
                    midi(0, vec![0xf0, 0x7e, 0x7f, 0x09, 0x01, 0xf7]),
                    midi(0, vec![0x90, 60, 100]),
                    midi(500, vec![0x90, 60, 0]),
                    midi(500, vec![0x90, 64, 100]),
                    midi(750, vec![0x80, 64, 0]),
                ],
            }
        );
    }

    #[test]
    fn replay_stops_previous_playback_before_starting_again() {
        let commands = Arc::new(Mutex::new(Vec::new()));
        let mut audio = Audio::new(Box::new(RecordingSink(commands.clone())));
        let handle = audio.load_smaf(&[]).unwrap();

        audio.play(handle, false).unwrap();
        audio.play(handle, true).unwrap();

        let commands = commands.lock().unwrap();
        let AudioCommand::Play {
            sequence: first_sequence,
            repeat: false,
            ..
        } = &commands[0]
        else {
            panic!("expected initial play command");
        };
        assert_eq!(commands[1], AudioCommand::Stop { handle });
        let AudioCommand::Play {
            sequence: second_sequence,
            repeat: true,
            ..
        } = &commands[2]
        else {
            panic!("expected replay command");
        };
        assert!(Arc::ptr_eq(first_sequence, second_sequence));
    }

    #[test]
    fn close_stops_playback_and_removes_the_handle() {
        let commands = Arc::new(Mutex::new(Vec::new()));
        let mut audio = Audio::new(Box::new(RecordingSink(commands.clone())));
        let handle = audio.load_smaf(&[]).unwrap();

        audio.play(handle, false).unwrap();
        audio.close(handle).unwrap();

        assert_eq!(commands.lock().unwrap()[1], AudioCommand::Stop { handle });
        assert!(audio.play(handle, false).is_err());
    }

    #[test]
    fn volume_changes_are_sent_once_and_clamped() {
        let commands = Arc::new(Mutex::new(Vec::new()));
        let mut audio = Audio::new(Box::new(RecordingSink(commands.clone())));

        audio.set_volume(30);
        audio.set_volume(30);
        audio.set_volume(200);
        assert_eq!(audio.volume(), 100);
        assert_eq!(
            *commands.lock().unwrap(),
            [AudioCommand::Volume { volume: 30 }, AudioCommand::Volume { volume: 100 }]
        );
    }
}
