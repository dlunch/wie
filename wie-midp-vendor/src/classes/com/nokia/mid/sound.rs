#[allow(clippy::module_inception)]
mod sound;
mod sound_listener;

pub use self::{sound::Sound, sound_listener::SoundListener};
