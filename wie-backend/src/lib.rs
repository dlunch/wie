#![no_std]
extern crate alloc;

mod audio_sink;
pub mod canvas;
mod database;
mod executor;
pub mod midi;
mod platform;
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
    executor::{AsyncCallable, AsyncCallableResult, NextTick},
    platform::{Filesystem, Platform},
    screen::Screen,
    storage_request::StorageRequest,
    system::{Event, FilesystemOverlay, KeyCode, System, normalize_guest_path},
    task::YieldFuture,
    task_runner::{DefaultTaskRunner, TaskRunner},
    time::{Instant, unix_seconds_to_utc},
};

use alloc::{boxed::Box, collections::BTreeMap, format, string::String, vec::Vec};

use wie_core_arm_aot::CompiledExecutor;
use wie_util::{Result, WieError};

pub trait Emulator {
    fn handle_event(&mut self, event: Event);
    fn tick(&mut self) -> Result<NextTick>;
    fn is_preparing(&self) -> bool;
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

#[derive(Default)]
pub struct Options {
    /// `None` reports `DEFAULT_PHONE_NUMBER`.
    pub phone_number: Option<String>,
    /// Internal mobile identification number when it differs from the dialable number.
    pub mobile_identification_number: Option<String>,
    /// User ID assigned to the application at installation.
    pub user_id: Option<String>,
    pub screen_size: Option<(u32, u32)>,
    pub enable_gdbserver: bool,
    pub aot: Option<Box<dyn CompiledExecutor>>,
    pub profile: Option<ProfileCallback>,
}

pub fn extract_zip(zip: &[u8]) -> Result<BTreeMap<String, Vec<u8>>> {
    extern crate std; // XXX

    use std::io::{Cursor, Read};
    use zip::ZipArchive;

    let mut archive = ZipArchive::new(Cursor::new(zip)).map_err(|x| WieError::FatalError(format!("Invalid zip archive: {x}")))?;

    (0..archive.len())
        .filter_map(|x| {
            let mut file = match archive.by_index(x) {
                Ok(file) => file,
                Err(err) => return Some(Err(WieError::FatalError(format!("Failed to read zip entry {x}: {err}")))),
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
                return Some(Err(WieError::FatalError(format!("Failed to read zip entry {name}: {err}"))));
            }

            Some(Ok((name, data)))
        })
        .collect::<Result<_>>()
}
