use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    num::NonZero,
    sync::{Arc, mpsc::Receiver, mpsc::RecvTimeoutError, mpsc::Sender},
    time::{Duration, Instant},
};

use midir::{MidiOutput, MidiOutputConnection};
use rodio::{Player, buffer::SamplesBuffer, conversions::SampleTypeConverter, mixer::Mixer};
use wie::PcmOutput;
use wie_backend::{AudioCommand, AudioEventData, AudioHandle, AudioSequence, TimedAudioEvent};

pub struct AudioSink {
    tx: Sender<AudioCommand>,
}

impl AudioSink {
    pub fn new(tx: Sender<AudioCommand>) -> Self {
        Self { tx }
    }
}

impl wie_backend::AudioSink for AudioSink {
    fn send(&self, command: AudioCommand) {
        if self.tx.send(command).is_err() {
            tracing::warn!("Audio worker is unavailable");
        }
    }
}

struct Playback {
    sequence: Arc<AudioSequence>,
    repeat: bool,
    started_at: Instant,
    next_event: usize,
    active_notes: BTreeSet<(u8, u8)>,
    used_channels: BTreeSet<u8>,
    // Dropped with the playback, which discards the PCM still queued for a stopped handle.
    pcm_players: Vec<Player>,
}

impl Playback {
    fn new(sequence: Arc<AudioSequence>, repeat: bool) -> Self {
        Self {
            sequence,
            repeat,
            started_at: Instant::now(),
            next_event: 0,
            active_notes: BTreeSet::new(),
            used_channels: BTreeSet::new(),
            pcm_players: Vec::new(),
        }
    }

    fn next_deadline(&self) -> Instant {
        let time = self
            .sequence
            .events
            .get(self.next_event)
            .map_or(self.sequence.duration, |event| event.time);
        self.started_at + Duration::from_millis(time)
    }
}

pub fn run(rx: Receiver<AudioCommand>, midi_device: Option<usize>) {
    let mut midi_out = match (|| {
        let midi_out = MidiOutput::new("wie")?;
        let midi_ports = midi_out.ports();
        let port_index = midi_device
            .filter(|&index| index < midi_ports.len())
            .or_else(|| midi_ports.len().checked_sub(1))
            .ok_or_else(|| anyhow::anyhow!("No MIDI output port"))?;
        let out_port = &midi_ports[port_index];
        let port_name = midi_out.port_name(out_port).unwrap_or_else(|_| "<unknown>".to_string());

        if let Some(requested) = midi_device
            && requested != port_index
        {
            tracing::warn!(requested, fallback = %port_name, "Requested MIDI output index is out of range; using default");
        }

        let connection = midi_out.connect(out_port, "wie")?;
        tracing::info!(port = %port_name, "Using MIDI output");
        Ok::<_, Box<dyn Error>>(connection)
    })() {
        Ok(connection) => Some(connection),
        Err(error) => {
            tracing::warn!(%error, "MIDI output is unavailable");
            None
        }
    };

    let mut pcm_output = PcmOutput::default();
    if let Err(error) = pcm_output.mixer() {
        tracing::warn!(%error, "PCM output is unavailable");
    }
    let mut playbacks: BTreeMap<AudioHandle, Playback> = BTreeMap::new();
    // PCM that a sequence queued before it ran to its end keeps playing.
    let mut pcm_tails: Vec<Player> = Vec::new();
    // The device volume, 0 to 100: it scales the PCM output and the velocity of each MIDI note started.
    let mut volume = 100;

    loop {
        pcm_tails.retain(|player| !player.empty());

        let command = if let Some(deadline) = playbacks.values().map(Playback::next_deadline).min() {
            match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(command) => Some(command),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match rx.recv() {
                Ok(command) => Some(command),
                Err(_) => break,
            }
        };

        if let Some(command) = command {
            match command {
                AudioCommand::Play { handle, sequence, repeat } => {
                    if let Some(mut playback) = playbacks.remove(&handle) {
                        cleanup(&mut midi_out, &mut playback);
                    }
                    playbacks.insert(handle, Playback::new(sequence, repeat));
                }
                AudioCommand::Stop { handle } => {
                    if let Some(mut playback) = playbacks.remove(&handle) {
                        cleanup(&mut midi_out, &mut playback);
                    }
                }
                AudioCommand::Volume { volume: new_volume } => {
                    volume = new_volume;
                    for player in playbacks.values().flat_map(|playback| &playback.pcm_players).chain(&pcm_tails) {
                        player.set_volume(f32::from(volume) / 100.0);
                    }
                }
            }
            continue;
        }

        if pcm_output.close_if_lost() {
            pcm_tails.clear();
            for playback in playbacks.values_mut() {
                playback.pcm_players.clear();
            }
        }

        let now = Instant::now();
        let handles: Vec<AudioHandle> = playbacks.keys().copied().collect();
        for handle in handles {
            let playback = playbacks.get_mut(&handle).unwrap();

            while let Some(event) = playback.sequence.events.get(playback.next_event) {
                if playback.started_at + Duration::from_millis(event.time) > now {
                    break;
                }

                let mixer = match event.data {
                    AudioEventData::Midi(_) => None,
                    AudioEventData::Wave { .. } => pcm_output.mixer().unwrap_or_else(|error| {
                        tracing::warn!(%error, "PCM output is unavailable");
                        None
                    }),
                };
                play_event(
                    &mut midi_out,
                    mixer,
                    volume,
                    event,
                    &mut playback.active_notes,
                    &mut playback.used_channels,
                    &mut playback.pcm_players,
                );
                playback.next_event += 1;
            }

            if playback.next_event == playback.sequence.events.len() && playback.started_at + Duration::from_millis(playback.sequence.duration) <= now
            {
                cleanup(&mut midi_out, playback);

                if playback.repeat && playback.sequence.duration != 0 {
                    playback.started_at = now;
                    playback.next_event = 0;
                    playback.pcm_players.retain(|player| !player.empty());
                } else {
                    pcm_tails.append(&mut playbacks.remove(&handle).unwrap().pcm_players);
                }
            }
        }
    }

    for playback in playbacks.values_mut() {
        cleanup(&mut midi_out, playback);
    }
}

