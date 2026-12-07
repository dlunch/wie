use alloc::{collections::VecDeque, sync::Arc, vec::Vec};
use core::{future::Future, task::Waker};

use async_task::{Builder, Runnable, Task};
use spin::Mutex;

use wie_util::{Result, WieError};

use crate::time::Instant;

struct RunningTask {
    id: usize,
    sleep_until: Option<Instant>,
}

struct ExecutorInner {
    current_task: Option<RunningTask>,
    now: Instant,
    first_error: Option<WieError>,
    ticking: bool,
    external_waker: Arc<dyn Fn() + Send + Sync>,
    ready: VecDeque<Runnable<usize>>,
    // Sorted by (deadline, task id), with the next deadline last.
    sleeping: Vec<(Instant, usize, Waker)>,
    last_task_id: usize,
}

/// When the executor next has work after a tick.
pub enum NextTick {
    /// A task is ready to run now.
    Ready,
    /// No task is ready; the earliest sleeping task resumes at this time.
    At(Instant),
    /// No task runs until one is woken.
    Idle,
}

pub trait AsyncCallable<R>: Send
where
    R: Send,
{
    fn call(self) -> impl Future<Output = R> + Send;
}

impl<F, R, Fut> AsyncCallable<R> for F
where
    F: FnOnce() -> Fut + 'static + Send,
    R: AsyncCallableResult,
    Fut: Future<Output = R> + 'static + Send,
{
    async fn call(self) -> R {
        self().await
    }
}

pub trait AsyncCallableResult: Send {
    fn err(self) -> Option<WieError>;
}

impl<R> AsyncCallableResult for core::result::Result<R, WieError>
where
    R: Send,
{
    fn err(self) -> Option<WieError> {
        self.err()
    }
}

impl AsyncCallableResult for () {
    fn err(self) -> Option<WieError> {
        None
    }
}

#[derive(Clone)]
pub struct Executor {
    inner: Arc<Mutex<ExecutorInner>>,
}

/// Cancels the task and releases its future when the owner drops the handle.
#[must_use = "dropping the handle cancels the task"]
pub struct ScopedTask {
    task: Option<Task<(), usize>>,
    executor: Executor,
}

impl Drop for ScopedTask {
    fn drop(&mut self) {
        let task = self.task.take().unwrap();
        let id = *task.metadata();
        // async-task schedules a final runnable on cancellation. Drop it here
        // because the host may never tick this executor again.
        drop(task);
        let runnable = {
            let mut inner = self.executor.inner.lock();
            inner.sleeping.retain(|(_, sleeper, _)| *sleeper != id);
            inner.ready.iter().position(|r| *r.metadata() == id).and_then(|i| inner.ready.remove(i))
        };
        drop(runnable);
    }
}

impl Executor {
    pub fn new<P>(external_waker: P) -> Self
    where
        P: Fn() + Send + Sync + 'static,
    {
        Self {
            inner: Arc::new(Mutex::new(ExecutorInner {
                current_task: None,
                now: Instant::from_epoch_millis(0),
                first_error: None,
                ticking: false,
                external_waker: Arc::new(external_waker),
                ready: VecDeque::new(),
                sleeping: Vec::new(),
                last_task_id: 0,
            })),
        }
    }

    pub fn spawn<C, R>(&self, callable: C) -> usize
    where
        C: AsyncCallable<R> + 'static,
        R: AsyncCallableResult,
    {
        let (runnable, task) = self.new_task(callable);
        let id = *task.metadata();
        task.detach();
        runnable.schedule();
        id
    }

    pub fn spawn_scoped<C, R>(&self, callable: C) -> ScopedTask
    where
        C: AsyncCallable<R> + 'static,
        R: AsyncCallableResult,
    {
        let (runnable, task) = self.new_task(callable);
        runnable.schedule();
        ScopedTask {
            task: Some(task),
            executor: self.clone(),
        }
    }

