use alloc::{boxed::Box, string::String, vec::Vec};

use crate::{audio_sink::AudioSink, canvas::Font, database::DatabaseRepository, screen::Screen, time::Instant};

#[async_trait::async_trait]
pub trait Platform: Send + Sync {
    fn font(&self) -> &Font;
    fn screen(&self) -> &dyn Screen;
    fn now(&self) -> Instant;
    fn database_repository(&self) -> &dyn DatabaseRepository;
    fn filesystem(&self) -> &dyn Filesystem;
    fn audio_sink(&self) -> Box<dyn AudioSink>;
    fn write_stdout(&self, buf: &[u8]);
    fn write_stderr(&self, buf: &[u8]);
    fn exit(&self);
    fn vibrate(&self, duration_ms: u64, intensity: u8);
    /// Called when a task becomes ready outside `Emulator::tick`, so the host ticks again soon.
    /// It must not call `tick` itself.
    fn wake(&self);
    /// Asks the user to edit `initial` as a line of text. `None` means the user cancelled.
    async fn text_input(&self, initial: &str) -> Option<String>;
}

/// Platform filesystem abstraction. Every method is scoped by `pid`;
/// implementations MUST NOT cross pid boundaries.
#[async_trait::async_trait]
pub trait Filesystem: Send + Sync {
    /// Create a directory entry; callers check name collisions and the parent in the merged namespace first.
    async fn create_directory(&self, pid: &str, path: &str) -> bool;

    /// Check whether the path is a directory in this backend, either created explicitly or holding stored entries.
    async fn is_directory(&self, pid: &str, path: &str) -> bool;

    /// Names of the files and directories directly under a directory in this backend; an empty `path` is the root.
    async fn list(&self, pid: &str, path: &str) -> Vec<String>;

    /// Remove a directory entry; callers check that the merged namespace holds nothing under it first.
    async fn remove_directory(&self, pid: &str, path: &str) -> bool;

    /// Remove a persistent file; returns false if missing or removal fails.
    async fn remove(&self, pid: &str, path: &str) -> bool;

    /// Move a persistent file to an unused path in the same PID namespace.
    async fn rename(&self, pid: &str, from: &str, to: &str) -> bool;

    /// Total persistent file bytes owned by `pid`.
    async fn usage(&self, pid: &str) -> u64;

    async fn exists(&self, pid: &str, path: &str) -> bool;

    async fn size(&self, pid: &str, path: &str) -> Option<usize>;

    /// Read up to `count` bytes starting at `offset` into `buf[..count]`.
    ///
    /// - File missing → `None`.
    /// - `offset >= size` (read past EOF) → `Some(0)`.
    /// - Otherwise → `Some(n)` where `0 < n <= count`. Short reads allowed
    ///   at end of file.
    /// - Caller guarantees `buf.len() >= count`. Implementations only write
    ///   to `buf[..n]`.
    async fn read(&self, pid: &str, path: &str, offset: usize, count: usize, buf: &mut [u8]) -> Option<usize>;

    /// Write `data` starting at `offset`.
    ///
    /// - Creates the file (and any missing intermediate directories) if it
    ///   does not yet exist. A zero-length `data` is a valid way to
    ///   materialize an empty file.
    /// - If `offset + data.len() > current_size` the implementation MUST
    ///   automatically extend the file, zero-filling the gap.
    /// - Returns the number of bytes actually written. On success this
    ///   equals `data.len()`.
    /// - On failure (path rejected, disk full, permission denied, etc.)
    ///   MUST return `0` and log via `tracing::warn!` or `tracing::error!`.
    ///   Silent `0` returns are forbidden.
    async fn write(&self, pid: &str, path: &str, offset: usize, data: &[u8]) -> usize;

    /// Truncate the file to exactly `len` bytes. Creates the file if
    /// missing. Returns whether truncation succeeded.
    /// - `len > current_size` → zero-fill extend.
    /// - `len < current_size` → tail bytes dropped.
    async fn truncate(&self, pid: &str, path: &str, len: usize) -> bool;
}
