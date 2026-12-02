use alloc::{boxed::Box, rc::Rc, string::ToString, vec};
use core::cell::RefCell;
use core::cmp::{max, min};

use wie_backend::Filesystem;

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

    async fn store(&self) -> Store {
        if let Some(store) = self.store.borrow().as_ref() {
            return store.clone();
        }
        let store = Store::open_filesystem().await;
        *self.store.borrow_mut() = Some(store.clone());
        store
    }
}

#[async_trait::async_trait]
impl Filesystem for WebFilesystem {
    async fn remove(&self, pid: &str, path: &str) -> bool {
        let store = self.store().await;
        let key = make_key(pid, path);
        if store.get(key.clone()).await.is_none() {
            return false;
        }
        store.delete(key).await;
        true
    }

    async fn rename(&self, pid: &str, from: &str, to: &str) -> bool {
        self.store().await.rename(make_key(pid, from), make_key(pid, to)).await
    }

    async fn usage(&self, pid: &str) -> u64 {
        let store = self.store().await;
        let mut usage = 0;
        for key in store.get_all_keys().await {
            if matches!(&key, StoreKey::Pair(owner, _) if owner == pid)
                && let Some(data) = store.get(key).await
            {
                usage += data.len() as u64;
            }
        }
        usage
    }

    async fn exists(&self, pid: &str, path: &str) -> bool {
        self.store().await.get(make_key(pid, path)).await.is_some()
    }

    async fn size(&self, pid: &str, path: &str) -> Option<usize> {
        self.store().await.get(make_key(pid, path)).await.map(|v| v.len())
    }

    async fn read(&self, pid: &str, path: &str, offset: usize, count: usize, buf: &mut [u8]) -> Option<usize> {
        let data = self.store().await.get(make_key(pid, path)).await?;

        if offset >= data.len() {
            return Some(0);
        }

        let size_to_read = min(count, data.len() - offset);
        buf[..size_to_read].copy_from_slice(&data[offset..offset + size_to_read]);
        Some(size_to_read)
    }

    async fn write(&self, pid: &str, path: &str, offset: usize, data: &[u8]) -> usize {
        let key = make_key(pid, path);
        let store = self.store().await;
        let existing = store.get(key.clone()).await.unwrap_or_default();
        let new_len = max(existing.len(), offset + data.len());

        let mut next = vec![0u8; new_len];
        next[..existing.len()].copy_from_slice(&existing);
        next[offset..offset + data.len()].copy_from_slice(data);

        store.set(key, &next).await;
        data.len()
    }

    async fn truncate(&self, pid: &str, path: &str, len: usize) {
        let key = make_key(pid, path);
        let store = self.store().await;
        let existing = store.get(key.clone()).await.unwrap_or_default();

        let mut next = vec![0u8; len];
        let copy_len = min(existing.len(), len);
        next[..copy_len].copy_from_slice(&existing[..copy_len]);

        store.set(key, &next).await;
    }
}