    fn new_task<C, R>(&self, callable: C) -> (Runnable<usize>, Task<(), usize>)
    where
        C: AsyncCallable<R> + 'static,
        R: AsyncCallableResult,
    {
        let task_id = {
            let mut inner = self.inner.lock();
            inner.last_task_id += 1;
            inner.last_task_id
        };

        let executor = Arc::downgrade(&self.inner);
        let scheduler = executor.clone();
        Builder::new().metadata(task_id).spawn(
            move |_| async move {
                let error = callable.call().await.err();
                let executor = executor.upgrade().unwrap();
                let mut inner = executor.lock();
                inner.current_task = None;
                if inner.first_error.is_none() {
                    inner.first_error = error;
                }
            },
            move |runnable| {
                let Some(executor) = scheduler.upgrade() else { return };
                let mut inner = executor.lock();
                let notify = !inner.ticking && inner.ready.is_empty();
                inner.ready.push_back(runnable);
                if notify {
                    let wake = inner.external_waker.clone();
                    drop(inner);
                    wake();
                }
            },
        )
    }

    // TODO we need to remove error handling from here. we need to JoinHandle like on spawn..
    pub fn tick<T>(&self, now: T) -> Result<NextTick>
    where
        T: Fn() -> Instant,
    {
        let start = now();
        let end = start + 8; // TODO hardcoded
        let mut inner = self.inner.lock();
        inner.ticking = true;
        // Sleepers wake only here, so a sleep that ends during this tick, including a zero-length one, continues on the next tick.
        while inner.sleeping.last().is_some_and(|(until, _, _)| *until <= start) {
            let (_, _, waker) = inner.sleeping.pop().unwrap();
            drop(inner);
            waker.wake();
            inner = self.inner.lock();
        }
        drop(inner);

        let result = loop {
            let now = now();
            if now > end {
                break Ok(());
            }
            match self.step(now) {
                Ok(true) => {}
                Ok(false) => break Ok(()),
                Err(err) => break Err(err),
            }
        };

        // Publish the next tick and resume host notifications under the same lock.
        let mut inner = self.inner.lock();
        inner.ticking = false;
        result?;
        if !inner.ready.is_empty() {
            return Ok(NextTick::Ready);
        }
        match inner.sleeping.last() {
            Some((until, _, _)) => Ok(NextTick::At(*until)),
            None => Ok(NextTick::Idle),
        }
    }

    pub fn current_task_id(&self) -> u64 {
        self.inner.lock().current_task.as_ref().unwrap().id as _
    }

    /// The time of the current tick step.
    pub fn now(&self) -> Instant {
        self.inner.lock().now
    }

    /// Polls every task that is ready at `now` once; returns whether any task was ready.
    fn step(&self, now: Instant) -> Result<bool> {
        let mut inner = self.inner.lock();
        inner.now = now;

        let count = inner.ready.len();
        for _ in 0..count {
            let Some(runnable) = inner.ready.pop_front() else { break };
            let id = *runnable.metadata();
            // An early wake cancels the old deadline. The task may register it again.
            inner.sleeping.retain(|(_, sleeper, _)| *sleeper != id);
            inner.current_task = Some(RunningTask { id, sleep_until: None });
            let waker = runnable.waker();
            drop(inner);
            runnable.run();
            inner = self.inner.lock();
            if let Some(until) = inner.current_task.take().and_then(|task| task.sleep_until) {
                let index = inner
                    .sleeping
                    .partition_point(|&(deadline, sleeper, _)| (deadline, sleeper) > (until, id));
                inner.sleeping.insert(index, (until, id, waker));
            } else {
                // Dropping the last waker of a pending task can schedule its cleanup.
                drop(inner);
                drop(waker);
                inner = self.inner.lock();
            }
        }

        match inner.first_error.take() {
            Some(error) => Err(error),
            None => Ok(count != 0),
        }
    }

