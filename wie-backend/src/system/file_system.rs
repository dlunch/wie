use alloc::{borrow::ToOwned, format, string::String, sync::Arc, vec::Vec};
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
pub struct FilesystemOverlay {
    platform: Arc<dyn Platform>,
    virtual_files: Mutex<HashMap<String, Vec<u8>>>,
    pid: String,
}

impl FilesystemOverlay {
    pub const CAPACITY: u64 = 16 * 1024 * 1024;

    pub fn new(platform: Arc<dyn Platform>, pid: &str) -> Self {
        Self {
            platform,
            virtual_files: Mutex::new(HashMap::new()),
            pid: pid.to_owned(),
        }
    }

    pub fn add_virtual(&self, path: &str, data: Vec<u8>) {
        let key = normalize_guest_path(path).unwrap_or_else(|| path.trim_start_matches('/').to_owned());
        self.virtual_files.lock().insert(key, data);
    }

    /// The contents of a file in the virtual layer, whether or not the platform backend overrides it.
    pub fn read_virtual(&self, path: &str) -> Option<Vec<u8>> {
        let key = normalize_guest_path(path).unwrap_or_else(|| path.trim_start_matches('/').to_owned());
        self.virtual_files.lock().get(&key).cloned()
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
