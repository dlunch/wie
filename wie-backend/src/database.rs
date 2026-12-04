use alloc::{boxed::Box, string::String, vec::Vec};

use wie_util::Result;

pub type RecordId = u32;

#[async_trait::async_trait]
pub trait Database: Send {
    async fn next_id(&self) -> Result<RecordId>;
    async fn add(&mut self, data: &[u8]) -> Result<RecordId>;
    async fn get(&self, id: RecordId) -> Result<Option<Vec<u8>>>;
    async fn set(&mut self, id: RecordId, data: &[u8]) -> Result<()>;
    async fn delete(&mut self, id: RecordId) -> Result<bool>;

    async fn get_record_ids(&self) -> Result<Vec<RecordId>>;
}

#[async_trait::async_trait]
pub trait DatabaseRepository {
    /// Create an empty store if it does not already exist.
    async fn create(&self, name: &str, app_id: &str) -> Result<()>;
    /// Access records without creating the store.
    async fn open(&self, name: &str, app_id: &str) -> Result<Box<dyn Database>>;
    async fn list(&self, app_id: &str) -> Result<Vec<String>>;
    async fn exists(&self, name: &str, app_id: &str) -> Result<bool>;
    async fn delete(&self, name: &str, app_id: &str) -> Result<bool>;
}
