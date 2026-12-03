use std::{
    fs::{self, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
};

use wie_backend::Filesystem;

/// Persistent filesystem backed by `std::fs` under `<base>/<pid>/fs/<path>`.
/// Any I/O error or rejected path returns the trait's failure value.
pub struct CliFilesystem {
    base_path: PathBuf,
}

impl CliFilesystem {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            base_path: data_dir.to_owned(),
        }
    }

    fn path_for(&self, pid: &str, path: &str) -> Option<PathBuf> {
        let sanitized_pid: String = pid.chars().filter(|c| !matches!(c, '/' | '\\' | '\0')).collect();
        if sanitized_pid.is_empty() || sanitized_pid == "." || sanitized_pid == ".." {
            tracing::error!(pid, path, "rejected: invalid pid");
            return None;
        }

        let mut normalized = PathBuf::new();
        for component in Path::new(path).components() {
            match component {
                Component::Normal(c) => normalized.push(c),
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    tracing::error!(pid, path, "path traversal attempt rejected");
                    return None;
                }
            }
        }

        if normalized.as_os_str().is_empty() {
            tracing::error!(pid, path, "rejected: empty normalized path");
            return None;
        }

        Some(self.base_path.join(&sanitized_pid).join("fs").join(normalized))
    }

    pub fn root(&self, pid: &str) -> Option<PathBuf> {
        Some(self.path_for(pid, "_")?.parent().unwrap().to_owned())
    }
}

