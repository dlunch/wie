use std::{
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
};

use wie_backend::Filesystem;
use wie_util::{Result, StorageError, WieError};

/// Persistent filesystem backed by `std::fs` under `<base>/<pid>/fs/<path>`.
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

pub fn storage_error(operation: &str, error: io::Error) -> WieError {
    StorageError {
        operation: operation.into(),
        name: format!("{:?}", error.kind()),
        message: error.to_string(),
    }
    .into()
}

fn existing<T>(result: io::Result<T>, operation: &str) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(storage_error(operation, error)),
    }
}

#[async_trait::async_trait]
impl Filesystem for CliFilesystem {
    async fn create_directory(&self, pid: &str, path: &str) -> Result<bool> {
        let Some(path) = self.path_for(pid, path) else {
            return Ok(false);
        };
        // The overlay may have resolved the parent from the archive.
        fs::create_dir_all(path.parent().unwrap()).map_err(|error| storage_error("create parent directory", error))?;
        match fs::create_dir(path) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(false),
            Err(error) => Err(storage_error("create directory", error)),
        }
    }

    async fn is_directory(&self, pid: &str, path: &str) -> Result<bool> {
        let Some(path) = self.path_for(pid, path) else {
            return Ok(false);
        };
        Ok(existing(path.metadata(), "inspect directory")?.is_some_and(|metadata| metadata.is_dir()))
    }

    async fn list(&self, pid: &str, path: &str) -> Result<Vec<String>> {
        let directory = if path.is_empty() { self.root(pid) } else { self.path_for(pid, path) };
        let Some(directory) = directory else {
            return Ok(Vec::new());
        };
        let Some(entries) = existing(fs::read_dir(directory), "list directory")? else {
            return Ok(Vec::new());
        };
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| storage_error("list directory", error))?;
            if let Ok(name) = entry.file_name().into_string() {
                names.push(name);
            }
        }
        Ok(names)
    }

    async fn remove_directory(&self, pid: &str, path: &str) -> Result<bool> {
        let Some(path) = self.path_for(pid, path) else {
            return Ok(false);
        };
        match fs::remove_dir(path) {
            Ok(()) => Ok(true),
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::NotFound | ErrorKind::DirectoryNotEmpty | ErrorKind::NotADirectory
                ) =>
            {
                Ok(false)
            }
            Err(error) => Err(storage_error("remove directory", error)),
        }
    }

    async fn remove(&self, pid: &str, path: &str) -> Result<bool> {
        let Some(path) = self.path_for(pid, path) else {
            return Ok(false);
        };
        Ok(existing(fs::remove_file(path), "remove file")?.is_some())
    }

    async fn rename(&self, pid: &str, from: &str, to: &str) -> Result<bool> {
        let (Some(from), Some(to)) = (self.path_for(pid, from), self.path_for(pid, to)) else {
            return Ok(false);
        };
        if !existing(from.metadata(), "inspect source file")?.is_some_and(|metadata| metadata.is_file()) {
            return Ok(false);
        }
        fs::create_dir_all(to.parent().unwrap()).map_err(|error| storage_error("create destination directory", error))?;
        Ok(existing(fs::rename(from, to), "rename file")?.is_some())
    }

    async fn usage(&self, pid: &str) -> Result<u64> {
        let Some(root) = self.root(pid) else {
            return Ok(0);
        };
        let mut pending = vec![root];
        let mut usage = 0;
        while let Some(path) = pending.pop() {
            let Some(entries) = existing(fs::read_dir(path), "read filesystem usage")? else {
                continue;
            };
            for entry in entries {
                let entry = entry.map_err(|error| storage_error("read filesystem usage", error))?;
                let kind = entry.file_type().map_err(|error| storage_error("read filesystem usage", error))?;
                if kind.is_dir() {
                    pending.push(entry.path());
                } else if kind.is_file() {
                    usage += entry.metadata().map_err(|error| storage_error("read filesystem usage", error))?.len();
                }
            }
        }
        Ok(usage)
    }

    async fn exists(&self, pid: &str, path: &str) -> Result<bool> {
        Ok(self.size(pid, path).await?.is_some())
    }

    async fn size(&self, pid: &str, path: &str) -> Result<Option<usize>> {
        let Some(path) = self.path_for(pid, path) else {
            return Ok(None);
        };
        Ok(existing(path.metadata(), "inspect file")?
            .filter(|metadata| metadata.is_file())
            .map(|metadata| metadata.len() as usize))
    }

    async fn read(&self, pid: &str, path: &str, offset: usize, count: usize, buf: &mut [u8]) -> Result<Option<usize>> {
        let Some(path) = self.path_for(pid, path) else {
            return Ok(None);
        };
        let Some(mut file) = existing(fs::File::open(path), "open file for reading")? else {
            return Ok(None);
        };
        let size = file.metadata().map_err(|error| storage_error("inspect file", error))?.len() as usize;
        let to_read = count.min(size.saturating_sub(offset));
        if to_read != 0 {
            file.seek(SeekFrom::Start(offset as u64))
                .map_err(|error| storage_error("seek file", error))?;
            file.read_exact(&mut buf[..to_read]).map_err(|error| storage_error("read file", error))?;
        }
        Ok(Some(to_read))
    }

    async fn write(&self, pid: &str, path: &str, offset: usize, data: &[u8]) -> Result<usize> {
        let path = self
            .path_for(pid, path)
            .ok_or_else(|| storage_error("write file", ErrorKind::InvalidInput.into()))?;
        let result = (|| -> io::Result<()> {
            fs::create_dir_all(path.parent().unwrap())?;
            let mut file = OpenOptions::new().write(true).create(true).truncate(false).open(path)?;
            if offset as u64 > file.metadata()?.len() {
                file.set_len(offset as u64)?;
            }
            file.seek(SeekFrom::Start(offset as u64))?;
            file.write_all(data)
        })();
        result.map(|()| data.len()).map_err(|error| storage_error("write file", error))
    }

    async fn truncate(&self, pid: &str, path: &str, len: usize) -> Result<bool> {
        let Some(path) = self.path_for(pid, path) else {
            return Ok(false);
        };
        let result = (|| -> io::Result<()> {
            fs::create_dir_all(path.parent().unwrap())?;
            OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .open(path)?
                .set_len(len as u64)
        })();
        result.map(|()| true).map_err(|error| storage_error("truncate file", error))
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use wie_backend::Filesystem as _;

    use super::CliFilesystem;

    #[futures_test::test]
    async fn directories_list_their_entries_and_are_removed_only_when_empty() -> Result<()> {
        let root = tempfile::tempdir()?;
        let filesystem = CliFilesystem::new(root.path());
        assert!(filesystem.list("app", "").await?.is_empty());

        assert!(filesystem.create_directory("app", "empty").await?);
        assert_eq!(filesystem.write("app", "save", 0, b"data").await?, 4);
        let mut names = filesystem.list("app", "").await?;
        names.sort();
        assert_eq!(names, ["empty", "save"]);
        assert_eq!(filesystem.write("app", "empty/slot", 0, b"data").await?, 4);
        assert_eq!(filesystem.list("app", "empty").await?, ["slot"]);
        assert!(!filesystem.remove_directory("app", "empty").await?);
        assert!(filesystem.remove("app", "empty/slot").await?);
        assert!(filesystem.remove_directory("app", "empty").await?);
        assert!(!filesystem.is_directory("app", "empty").await?);
        Ok(())
    }
}
