#![no_std]
extern crate alloc;

mod audio_sink;
pub mod canvas;
mod database;
mod executor;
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
    executor::{AsyncCallable, AsyncCallableResult},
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
    fn tick(&mut self) -> Result<()>;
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
    pub enable_gdbserver: bool,
    pub aot: Option<Box<dyn CompiledExecutor>>,
    pub profile: Option<ProfileCallback>,
}

pub fn extract_zip(zip: &[u8]) -> Result<BTreeMap<String, Vec<u8>>> {
    extract_zip_files(zip, |_| true)
}

pub fn extract_zip_files(zip: &[u8], include: impl Fn(&str) -> bool) -> Result<BTreeMap<String, Vec<u8>>> {
    extern crate std; // XXX

    use std::io::{Cursor, Read};
    use zip::ZipArchive;

    let mut archive = ZipArchive::new(Cursor::new(zip)).map_err(|x| WieError::FatalError(format!("Invalid zip archive: {x}")))?;

    let mut files = BTreeMap::new();
    for index in 0..archive.len() {
        let entry = archive
            .by_index_data(index)
            .map_err(|err| WieError::FatalError(format!("Failed to read zip entry {index}: {err}")))?;
        if !entry.is_file() {
            continue;
        }
        let name = entry
            .name()
            .map_err(|err| WieError::FatalError(format!("Failed to read zip entry name {index}: {err}")))?;
        if !include(&name) {
            continue;
        }
        let name = name.into_owned();
        let mut data = Vec::new();
        archive
            .by_index(index)
            .map_err(|err| WieError::FatalError(format!("Failed to read zip entry {index}: {err}")))?
            .read_to_end(&mut data)
            .map_err(|err| WieError::FatalError(format!("Failed to read zip entry {name}: {err}")))?;
        files.insert(name, data);
    }
    Ok(files)
}