    /// Parks the current task until `until` unless its waker runs first.
    pub fn sleep(&self, until: Instant) {
        self.inner.lock().current_task.as_mut().unwrap().sleep_until = Some(until);
    }
}

#[cfg(test)]
mod tests {
    use alloc::{sync::Arc, vec::Vec};
    use core::{
        cell::Cell,
        future::{Future, poll_fn},
        pin::Pin,
        sync::atomic::{AtomicBool, AtomicUsize, Ordering},
        task::Poll,
    };

    use spin::Mutex;

    use wie_util::WieError;

    use super::{Executor, NextTick};
    use crate::{
        task::{SleepFuture, YieldFuture},
        time::Instant,
    };

    fn advancing_clock(start: u64) -> impl Fn() -> Instant {
        let time = Cell::new(start);
        move || {
            let now = time.get();
            time.set(now + 1);
            Instant::from_epoch_millis(now)
        }
    }

    #[test]
    fn pending_tasks_are_polled_again_only_when_woken() {
        for wakes in [0, 2] {
            let executor = Executor::new(|| {});
            let polls = Arc::new(AtomicUsize::new(0));
            let observed = polls.clone();
            executor.spawn(move || async move {
                poll_fn(|cx| {
                    if observed.fetch_add(1, Ordering::Relaxed) < wakes {
                        cx.waker().wake_by_ref();
                    }
                    Poll::<()>::Pending
                })
                .await;
            });
            executor.tick(advancing_clock(0)).unwrap();
            assert_eq!(polls.load(Ordering::Relaxed), wakes + 1);
            executor.tick(advancing_clock(100)).unwrap();
            assert_eq!(polls.load(Ordering::Relaxed), wakes + 1);
        }
    }

    #[test]
    fn zero_duration_sleeps_resume_on_the_next_tick_and_spawned_tasks_in_the_same_tick() {
        let executor = Executor::new(|| {});
        let completed = Arc::new(AtomicBool::new(false));
        let observed = completed.clone();
        let task_executor = executor.clone();
        executor.spawn(move || async move {
            SleepFuture::new(Instant::from_epoch_millis(0), &task_executor).await;
            task_executor.spawn(move || async move {
                observed.store(true, Ordering::Relaxed);
            });
        });
        executor.tick(advancing_clock(0)).unwrap();
        assert!(!completed.load(Ordering::Relaxed));
        executor.tick(advancing_clock(10)).unwrap();
        assert!(completed.load(Ordering::Relaxed));
    }

    #[test]
    fn an_early_wake_resumes_a_sleeping_task() {
        let executor = Executor::new(|| {});
        let interrupt = Arc::new(Mutex::new((false, None)));
        let observed = interrupt.clone();
        let completed = Arc::new(AtomicBool::new(false));
        let observed_completed = completed.clone();
        let task_executor = executor.clone();
        executor.spawn(move || async move {
            let mut sleep = SleepFuture::new(Instant::from_epoch_millis(1000), &task_executor);
            poll_fn(|cx| {
                let mut interrupt = observed.lock();
                if interrupt.0 {
                    return Poll::Ready(());
                }
                interrupt.1 = Some(cx.waker().clone());
                Pin::new(&mut sleep).poll(cx)
            })
            .await;
            observed_completed.store(true, Ordering::Relaxed);
        });
        executor.tick(advancing_clock(0)).unwrap();

        interrupt.lock().1.take().unwrap().wake();
        executor.tick(advancing_clock(50)).unwrap();
        assert!(!completed.load(Ordering::Relaxed));

        let waker = {
            let mut interrupt = interrupt.lock();
            interrupt.0 = true;
            interrupt.1.take().unwrap()
        };
        waker.wake();
        executor.tick(advancing_clock(100)).unwrap();
        assert!(completed.load(Ordering::Relaxed));
    }

