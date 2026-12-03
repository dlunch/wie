use alloc::vec;

use crate::{AudioEventData, AudioSequence, TimedAudioEvent};

pub const SQUARE_LEAD: u8 = 80;

const A4_FREQUENCY: f64 = 440.0;
const A4_NOTE: f64 = 69.0;
const PITCH_BEND_CENTER: u16 = 8192;
const PITCH_BEND_SEMITONES: f64 = 2.0;

pub fn note_on(channel: u8, note: u8, velocity: u8) -> AudioEventData {
    AudioEventData::Midi(vec![0x90 | channel, note, velocity])
}

pub fn note_off(channel: u8, note: u8, velocity: u8) -> AudioEventData {
    AudioEventData::Midi(vec![0x80 | channel, note, velocity])
}

pub fn program_change(channel: u8, program: u8) -> AudioEventData {
    AudioEventData::Midi(vec![0xc0 | channel, program])
}

pub fn pitch_bend(channel: u8, value: u16) -> AudioEventData {
    AudioEventData::Midi(vec![0xe0 | channel, (value & 0x7f) as u8, ((value >> 7) & 0x7f) as u8])
}

/// Schedules a single tone with a positive frequency in Hz and duration in milliseconds.
pub fn tone(channel: u8, program: u8, velocity: u8, frequency: u32, duration: u64) -> AudioSequence {
    // Use the nearest note and the default two-semitone bend range to approximate the frequency.
    let pitch = A4_NOTE + 12.0 * libm::log2(f64::from(frequency) / A4_FREQUENCY);
    let note = libm::round(pitch).clamp(0.0, 127.0);
    let bend = libm::round(f64::from(PITCH_BEND_CENTER) * (1.0 + (pitch - note) / PITCH_BEND_SEMITONES)).clamp(0.0, 16383.0) as u16;
    let note = note as u8;

    AudioSequence {
        duration,
        events: vec![
            TimedAudioEvent {
                time: 0,
                data: program_change(channel, program),
            },
            TimedAudioEvent {
                time: 0,
                data: pitch_bend(channel, bend),
            },
            TimedAudioEvent {
                time: 0,
                data: note_on(channel, note, velocity),
            },
            TimedAudioEvent {
                time: duration,
                data: note_off(channel, note, 0),
            },
            TimedAudioEvent {
                time: duration,
                data: pitch_bend(channel, PITCH_BEND_CENTER),
            },
        ],
    }
}
