use alloc::{
    boxed::Box,
    rc::Rc,
    string::{String, ToString},
    vec::Vec,
};
use core::cell::RefCell;
use core::cmp::min;

use wie_backend::Filesystem;
use wie_util::{Result, StorageError};

use crate::indexed_db_store::{Store, StoreKey};

fn make_key(pid: &str, path: &str) -> StoreKey {
    StoreKey::Pair(pid.to_string(), path.to_string())
}

pub struct WebFilesystem {
    store: Rc<RefCell<Option<Store>>>,
}

// single threaded wasm; RefCell + Rc are only touched sequentially.
unsafe impl Send for WebFilesystem {}
unsafe impl Sync for WebFilesystem {}

impl WebFilesystem {
    pub fn new() -> Self {
        Self {
            store: Rc::new(RefCell::new(None)),
        }
    }

    async fn store(&self) -> Result<Store> {
        if let Some(store) = self.store.borrow().as_ref() {
            return Ok(store.clone());
        }
        let store = Store::open_filesystem().await?;
        *self.store.borrow_mut() = Some(store.clone());
        Ok(store)
    }
}

#[async_trait::async_trait]
impl Filesystem for WebFilesystem {
    async fn create_directory(&self, pid: &str, path: &str) -> Result<bool> {
        self.store().await?.create_directory(make_key(pid, path)).await
    }

    async fn is_directory(&self, pid: &str, path: &str) -> Result<bool> {
        self.store().await?.is_directory(make_key(pid, path)).await
    }

    async fn list(&self, pid: &str, path: &str) -> Result<Vec<String>> {
        self.store().await?.list(make_key(pid, path)).await
    }

    async fn remove_directory(&self, pid: &str, path: &str) -> Result<bool> {
        self.store().await?.remove_directory(make_key(pid, path)).await
    }

    async fn remove(&self, pid: &str, path: &str) -> Result<bool> {
        let store = self.store().await?;
        let key = make_key(pid, path);
        if store.get(key.clone()).await?.is_none() {
            return Ok(false);
        }
        store.delete(key).await?;
        Ok(true)
    }

    async fn rename(&self, pid: &str, from: &str, to: &str) -> Result<bool> {
        self.store().await?.rename(make_key(pid, from), make_key(pid, to)).await
    }

    async fn usage(&self, pid: &str) -> Result<u64> {
        let store = self.store().await?;
        let mut usage = 0;
        for key in store.get_all_keys().await? {
            if matches!(&key, StoreKey::Pair(owner, _) if owner == pid)
                && let Some(data) = store.get(key).await?
            {
                usage += data.len() as u64;
            }
        }
        Ok(usage)
    }

    async fn exists(&self, pid: &str, path: &str) -> Result<bool> {
        Ok(self.store().await?.get(make_key(pid, path)).await?.is_some())
    }

    async fn size(&self, pid: &str, path: &str) -> Result<Option<usize>> {
        self.store().await?.get(make_key(pid, path)).await.map(|data| data.map(|v| v.len()))
    }

    async fn read(&self, pid: &str, path: &str, offset: usize, count: usize, buf: &mut [u8]) -> Result<Option<usize>> {
        let Some(data) = self.store().await?.get(make_key(pid, path)).await? else {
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
        if !self.store().await?.update_file(make_key(pid, path), offset, Some(data)).await? {
            return Err(StorageError {
                operation: "write file".into(),
                name: "IsDirectory".into(),
                message: "Cannot write to a directory".into(),
            }
            .into());
        }
        Ok(data.len())
    }

    async fn truncate(&self, pid: &str, path: &str, len: usize) -> Result<bool> {
        self.store().await?.update_file(make_key(pid, path), len, None).await
    }
}