    #[test]
    fn tick_reports_when_tasks_next_need_to_run() {
        let executor = Executor::new(|| {});
        let task_executor = executor.clone();
        executor.spawn(move || async move {
            SleepFuture::new(Instant::from_epoch_millis(100), &task_executor).await;
            poll_fn(|_| Poll::<()>::Pending).await;
        });
        assert!(matches!(executor.tick(advancing_clock(0)).unwrap(), NextTick::At(until) if until == Instant::from_epoch_millis(100)));
        assert!(matches!(executor.tick(advancing_clock(100)).unwrap(), NextTick::Idle));

        executor.spawn(|| async {
            for _ in 0..100 {
                YieldFuture::new().await;
            }
        });
        assert!(matches!(executor.tick(advancing_clock(200)).unwrap(), NextTick::Ready));
    }

    #[test]
    fn external_waker_runs_when_a_task_becomes_ready_outside_a_tick() {
        let wakes = Arc::new(AtomicUsize::new(0));
        let observed = wakes.clone();
        let executor = Executor::new(move || {
            observed.fetch_add(1, Ordering::Relaxed);
        });
        let waker = Arc::new(Mutex::new(None));
        let stored = waker.clone();
        executor.spawn(move || async move {
            YieldFuture::new().await;
            poll_fn(|cx| {
                *stored.lock() = Some(cx.waker().clone());
                Poll::<()>::Pending
            })
            .await;
        });
        executor.spawn(|| async {});
        assert_eq!(wakes.load(Ordering::Relaxed), 1);

        executor.tick(advancing_clock(0)).unwrap();
        assert_eq!(wakes.load(Ordering::Relaxed), 1);

        waker.lock().take().unwrap().wake();
        assert_eq!(wakes.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn test_failed_task_preserves_others() {
        let executor = Executor::new(|| {});

        executor.spawn(|| async { Err::<(), _>(WieError::FatalError("test error".into())) });

        let completed = Arc::new(AtomicBool::new(false));
        let completed_clone = completed.clone();
        executor.spawn(move || async move {
            YieldFuture::new().await;
            completed_clone.store(true, Ordering::Relaxed);
        });

        assert!(executor.tick(advancing_clock(0)).is_err());
        assert!(!completed.load(Ordering::Relaxed));

        executor.tick(advancing_clock(100)).unwrap();
        assert!(completed.load(Ordering::Relaxed));
    }

    #[test]
    fn yields_give_other_tasks_a_turn_within_the_tick_budget() {
        let executor = Executor::new(|| {});
        let polls = Arc::new(Mutex::new(Vec::new()));
        let ids = [(); 2].map(|_| {
            let polls = polls.clone();
            let task_executor = executor.clone();
            executor.spawn(move || async move {
                for _ in 0..10 {
                    polls.lock().push(task_executor.current_task_id());
                    YieldFuture::new().await;
                }
            }) as u64
        });

        executor.tick(advancing_clock(0)).unwrap();
        assert_eq!(*polls.lock(), ids.repeat(8));
        executor.tick(advancing_clock(100)).unwrap();
        assert_eq!(*polls.lock(), ids.repeat(10));
    }

    #[test]
    fn failed_task_preserves_sleeping_tasks_in_deadline_order() {
        let executor = Executor::new(|| {});
        let completed = Arc::new(Mutex::new(Vec::new()));
        for deadline in [150, 100] {
            let observed = completed.clone();
            let task_executor = executor.clone();
            executor.spawn(move || async move {
                SleepFuture::new(Instant::from_epoch_millis(deadline), &task_executor).await;
                observed.lock().push(deadline);
            });
        }
        executor.spawn(|| async { Err::<(), _>(WieError::FatalError("test error".into())) });

        assert!(executor.tick(advancing_clock(0)).is_err());
        assert!(completed.lock().is_empty());

        executor.tick(advancing_clock(50)).unwrap();
        assert!(completed.lock().is_empty());

        executor.tick(advancing_clock(200)).unwrap();
        assert_eq!(*completed.lock(), [100, 150]);
    }
}
