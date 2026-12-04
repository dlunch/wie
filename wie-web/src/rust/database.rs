use alloc::{
    boxed::Box,
    format,
    string::{String, ToString},
    vec::Vec,
};

use wie_backend::RecordId;
use wie_util::Result;

use crate::indexed_db_store::{Store, StoreKey};

pub struct DatabaseRepository {}

impl DatabaseRepository {
    pub fn new() -> Self {
        Self {}
    }
}

#[async_trait::async_trait]
impl wie_backend::DatabaseRepository for DatabaseRepository {
    async fn create(&self, name: &str, app_id: &str) -> Result<()> {
        let db_name = format!("wie_{app_id}");
        let store = Store::open(&db_name, &db_name).await?;
        store.set(StoreKey::Pair(name.to_string(), String::new()), &[]).await
    }

    async fn open(&self, name: &str, app_id: &str) -> Result<Box<dyn wie_backend::Database>> {
        let db_name = format!("wie_{app_id}");
        let store = Store::open(&db_name, &db_name).await?;
        Ok(Box::new(Database {
            store,
            key_prefix: name.to_string(),
        }))
    }

    async fn list(&self, app_id: &str) -> Result<Vec<String>> {
        let db_name = format!("wie_{app_id}");
        let store = Store::open(&db_name, &db_name).await?;
        Ok(store
            .get_all_keys()
            .await?
            .into_iter()
            .filter_map(|key| match key {
                StoreKey::Pair(name, suffix) if suffix.is_empty() => Some(name),
                _ => None,
            })
            .collect())
    }

    async fn exists(&self, name: &str, app_id: &str) -> Result<bool> {
        let db_name = format!("wie_{app_id}");
        let store = Store::open(&db_name, &db_name).await?;
        Ok(store.get_all_keys().await?.iter().any(|key| belongs_to_store(key, name)))
    }

    async fn delete(&self, name: &str, app_id: &str) -> Result<bool> {
        let db_name = format!("wie_{app_id}");
        let store = Store::open(&db_name, &db_name).await?;
        let name = name.to_string();
        store.delete_matching(move |key| belongs_to_store(key, &name)).await
    }
}

fn belongs_to_store(key: &StoreKey, name: &str) -> bool {
    match key {
        StoreKey::Pair(key, suffix) => key == name && suffix.is_empty(),
        StoreKey::String(_) => record_id(key, name).is_some(),
    }
}

fn record_id(key: &StoreKey, name: &str) -> Option<RecordId> {
    let StoreKey::String(key) = key else { return None };
    key.strip_prefix(name)?.parse().ok()
}

pub struct Database {
    store: Store,
    key_prefix: String,
}

impl Database {
    fn record_key(&self, id: RecordId) -> StoreKey {
        StoreKey::String(format!("{}{}", self.key_prefix, id))
    }
}

#[async_trait::async_trait]
impl wie_backend::Database for Database {
    async fn add(&mut self, data: &[u8]) -> Result<RecordId> {
        let id = self.next_id().await?;
        self.set(id, data).await?;

        Ok(id)
    }

    async fn next_id(&self) -> Result<RecordId> {
        let ids = self.get_record_ids().await?;

        Ok(ids.iter().max().map_or(1, |&id| id + 1))
    }

    async fn get(&self, id: RecordId) -> Result<Option<Vec<u8>>> {
        self.store.get(self.record_key(id)).await
    }

    async fn set(&mut self, id: RecordId, data: &[u8]) -> Result<()> {
        self.store.set(self.record_key(id), data).await
    }

    async fn delete(&mut self, id: RecordId) -> Result<bool> {
        let key = self.record_key(id);
        if self.store.get(key.clone()).await?.is_none() {
            return Ok(false);
        }
        self.store.delete(key).await?;
        Ok(true)
    }

    async fn get_record_ids(&self) -> Result<Vec<RecordId>> {
        Ok(self
            .store
            .get_all_keys()
            .await?
            .iter()
            .filter_map(|key| record_id(key, &self.key_prefix))
            .collect())
    }
}
