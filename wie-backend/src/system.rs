mod audio;
mod event_queue;
mod file_system;

use alloc::{borrow::ToOwned, boxed::Box, string::String, sync::Arc};
use core::{future::Future, mem::replace, ops::Deref};

use spin::{RwLock, RwLockWriteGuard};

use wie_util::Result;

use crate::{
    executor::{Executor, NextTick},
    platform::Platform,
    task::SleepFuture,
    task_runner::TaskRunner,
};

use self::{audio::Audio, event_queue::EventQueue};

pub use self::{
    event_queue::{Event, KeyCode},
    file_system::{FilesystemOverlay, normalize_guest_path},
};

struct SystemInner {
    pid: String,
    aid: String,
    executor: Executor,
    platform: Arc<Box<dyn Platform>>,
    filesystem: FilesystemOverlay,
    event_queue: RwLock<EventQueue>,
    // The app receives only the key and may ask for its text later: empty until the host has been asked.
    // None outside a key press, so input method calls the app makes on its own get no text.
    dispatched_text: RwLock<Option<String>>,
    audio: RwLock<Audio>,
    task_runner: Arc<dyn TaskRunner>,
    random_state: RwLock<u32>,
}

// Cloned for every Java method implemented in Rust, so a clone shares one allocation.
#[derive(Clone)]
pub struct System {
    inner: Arc<SystemInner>,
}

impl System {
    pub fn new<T>(platform: Box<dyn Platform>, pid: &str, aid: &str, task_runner: T) -> Self
    where
        T: TaskRunner + 'static,
    {
        let audio_sink = platform.audio_sink();
        let platform = Arc::new(platform);

        Self {
            inner: Arc::new(SystemInner {
                pid: pid.to_owned(),
                aid: aid.to_owned(), // TODO create metadata dictionary or something
                executor: Executor::new({
                    let platform = platform.clone();
                    move || platform.wake()
                }),
                filesystem: FilesystemOverlay::new(platform.clone(), pid),
                platform,
                event_queue: RwLock::new(EventQueue::new()),
                dispatched_text: Default::default(),
                audio: RwLock::new(Audio::new(audio_sink)),
                task_runner: Arc::new(task_runner),
                random_state: RwLock::new(1),
            }),
        }
    }

    pub fn spawn<F, Fut>(&self, task: F)
    where
        F: FnOnce() -> Fut + Send + 'static,
        Fut: Future<Output = Result<()>> + Send + 'static,
    {
        let runner_clone = self.inner.task_runner.clone();
        self.inner.executor.spawn(async move || runner_clone.run(Box::pin(task())).await);
    }

    /// Ends the app: the running tick returns `NextTick::Exited`. The calling task runs on until it suspends; no other task runs.
    pub fn exit(&self) {
        self.inner.executor.exit();
    }

    pub fn sleep(&self, timeout: u64) -> SleepFuture {
        SleepFuture::new(self.inner.platform.now() + timeout, &self.inner.executor)
    }

    pub fn current_task_id(&self) -> u64 {
        self.inner.executor.current_task_id()
    }

    /// A guest-requested yield: the task continues on the next tick.
    pub fn yield_now(&self) -> SleepFuture {
        self.sleep(0)
    }

    /// Unified filesystem view. Reads consult the persistent platform
    /// backend first and fall back to the in-memory virtual layer loaded
    /// from archives; writes always hit the platform backend.
    pub fn filesystem(&self) -> &FilesystemOverlay {
        &self.inner.filesystem
    }

    pub fn pid(&self) -> &str {
        &self.inner.pid
    }

    pub fn aid(&self) -> &str {
        &self.inner.aid
    }

    pub fn random_state(&self) -> u32 {
        *self.inner.random_state.read()
    }

    pub fn set_random_state(&self, random_state: u32) {
        *self.inner.random_state.write() = random_state;
    }

    pub fn platform(&self) -> &dyn Platform {
        self.inner.platform.as_ref().as_ref()
    }

    pub fn audio(&self) -> RwLockWriteGuard<'_, Audio> {
        self.inner.audio.write()
    }

    pub fn dispatched_text(&self) -> RwLockWriteGuard<'_, Option<String>> {
        self.inner.dispatched_text.write()
    }

    pub fn event_queue(&self) -> RwLockWriteGuard<'_, EventQueue> {
        self.inner.event_queue.write()
    }
}

/// Owns a running app, whose code uses it through clones of the `System`. Dropping the owner ends the app.
pub struct RunningApp {
    system: System,
}

impl RunningApp {
    pub fn new(system: System) -> Self {
        Self { system }
    }

    // Polled tasks take the locks behind the accessors of `System`, so the single caller driving ticks must hold none of their guards.
    pub fn tick(&self) -> Result<NextTick> {
        let inner = &self.system.inner;
        inner.executor.tick(|| inner.platform.now())
    }
}

impl Deref for RunningApp {
    type Target = System;

    fn deref(&self) -> &System {
        &self.system
    }
}

// Tasks, queued timers and the task runner refer to the `System` that owns them, so they are released here.
impl Drop for RunningApp {
    fn drop(&mut self) {
        self.system.inner.executor.cancel_all();
        let events = replace(&mut *self.system.event_queue(), EventQueue::new());
        drop(events);
        self.system.inner.task_runner.shutdown();
    }
}
