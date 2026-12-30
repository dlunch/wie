#![no_std]
extern crate alloc;

mod audio_sink;
pub mod canvas;
mod database;
mod executor;
pub mod midi;
mod platform;
pub mod render;
mod screen;
mod storage_request;
mod system;
mod task;
mod task_runner;
pub mod text_layout;
mod time;

pub use self::{
    audio_sink::{AudioCommand, AudioEventData, AudioHandle, AudioSequence, AudioSink, TimedAudioEvent},
    canvas::Font,
    database::{Database, DatabaseRepository, RecordId},
    executor::NextTick,
    platform::{Filesystem, Platform},
    screen::Screen,
    storage_request::StorageRequest,
    system::{Event, FilesystemOverlay, KeyCode, System, normalize_guest_path},
    task::YieldFuture,
    task_runner::{DefaultTaskRunner, TaskRunner},
    time::Instant,
};

use alloc::{boxed::Box, collections::BTreeMap, format, string::String, vec::Vec};

use wie_core_arm_aot::CompiledExecutor;
use wie_util::{Result, WieError};

pub trait Emulator {
    fn handle_event(&mut self, event: Event);
    /// After an error or `NextTick::Exited` the app has ended and must not be ticked again.
    fn tick(&mut self) -> Result<NextTick>;
    fn is_preparing(&self) -> bool;
    /// Takes the dump for diagnosing an error that `tick` returned, if the emulator has one.
    fn take_state_dump(&mut self) -> Option<StateDump>;
}

/// A file to diagnose an app from: the state of its guest, or the package it runs from.
pub struct StateDump {
    pub filename: &'static str,
    pub data: Vec<u8>,
}

pub struct ProfileSample {
    /// Leaf-first call stack: [pc, lr, lr_prev, ...].
    pub stack: Vec<u32>,
    pub count: u64,
}

/// Called periodically during execution with a batch of samples that the
/// profiler accumulated since the previous flush. The callback also fires once
/// more when the runtime shuts down to drain anything still in the buffer.
pub type ProfileCallback = Box<dyn FnMut(Vec<ProfileSample>) + Send + Sync>;

pub const DEFAULT_PHONE_NUMBER: &str = "01000000000";

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum J2meKeypad {
    Standard,
    Siemens,
}

#[derive(Default)]
pub struct Options {
    /// `None` reports `DEFAULT_PHONE_NUMBER`.
    pub phone_number: Option<String>,
    pub screen_size: Option<(u32, u32)>,
    pub j2me_encoding: Option<String>,
    pub j2me_keypad: Option<J2meKeypad>,
    pub enable_gdbserver: bool,
    pub aot: Option<Box<dyn CompiledExecutor>>,
    pub profile: Option<ProfileCallback>,
}

pub fn extract_zip(zip: &[u8]) -> Result<BTreeMap<String, Vec<u8>>> {
    extern crate std; // XXX

    use std::io::{Cursor, Read};
    use zip::{ZipArchive, result::ZipError};

    // An OMA DRM content file takes the place of the JAR it encrypts.
    if zip.starts_with(b"odcf") {
        return Err(WieError::DrmProtected);
    }

    // Invalid structure or entry data means the bytes are damaged; other errors are features the reader does not support.
    let archive_error = |message: String, error: ZipError| match error {
        ZipError::Io(_) | ZipError::InvalidArchive(_) => WieError::DamagedArchive(message),
        _ => WieError::FatalError(message),
    };

    let mut archive = ZipArchive::new(Cursor::new(zip)).map_err(|x| archive_error(format!("Invalid zip archive: {x}"), x))?;

    (0..archive.len())
        .filter_map(|x| {
            let mut file = match archive.by_index(x) {
                Ok(file) => file,
                Err(err) => return Some(Err(archive_error(format!("Failed to read zip entry {x}: {err}"), err))),
            };
            if !file.is_file() {
                return None;
            }
            let name = match file.name() {
                Ok(name) => name.into_owned(),
                Err(err) => return Some(Err(WieError::FatalError(format!("Failed to read zip entry name {x}: {err}")))),
            };

            let mut data = Vec::new();
            if let Err(err) = file.read_to_end(&mut data) {
                return Some(Err(WieError::DamagedArchive(format!("Failed to read zip entry {name}: {err}"))));
            }

            Some(Ok((name, data)))
        })
        .collect::<Result<_>>()
}

#[cfg(test)]
mod test {
    extern crate std;

    use alloc::vec::Vec;
    use std::io::{Cursor, Write};

    use zip::{CompressionMethod, ZipWriter, result::ZipResult, write::SimpleFileOptions};

    use wie_util::WieError;

    use super::extract_zip;

    #[test]
    fn damaged_archive_bytes_are_reported_as_damage() -> ZipResult<()> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer.start_file("data.bin", SimpleFileOptions::default().compression_method(CompressionMethod::Stored))?;
        writer.write_all(b"entry data")?;
        let mut archive = writer.finish()?.into_inner();
        let data = archive.windows(b"entry data".len()).position(|window| window == b"entry data").unwrap();
        archive[data] ^= 1;

        assert!(matches!(extract_zip(&archive), Err(WieError::DamagedArchive(_))));
        assert!(matches!(extract_zip(b"not an archive"), Err(WieError::DamagedArchive(_))));

        Ok(())
    }

    #[test]
    fn drm_content_is_reported_as_protected() {
        assert!(matches!(extract_zip(b"odcf\0\0\0\x02"), Err(WieError::DrmProtected)));
    }
}
