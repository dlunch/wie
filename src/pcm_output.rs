use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use rodio::{
    CpalError, CpalErrorKind, DeviceSinkBuilder, DeviceSinkError, DeviceTrait, MixerDeviceSink,
    cpal::{default_host, traits::HostTrait},
    mixer::Mixer,
};

/// The system's default PCM output, which can be opened again after its stream is lost.
#[derive(Default)]
pub struct PcmOutput {
    device: Option<MixerDeviceSink>,
    lost: Arc<AtomicBool>,
    unavailable: bool,
}

impl PcmOutput {
    /// Closes the device if its stream was lost and returns whether it did.
    /// Players connected to a closed device never become empty, so the caller has to drop them.
    pub fn close_if_lost(&mut self) -> bool {
        self.lost.load(Ordering::Relaxed) && self.device.take().is_some()
    }

    /// Returns the mixer of the device, opening the current default device if none is open.
    /// Only the first of consecutive failures is returned as an error; the others return `None`.
    pub fn mixer(&mut self) -> Result<Option<&Mixer>, DeviceSinkError> {
        if self.device.is_none() {
            // The closed stream keeps its own flag, so it cannot mark the new one as lost.
            self.lost = Arc::default();
            match open(self.lost.clone()) {
                Ok(device) => {
                    self.device = Some(device);
                    self.unavailable = false;
                }
                Err(_) if self.unavailable => {}
                Err(error) => {
                    self.unavailable = true;
                    return Err(error);
                }
            }
        }
        Ok(self.device.as_ref().map(MixerDeviceSink::mixer))
    }
}

/// Opens the default device, or else the first other device that opens, as `DeviceSinkBuilder::open_default_sink` does.
fn open(lost: Arc<AtomicBool>) -> Result<MixerDeviceSink, DeviceSinkError> {
    // The callback runs on a thread of the stream, which must not close the stream itself.
    let on_error = move |error: CpalError| {
        if !ends_stream(&error) {
            tracing::debug!("PCM stream reported: {error}");
        } else if !lost.swap(true, Ordering::Relaxed) {
            tracing::warn!("PCM stream was lost: {error}");
        }
    };
    DeviceSinkBuilder::from_default_device()
        .and_then(|builder| builder.with_error_callback(on_error.clone()).open_sink_or_fallback())
        .or_else(|error| {
            default_host()
                .output_devices()
                .into_iter()
                .flatten()
                .filter(|device| device.description().is_ok_and(|x| x.driver().is_some_and(|driver| driver != "null")))
                .find_map(|device| {
                    let builder = DeviceSinkBuilder::from_device(device).ok()?;
                    builder.with_error_callback(on_error.clone()).open_sink_or_fallback().ok()
                })
                .ok_or(error)
        })
}

fn ends_stream(error: &CpalError) -> bool {
    match error.kind() {
        CpalErrorKind::DeviceChanged | CpalErrorKind::RealtimeDenied | CpalErrorKind::Xrun => false,
        // cpal 0.18.2 reports a new default device on Windows with this kind and no message, although Windows moves the
        // stream to that device: https://github.com/RustAudio/cpal/issues/1339
        CpalErrorKind::StreamInvalidated => error.message().is_some(),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_errors_that_end_the_stream_lose_it() {
        assert!(!ends_stream(&CpalErrorKind::Xrun.into()));
        assert!(!ends_stream(&CpalErrorKind::StreamInvalidated.into()));
        assert!(ends_stream(&CpalError::with_message(
            CpalErrorKind::StreamInvalidated,
            "Device sample rate changed"
        )));
        assert!(ends_stream(&CpalErrorKind::DeviceNotAvailable.into()));
    }
}
