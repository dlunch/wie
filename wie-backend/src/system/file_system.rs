use alloc::{borrow::ToOwned, boxed::Box, format, string::String, sync::Arc, vec::Vec};
use core::cmp::min;

use hashbrown::HashMap;
use spin::Mutex;

use wie_util::{Result, StorageError};

use crate::platform::Platform;

/// Normalize a guest-supplied path so both overlay layers see the same key.
///
/// - Leading `/` are stripped (archive paths often carry them).
/// - `.` segments are dropped.
/// - `..` segments, trailing `/`, backslashes, and empty results all
///   return `None`.
pub fn normalize_guest_path(path: &str) -> Option<String> {
    if path.contains('\\') {
        return None;
    }

    let trimmed = path.trim_start_matches('/');
    if trimmed.is_empty() || trimmed.ends_with('/') {
        return None;
    }

    let mut out = String::new();
    for seg in trimmed.split('/') {
        match seg {
            "" => continue,
            "." => continue,
            ".." => return None,
            normal => {
                if !out.is_empty() {
                    out.push('/');
                }
                out.push_str(normal);
            }
        }
    }

    if out.is_empty() { None } else { Some(out) }
}

/// Unified filesystem view exposed by `System::filesystem()`.
///
/// Wraps the persistent `Platform::filesystem()` backend and an in-memory
/// virtual layer holding archive resources. Writes always hit the platform
/// backend; reads prefer the platform backend and fall back to the virtual
/// layer. Paths are normalized internally so callers pass raw guest paths.
#[derive(Clone)]
pub struct FilesystemOverlay {
    platform: Arc<Box<dyn Platform>>,
    virtual_files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    pid: Arc<str>,
}

impl FilesystemOverlay {
    pub const CAPACITY: u64 = 16 * 1024 * 1024;

    pub fn new(platform: Arc<Box<dyn Platform>>, pid: &str) -> Self {
        Self {
            platform,
            virtual_files: Arc::new(Mutex::new(HashMap::new())),
            pid: Arc::from(pid),
        }
    }

    pub fn add_virtual(&self, path: &str, data: Vec<u8>) {
        let key = normalize_guest_path(path).unwrap_or_else(|| path.trim_start_matches('/').to_owned());
        self.virtual_files.lock().insert(key, data);
    }

    pub fn is_valid_path(&self, path: &str) -> bool {
        normalize_guest_path(path).is_some()
    }

    pub async fn is_directory(&self, path: &str) -> Result<bool> {
        let Some(normalized) = normalize_guest_path(path) else {
            return Ok(false);
        };
        if self
            .virtual_files
            .lock()
            .keys()
            .any(|key| key.strip_prefix(&normalized).is_some_and(|tail| tail.starts_with('/')))
        {
            return Ok(true);
        }
        self.platform.filesystem().is_directory(&self.pid, &normalized).await
    }

    pub async fn create_directory(&self, path: &str) -> Result<bool> {
        let Some(normalized) = normalize_guest_path(path) else {
            return Ok(false);
        };
        self.platform.filesystem().create_directory(&self.pid, &normalized).await
    }

    /// Names directly under a directory, from the archive and the persistent backend alike, in order.
    /// `None` when the path does not name a directory; `/` is the root.
    pub async fn list(&self, path: &str) -> Result<Option<Vec<String>>> {
        let normalized = if path.trim_start_matches('/').is_empty() {
            String::new()
        } else {
            let Some(normalized) = normalize_guest_path(path) else {
                return Ok(None);
            };
            if !self.is_directory(&normalized).await? {
                return Ok(None);
            }
            normalized + "/"
        };
        let mut names = self.platform.filesystem().list(&self.pid, normalized.trim_end_matches('/')).await?;
        names.extend(
            self.virtual_files
                .lock()
                .keys()
                .filter_map(|key| key.strip_prefix(&normalized)?.split('/').next().map(ToOwned::to_owned)),
        );
        names.sort();
        names.dedup();
        Ok(Some(names))
    }

