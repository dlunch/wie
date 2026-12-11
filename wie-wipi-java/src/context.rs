use alloc::boxed::Box;
use jvm::{Jvm, Result};

#[async_trait::async_trait]
pub trait CletContext: Send + Sync {
    async fn start(&self, jvm: &Jvm) -> Result<()>;
    async fn pause(&self, jvm: &Jvm) -> Result<()>;
    async fn resume(&self, jvm: &Jvm) -> Result<()>;
    async fn destroy(&self, jvm: &Jvm) -> Result<()>;
    async fn paint(&self, jvm: &Jvm) -> Result<()>;
    async fn key_notify(&self, jvm: &Jvm, kind: i32, key: i32) -> Result<()>;
    async fn notify_event(&self, jvm: &Jvm, kind: i32, param1: i32, param2: i32) -> Result<()>;
}
