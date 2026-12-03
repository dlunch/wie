use jvm::{Jvm, Result as JvmResult};

use wie_backend::AudioSequence;
use wie_jvm_support::WieJvmContext;

pub const NOTE_ON: u8 = 0x90;
pub const NOTE_OFF: u8 = 0x80;
pub const NOTE_VELOCITY: u8 = 100;
pub const PROGRAM_CHANGE: u8 = 0xc0;
pub const SQUARE_LEAD: u8 = 80;

pub async fn replace_playback(jvm: &Jvm, context: &mut WieJvmContext, class: &str, playback: Option<(AudioSequence, bool)>) -> JvmResult<()> {
    // Store handle + 1 so the guest field's zero default represents silence.
    let previous: i64 = jvm.get_static_field(class, "audioHandle", "J").await?;
    let handle = {
        let mut audio = context.system().audio();
        let closed = if previous == 0 { Ok(()) } else { audio.close((previous - 1) as u32) };

        closed.and_then(|()| match playback {
            Some((sequence, repeat)) => {
                let handle = audio.load_sequence(sequence);
                audio.play(handle, repeat)?;
                Ok(i64::from(handle) + 1)
            }
            None => Ok(0),
        })
    };

    match handle {
        Ok(handle) => jvm.put_static_field(class, "audioHandle", "J", handle).await,
        Err(_) => Err(jvm.exception("java/lang/IllegalStateException", "Could not replace playback").await),
    }
}