    pub async fn remove_directory(&self, path: &str) -> Result<bool> {
        let Some(normalized) = normalize_guest_path(path) else {
            return Ok(false);
        };
        self.platform.filesystem().remove_directory(&self.pid, &normalized).await
    }

    async fn materialize_virtual(&self, normalized: &str) -> Result<()> {
        let filesystem = self.platform.filesystem();
        if !self.virtual_files.lock().contains_key(normalized) || filesystem.exists(&self.pid, normalized).await? {
            return Ok(());
        }

        let virtual_data = self.virtual_files.lock().get(normalized).cloned();
        let Some(virtual_data) = virtual_data else {
            return Ok(());
        };

        let written = filesystem.write(&self.pid, normalized, 0, &virtual_data).await?;
        if written != virtual_data.len() {
            return Err(StorageError {
                operation: "materialize file".into(),
                name: "ShortWrite".into(),
                message: format!("Wrote {written} of {} bytes", virtual_data.len()),
            }
            .into());
        }

        Ok(())
    }

    pub async fn exists(&self, path: &str) -> Result<bool> {
        let Some(normalized) = normalize_guest_path(path) else {
            return Ok(false);
        };

        if self.platform.filesystem().exists(&self.pid, &normalized).await? {
            return Ok(true);
        }
        Ok(self.virtual_files.lock().contains_key(&normalized))
    }

    /// Removes a file from both layers. The next launch adds a packaged file again.
    pub async fn remove(&self, path: &str) -> Result<bool> {
        let Some(normalized) = normalize_guest_path(path) else {
            return Ok(false);
        };
        let stored = self.platform.filesystem().remove(&self.pid, &normalized).await?;
        let packaged = self.virtual_files.lock().remove(&normalized).is_some();
        Ok(stored || packaged)
    }

    pub async fn rename(&self, from: &str, to: &str) -> Result<bool> {
        let (Some(from), Some(to)) = (normalize_guest_path(from), normalize_guest_path(to)) else {
            return Ok(false);
        };
        // Moving a persistent override would expose the packaged file again at the old name.
        if self.virtual_files.lock().contains_key(&from) {
            return Ok(false);
        }
        self.platform.filesystem().rename(&self.pid, &from, &to).await
    }

    pub async fn usage(&self) -> Result<u64> {
        self.platform.filesystem().usage(&self.pid).await
    }

    pub async fn size(&self, path: &str) -> Result<Option<usize>> {
        let Some(normalized) = normalize_guest_path(path) else {
            return Ok(None);
        };

        if let Some(size) = self.platform.filesystem().size(&self.pid, &normalized).await? {
            return Ok(Some(size));
        }
        Ok(self.virtual_files.lock().get(&normalized).map(|d| d.len()))
    }

    pub async fn read(&self, path: &str, offset: usize, count: usize, buf: &mut [u8]) -> Result<Option<usize>> {
        let Some(normalized) = normalize_guest_path(path) else {
            return Ok(None);
        };

        let plat_fs = self.platform.filesystem();
        if plat_fs.exists(&self.pid, &normalized).await? {
            return plat_fs.read(&self.pid, &normalized, offset, count, buf).await;
        }

        let files = self.virtual_files.lock();
        let Some(data) = files.get(&normalized) else {
            return Ok(None);
        };
        if offset >= data.len() {
            return Ok(Some(0));
        }
        let n = min(count, data.len() - offset);
        buf[..n].copy_from_slice(&data[offset..offset + n]);
        Ok(Some(n))
    }

    pub async fn write(&self, path: &str, offset: usize, data: &[u8]) -> Result<usize> {
        let Some(normalized) = normalize_guest_path(path) else {
            return Ok(0);
        };
        self.materialize_virtual(&normalized).await?;
        self.platform.filesystem().write(&self.pid, &normalized, offset, data).await
    }

