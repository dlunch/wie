use alloc::{boxed::Box, sync::Arc};
use core::{
    future::Future,
    sync::atomic::{AtomicBool, Ordering},
};

use jvm::{Jvm, Result as JvmResult};

use wie_backend::{DefaultTaskRunner, NextTick, Platform, RunningApp, System};
use wie_jvm_support::{JvmSupport, RustJavaJvmImplementation, WieJavaClassProto};
use wie_util::{Result, WieError};

use crate::TestPlatform;

// TODO macro?
pub fn run_jvm_test<T, F>(protos: Box<[Box<[WieJavaClassProto]>]>, func: T) -> Result<()>
where
    T: FnOnce(Jvm) -> F + Send + 'static,
    F: Future<Output = JvmResult<()>> + Send,
{
    run_jvm_test_with_system(protos, Box::new(TestPlatform::new()), move |jvm, _system| func(jvm))
}

/// Runs `func` until it returns or the app exits.
pub fn run_jvm_test_with_system<T, F>(protos: Box<[Box<[WieJavaClassProto]>]>, platform: Box<dyn Platform>, func: T) -> Result<()>
where
    T: FnOnce(Jvm, System) -> F + Send + 'static,
    F: Future<Output = JvmResult<()>> + Send,
{
    let system = RunningApp::new(System::new(platform, "", "", DefaultTaskRunner));

    let done = Arc::new(AtomicBool::new(false));
    let done_clone = done.clone();
    let system_clone = system.clone();

    system.spawn(async move || {
        let jvm = JvmSupport::new_jvm(&system_clone, None, protos, &[], RustJavaJvmImplementation).await?;
        func(jvm, system_clone).await.unwrap();

        done_clone.store(true, Ordering::Relaxed);

        Ok::<_, WieError>(())
    });

    while !matches!(system.tick()?, NextTick::Exited) && !done.load(Ordering::Relaxed) {}

    Ok(())
}