#[async_trait::async_trait]
impl Filesystem for CliFilesystem {
    async fn create_directory(&self, pid: &str, path: &str) -> bool {
        let Some(path) = self.path_for(pid, path) else {
            return false;
        };
        // The overlay may have resolved the parent from the archive.
        if let Some(parent) = path.parent()
            && let Err(error) = fs::create_dir_all(parent)
        {
            tracing::warn!(?path, %error, "Failed to create parent directory");
            return false;
        }
        match fs::create_dir(&path) {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!(?path, %error, "Failed to create directory");
                false
            }
        }
    }

    async fn is_directory(&self, pid: &str, path: &str) -> bool {
        self.path_for(pid, path).is_some_and(|path| path.is_dir())
    }

    async fn list(&self, pid: &str, path: &str) -> Vec<String> {
        let directory = if path.is_empty() { self.root(pid) } else { self.path_for(pid, path) };
        let Some(entries) = directory.and_then(|directory| fs::read_dir(directory).ok()) else {
            return Vec::new();
        };
        entries.filter_map(|entry| entry.ok()?.file_name().into_string().ok()).collect()
    }

    async fn remove_directory(&self, pid: &str, path: &str) -> bool {
        let Some(path) = self.path_for(pid, path) else {
            return false;
        };
        match fs::remove_dir(&path) {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!(?path, %error, "Failed to remove directory");
                false
            }
        }
    }

    async fn remove(&self, pid: &str, path: &str) -> bool {
        let Some(path) = self.path_for(pid, path) else {
            return false;
        };
        match fs::remove_file(&path) {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!(?path, %error, "Failed to remove file");
                false
            }
        }
    }

    async fn rename(&self, pid: &str, from: &str, to: &str) -> bool {
        let (Some(from), Some(to)) = (self.path_for(pid, from), self.path_for(pid, to)) else {
            return false;
        };
        if !from.is_file() {
            return false;
        }
        if let Some(parent) = to.parent()
            && let Err(error) = fs::create_dir_all(parent)
        {
            tracing::warn!(?to, %error, "Failed to create destination directory");
            return false;
        }
        match fs::rename(&from, &to) {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!(?from, ?to, %error, "Failed to rename file");
                false
            }
        }
    }

    async fn usage(&self, pid: &str) -> u64 {
        let Some(root) = self.root(pid) else {
            return 0;
        };
        let mut pending = vec![root];
        let mut usage = 0;
        while let Some(path) = pending.pop() {
            let Ok(entries) = fs::read_dir(path) else {
                continue;
            };
            for entry in entries.flatten() {
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                if kind.is_dir() {
                    pending.push(entry.path());
                } else if kind.is_file() {
                    usage += entry.metadata().map(|metadata| metadata.len()).unwrap_or(0);
                }
            }
        }
        usage
    }

    async fn exists(&self, pid: &str, path: &str) -> bool {
        let Some(disk_path) = self.path_for(pid, path) else {
            return false;
        };

        match disk_path.metadata() {
            Ok(md) => md.is_file(),
            Err(_) => false,
        }
    }

    async fn size(&self, pid: &str, path: &str) -> Option<usize> {
        let disk_path = self.path_for(pid, path)?;
        let md = disk_path.metadata().ok()?;
        if !md.is_file() {
            return None;
        }
        Some(md.len() as usize)
    }

    async fn read(&self, pid: &str, path: &str, offset: usize, count: usize, buf: &mut [u8]) -> Option<usize> {
        let disk_path = self.path_for(pid, path)?;

        let mut file = match OpenOptions::new().read(true).open(&disk_path) {
            Ok(f) => f,
            Err(err) => {
                if err.kind() == std::io::ErrorKind::NotFound {
                    return None;
                }
                tracing::warn!(pid, path, error = %err, "read: open failed");
                return None;
            }
        };

        let size = file.metadata().map(|m| m.len() as usize).unwrap_or(0);
        if offset >= size {
            return Some(0);
        }

        if let Err(err) = file.seek(SeekFrom::Start(offset as u64)) {
            tracing::warn!(pid, path, error = %err, "read: seek failed");
            return Some(0);
        }

        let to_read = core::cmp::min(count, size - offset);
        let slice = &mut buf[..to_read];
        // read_exact so short reads surface to the caller only at EOF, not
        // on signal interruption.
        match file.read_exact(slice) {
            Ok(()) => Some(to_read),
            Err(err) => {
                tracing::warn!(pid, path, error = %err, "read: IO error");
                Some(0)
            }
        }
    }

    async fn write(&self, pid: &str, path: &str, offset: usize, data: &[u8]) -> usize {
        let Some(disk_path) = self.path_for(pid, path) else {
            return 0;
        };

        if let Some(parent) = disk_path.parent()
            && let Err(err) = fs::create_dir_all(parent)
        {
            tracing::warn!(pid, path, error = %err, "write: create parent dir failed");
            return 0;
        }

        let mut file = match OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&disk_path) {
            Ok(f) => f,
            Err(err) => {
                tracing::warn!(pid, path, error = %err, "write: open failed");
                return 0;
            }
        };

        let current_size = file.metadata().map(|m| m.len() as usize).unwrap_or(0);

        if offset > current_size {
            // OS sparse extend avoids host allocation for the gap; POSIX
            // ftruncate and Windows SetEndOfFile both zero-fill the
            // newly-created region.
            if let Err(err) = file.set_len(offset as u64) {
                tracing::warn!(pid, path, error = %err, "write: set_len extend failed");
                return 0;
            }
        }

        if let Err(err) = file.seek(SeekFrom::Start(offset as u64)) {
            tracing::warn!(pid, path, error = %err, "write: seek failed");
            return 0;
        }

        match file.write_all(data) {
            Ok(()) => data.len(),
            Err(err) => {
                tracing::warn!(pid, path, error = %err, "write: write_all failed");
                0
            }
        }
    }

    async fn truncate(&self, pid: &str, path: &str, len: usize) -> bool {
        let Some(disk_path) = self.path_for(pid, path) else {
            return false;
        };

        if let Some(parent) = disk_path.parent()
            && let Err(err) = fs::create_dir_all(parent)
        {
            tracing::warn!(pid, path, error = %err, "truncate: create parent dir failed");
            return false;
        }

        let file = match OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&disk_path) {
            Ok(f) => f,
            Err(err) => {
                tracing::warn!(pid, path, error = %err, "truncate: open failed");
                return false;
            }
        };

        if let Err(err) = file.set_len(len as u64) {
            tracing::warn!(pid, path, error = %err, "truncate: set_len failed");
            return false;
        }
        true
    }
}