    pub async fn truncate(&self, path: &str, len: usize) -> Result<bool> {
        let Some(normalized) = normalize_guest_path(path) else {
            return Ok(false);
        };
        self.materialize_virtual(&normalized).await?;
        self.platform.filesystem().truncate(&self.pid, &normalized, len).await
    }
}

#[cfg(test)]
mod tests {
    use alloc::{
        boxed::Box,
        string::{String, ToString},
        sync::Arc,
        vec,
        vec::Vec,
    };

    use hashbrown::HashMap;
    use spin::Mutex;

    use wie_util::Result;

    use crate::{
        audio_sink::AudioSink,
        canvas::Font,
        database::DatabaseRepository,
        platform::{Filesystem, Platform},
        screen::Screen,
        time::Instant,
    };

    use super::FilesystemOverlay;

    #[derive(Default)]
    struct StubFilesystem {
        files: Mutex<HashMap<(String, String), Vec<u8>>>,
        write_limit: Option<usize>,
        fail_truncate: bool,
    }
    #[async_trait::async_trait]
    impl Filesystem for StubFilesystem {
        async fn create_directory(&self, _pid: &str, _path: &str) -> Result<bool> {
            Ok(false)
        }

        async fn is_directory(&self, _pid: &str, _path: &str) -> Result<bool> {
            Ok(false)
        }

        async fn list(&self, _pid: &str, _path: &str) -> Result<Vec<String>> {
            Ok(Vec::new())
        }

        async fn remove_directory(&self, _pid: &str, _path: &str) -> Result<bool> {
            Ok(false)
        }

        async fn remove(&self, pid: &str, path: &str) -> Result<bool> {
            Ok(self.files.lock().remove(&(pid.to_string(), path.to_string())).is_some())
        }

        async fn rename(&self, pid: &str, from: &str, to: &str) -> Result<bool> {
            let mut files = self.files.lock();
            let Some(data) = files.remove(&(pid.to_string(), from.to_string())) else {
                return Ok(false);
            };
            files.insert((pid.to_string(), to.to_string()), data);
            Ok(true)
        }

        async fn usage(&self, pid: &str) -> Result<u64> {
            Ok(self
                .files
                .lock()
                .iter()
                .filter(|((owner, _), _)| owner == pid)
                .map(|(_, data)| data.len() as u64)
                .sum())
        }

        async fn exists(&self, pid: &str, path: &str) -> Result<bool> {
            Ok(self.files.lock().contains_key(&(pid.to_string(), path.to_string())))
        }

        async fn size(&self, pid: &str, path: &str) -> Result<Option<usize>> {
            Ok(self.files.lock().get(&(pid.to_string(), path.to_string())).map(|v| v.len()))
        }

        async fn read(&self, pid: &str, path: &str, offset: usize, count: usize, buf: &mut [u8]) -> Result<Option<usize>> {
            let files = self.files.lock();
            let Some(data) = files.get(&(pid.to_string(), path.to_string())) else {
                return Ok(None);
            };
            if offset >= data.len() {
                return Ok(Some(0));
            }
            let n = core::cmp::min(count, data.len() - offset);
            buf[..n].copy_from_slice(&data[offset..offset + n]);
            Ok(Some(n))
        }

        async fn write(&self, pid: &str, path: &str, offset: usize, data: &[u8]) -> Result<usize> {
            let write_len = self.write_limit.unwrap_or(data.len()).min(data.len());
            let mut files = self.files.lock();
            let file = files.entry((pid.to_string(), path.to_string())).or_default();
            if file.len() < offset + write_len {
                file.resize(offset + write_len, 0);
            }
            file[offset..offset + write_len].copy_from_slice(&data[..write_len]);
            Ok(write_len)
        }

        async fn truncate(&self, pid: &str, path: &str, len: usize) -> Result<bool> {
            if self.fail_truncate {
                return Ok(false);
            }
            let mut files = self.files.lock();
            let file = files.entry((pid.to_string(), path.to_string())).or_default();
            file.resize(len, 0);
            Ok(true)
        }
    }

