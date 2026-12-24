use alloc::boxed::Box;
use core::{future::Future, pin::Pin};

use wie_util::Result;

#[async_trait::async_trait]
pub trait TaskRunner: Sync + Send {
    async fn run(&self, future: Pin<Box<dyn Future<Output = Result<()>> + Send>>) -> Result<()>;

    /// Drops the references to the `System` that the runner keeps. No task runs afterwards.
    fn shutdown(&self);
}

pub struct DefaultTaskRunner;

#[async_trait::async_trait]
impl TaskRunner for DefaultTaskRunner {
    async fn run(&self, future: Pin<Box<dyn Future<Output = Result<()>> + Send>>) -> Result<()> {
        future.await
    }

    fn shutdown(&self) {}
}