fn play_event(
    midi_out: &mut Option<MidiOutputConnection>,
    mixer: Option<&Mixer>,
    volume: u8,
    event: &TimedAudioEvent,
    active_notes: &mut BTreeSet<(u8, u8)>,
    used_channels: &mut BTreeSet<u8>,
    pcm_players: &mut Vec<Player>,
) {
    match &event.data {
        AudioEventData::Midi(data) => {
            if let Some(status) = data.first().copied()
                && (0x80..0xf0).contains(&status)
            {
                let channel = status & 0x0f;
                used_channels.insert(channel);

                if let Some(note) = data.get(1).copied() {
                    match status & 0xf0 {
                        0x80 => {
                            active_notes.remove(&(channel, note));
                        }
                        0x90 if data.get(2).copied().unwrap_or(0) == 0 => {
                            active_notes.remove(&(channel, note));
                        }
                        0x90 => {
                            active_notes.insert((channel, note));
                        }
                        _ => {}
                    }
                }
            }

            let mut data = data.clone();
            if data.first().is_some_and(|status| status & 0xf0 == 0x90)
                && let Some(velocity) = data.get_mut(2)
                && *velocity != 0
            {
                // A velocity scaled down to 0 would be a note off, so a silent note is not sent at all.
                *velocity = (u32::from(*velocity) * u32::from(volume) / 100) as u8;
                if *velocity == 0 {
                    return;
                }
            }

            if let Some(midi_out) = midi_out
                && let Err(error) = midi_out.send(&data)
            {
                tracing::warn!(%error, "Failed to send MIDI event");
            }
        }
        AudioEventData::Wave {
            channels,
            sampling_rate,
            samples,
        } => {
            let (Some(mixer), Some(channels), Some(sampling_rate)) = (mixer, NonZero::new((*channels).into()), NonZero::new(*sampling_rate)) else {
                return;
            };

            let player = Player::connect_new(mixer);
            player.set_volume(f32::from(volume) / 100.0);
            player.append(SamplesBuffer::new(
                channels,
                sampling_rate,
                SampleTypeConverter::new(samples.iter().copied()).collect::<Vec<_>>(),
            ));
            pcm_players.push(player);
        }
    }
}

fn cleanup(midi_out: &mut Option<MidiOutputConnection>, playback: &mut Playback) {
    let Some(midi_out) = midi_out else {
        playback.active_notes.clear();
        playback.used_channels.clear();
        return;
    };

    for (channel, note) in &playback.active_notes {
        if let Err(error) = midi_out.send(&[0x80 | channel, *note, 0]) {
            tracing::warn!(%error, "Failed to stop MIDI note");
        }
    }
    for channel in &playback.used_channels {
        for control in [64, 120, 123] {
            if let Err(error) = midi_out.send(&[0xb0 | channel, control, 0]) {
                tracing::warn!(%error, "Failed to reset MIDI channel");
            }
        }
    }

    playback.active_notes.clear();
    playback.used_channels.clear();
}

#[cfg(test)]
mod tests {
    use rodio::mixer::mixer;

    use super::*;

    #[test]
    fn dropping_a_playback_discards_only_its_queued_pcm() {
        let (mixer, mut output) = mixer(NonZero::new(1).unwrap(), NonZero::new(1000).unwrap());
        let sequence = Arc::new(AudioSequence {
            duration: 0,
            events: Vec::new(),
        });
        let mut stopped = Playback::new(sequence.clone(), false);
        let mut playing = Playback::new(sequence, false);
        for (playback, sample) in [(&mut stopped, 8192), (&mut playing, 4096)] {
            let event = TimedAudioEvent {
                time: 0,
                data: AudioEventData::Wave {
                    channels: 1,
                    sampling_rate: 1000,
                    samples: vec![sample; 1000],
                },
            };
            play_event(
                &mut None,
                Some(&mixer),
                100,
                &event,
                &mut playback.active_notes,
                &mut playback.used_channels,
                &mut playback.pcm_players,
            );
        }
        let first_sound = output.by_ref().take(100).find(|sample| *sample != 0.0);
        assert_eq!(first_sound, Some(0.375));

        drop(stopped);
        for _ in 0..10 {
            output.next();
        }
        assert_eq!(output.next(), Some(0.125));
    }
}
