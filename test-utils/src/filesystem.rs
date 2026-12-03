use alloc::{
    borrow::ToOwned,
    boxed::Box,
    format,
    string::{String, ToString},
    vec::Vec,
};
use core::cmp::min;

use hashbrown::{HashMap, HashSet};
use spin::Mutex;

use wie_backend::Filesystem;
use wie_util::{Result, StorageError};

/// In-memory `Filesystem` implementation for tests.
#[derive(Default)]
pub struct MemoryFilesystem {
    files: Mutex<HashMap<(String, String), Vec<u8>>>,
    directories: Mutex<HashSet<(String, String)>>,
}

impl MemoryFilesystem {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl Filesystem for MemoryFilesystem {
    async fn create_directory(&self, pid: &str, path: &str) -> Result<bool> {
        let key = (pid.to_string(), path.to_string());
        let files = self.files.lock();
        Ok(!files.contains_key(&key) && self.directories.lock().insert(key))
    }

    async fn is_directory(&self, pid: &str, path: &str) -> Result<bool> {
        let prefix = format!("{path}/");
        let files = self.files.lock();
        let directories = self.directories.lock();
        Ok(directories.contains(&(pid.to_string(), path.to_string()))
            || files
                .keys()
                .chain(directories.iter())
                .any(|(owner, key)| owner == pid && key.starts_with(&prefix)))
    }

    async fn list(&self, pid: &str, path: &str) -> Result<Vec<String>> {
        let prefix = if path.is_empty() { String::new() } else { format!("{path}/") };
        let files = self.files.lock();
        let directories = self.directories.lock();
        let names: HashSet<&str> = files
            .keys()
            .chain(directories.iter())
            .filter(|(owner, _)| owner == pid)
            .filter_map(|(_, key)| key.strip_prefix(&prefix)?.split('/').next())
            .collect();
        Ok(names.into_iter().map(ToString::to_string).collect())
    }

    async fn remove_directory(&self, pid: &str, path: &str) -> Result<bool> {
        Ok(self.directories.lock().remove(&(pid.to_string(), path.to_string())))
    }

    async fn remove(&self, pid: &str, path: &str) -> Result<bool> {
        Ok(self.files.lock().remove(&(pid.to_string(), path.to_string())).is_some())
    }

    async fn rename(&self, pid: &str, from: &str, to: &str) -> Result<bool> {
        let mut files = self.files.lock();
        if self.directories.lock().contains(&(pid.to_string(), to.to_string())) {
            return Ok(false);
        }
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

        let size_to_read = min(count, data.len() - offset);
        buf[..size_to_read].copy_from_slice(&data[offset..offset + size_to_read]);
        Ok(Some(size_to_read))
    }

    async fn write(&self, pid: &str, path: &str, offset: usize, data: &[u8]) -> Result<usize> {
        let mut files = self.files.lock();
        if self.directories.lock().contains(&(pid.to_string(), path.to_string())) {
            return Err(StorageError {
                operation: "write file".to_owned(),
                name: "IsDirectory".to_owned(),
                message: "Cannot write to a directory".to_owned(),
            }
            .into());
        }
        let file = files.entry((pid.to_string(), path.to_string())).or_default();
        if file.len() < offset + data.len() {
            file.resize(offset + data.len(), 0);
        }
        file[offset..offset + data.len()].copy_from_slice(data);

        Ok(data.len())
    }

    async fn truncate(&self, pid: &str, path: &str, len: usize) -> Result<bool> {
        let mut files = self.files.lock();
        if self.directories.lock().contains(&(pid.to_string(), path.to_string())) {
            return Ok(false);
        }
        let file = files.entry((pid.to_string(), path.to_string())).or_default();
        file.resize(len, 0);
        Ok(true)
    }
}