    struct StubPlatform {
        fs: StubFilesystem,
    }
    #[async_trait::async_trait]
    impl Platform for StubPlatform {
        fn font(&self) -> &Font {
            unimplemented!()
        }

        fn screen(&self) -> &dyn Screen {
            unimplemented!()
        }

        fn now(&self) -> Instant {
            Instant::from_epoch_millis(0)
        }

        fn database_repository(&self) -> &dyn DatabaseRepository {
            unimplemented!()
        }

        fn filesystem(&self) -> &dyn Filesystem {
            &self.fs
        }

        fn audio_sink(&self) -> Box<dyn AudioSink> {
            unimplemented!()
        }

        fn write_stdout(&self, _buf: &[u8]) {}

        fn write_stderr(&self, _buf: &[u8]) {}

        fn exit(&self) {}

        fn vibrate(&self, _duration_ms: u64, _intensity: u8) {}

        fn wake(&self) {}

        async fn text_input(&self, _initial: &str) -> Option<String> {
            None
        }
    }

    fn setup() -> FilesystemOverlay {
        setup_with_filesystem(StubFilesystem::default())
    }

    fn setup_with_filesystem(fs: StubFilesystem) -> FilesystemOverlay {
        let platform: Arc<Box<dyn Platform>> = Arc::new(Box::new(StubPlatform { fs }));
        FilesystemOverlay::new(platform, "test-pid")
    }

    #[futures_test::test]
    async fn first_persistent_write_materializes_virtual_prefix() -> Result<()> {
        let fs = setup();
        fs.add_virtual("append.dat", vec![0xAA, 0xBB]);

        assert_eq!(fs.write("append.dat", 2, &[0xCC]).await?, 1);

        let mut buf = [0u8; 3];
        assert_eq!(fs.read("append.dat", 0, 3, &mut buf).await?, Some(3));
        assert_eq!(buf, [0xAA, 0xBB, 0xCC]);
        Ok(())
    }

    #[futures_test::test]
    async fn first_persistent_truncate_materializes_virtual_data() -> Result<()> {
        let fs = setup();
        fs.add_virtual("truncate.dat", vec![1, 2, 3, 4]);

        assert!(fs.truncate("truncate.dat", 2).await?);

        let mut buf = [0u8; 2];
        assert_eq!(fs.read("truncate.dat", 0, 2, &mut buf).await?, Some(2));
        assert_eq!(buf, [1, 2]);
        Ok(())
    }

    #[futures_test::test]
    async fn removed_packaged_file_is_gone_with_and_without_a_persistent_override() -> Result<()> {
        let fs = setup();
        fs.add_virtual("packaged.dat", vec![1, 2]);
        fs.add_virtual("overridden.dat", vec![1, 2]);
        fs.write("overridden.dat", 0, &[3]).await?;

        for path in ["packaged.dat", "overridden.dat"] {
            assert!(fs.remove(path).await?);
            assert_eq!(fs.size(path).await?, None);
            assert!(!fs.remove(path).await?);
        }
        Ok(())
    }

    #[futures_test::test]
    async fn persistent_backend_exposes_short_writes_and_failed_truncation() -> Result<()> {
        let short_write_fs = setup_with_filesystem(StubFilesystem {
            write_limit: Some(2),
            ..Default::default()
        });
        assert_eq!(short_write_fs.write("short.dat", 0, &[1, 2, 3, 4]).await?, 2);

        let failed_truncate_fs = setup_with_filesystem(StubFilesystem {
            fail_truncate: true,
            ..Default::default()
        });
        assert_eq!(failed_truncate_fs.write("truncate.dat", 0, &[1, 2, 3, 4]).await?, 4);
        assert!(!failed_truncate_fs.truncate("truncate.dat", 2).await?);
        assert!(!failed_truncate_fs.truncate("truncate.dat", 4).await?);
        assert_eq!(failed_truncate_fs.size("truncate.dat").await?, Some(4));
        Ok(())
    }
}
