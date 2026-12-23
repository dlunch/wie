use alloc::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
    vec::Vec,
};
use core::{future::Future, mem::take, task::Waker};

use async_task::{Builder, Runnable, Task};
use spin::Mutex;

use wie_util::Result;

use crate::time::Instant;

struct RunningTask {
    id: usize,
    sleep_until: Option<Instant>,
}

struct ExecutorInner {
    current_task: Option<RunningTask>,
    now: Instant,
    // How the app ended, by an exit or a failure. Only the first end counts.
    end: Option<Result<()>>,
    ticking: bool,
    external_waker: Arc<dyn Fn() + Send + Sync>,
    // Every unfinished task. One that waits for an event is in neither queue below.
    tasks: BTreeMap<usize, Task<(), usize>>,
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
    /// Never: the app exited.
    Exited,
}

#[derive(Clone)]
pub struct Executor {
    inner: Arc<Mutex<ExecutorInner>>,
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
                end: None,
                ticking: false,
                external_waker: Arc::new(external_waker),
                tasks: BTreeMap::new(),
                ready: VecDeque::new(),
                sleeping: Vec::new(),
                last_task_id: 0,
            })),
        }
    }

    /// An error the task returns ends the app: the running tick returns it.
    pub fn spawn<F, Fut>(&self, task: F)
    where
        F: FnOnce() -> Fut + Send + 'static,
        Fut: Future<Output = Result<()>> + Send + 'static,
    {
        let task_id = {
            let mut inner = self.inner.lock();
            inner.last_task_id += 1;
            inner.last_task_id
        };

        let executor = Arc::downgrade(&self.inner);
        let scheduler = executor.clone();
        let (runnable, task) = Builder::new().metadata(task_id).spawn(
            move |_| async move {
                let result = task().await;
                let executor = executor.upgrade().unwrap();
                let mut inner = executor.lock();
                inner.current_task = None;
                inner.tasks.remove(&task_id).unwrap().detach();
                if let Err(error) = result {
                    inner.end.get_or_insert(Err(error));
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
        );
        self.inner.lock().tasks.insert(task_id, task);
        runnable.schedule();
    }

    /// Drops every task without running it again.
    pub fn cancel_all(&self) {
        // Dropping a `Task` schedules it once more; dropping the scheduled runnable then drops the future.
        // Futures run arbitrary destructors, so both drops happen outside the lock.
        let tasks = take(&mut self.inner.lock().tasks);
        drop(tasks);
        let runnables = take(&mut self.inner.lock().ready);
        drop(runnables);
    }

    pub fn exit(&self) {
        self.inner.lock().end.get_or_insert(Ok(()));
    }

    /// Runs ready tasks within the tick budget. Once a task fails or calls `exit`, no other task runs.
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

        loop {
            let now = now();
            if now > end || !self.step(now) {
                break;
            }
        }

        // Publish the next tick and resume host notifications under the same lock.
        let mut inner = self.inner.lock();
        inner.ticking = false;
        if let Some(end) = inner.end.take() {
            return end.map(|()| NextTick::Exited);
        }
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

    /// Polls every task that is ready at `now` once, stopping at one that ends the app; returns whether the tick can go on.
    fn step(&self, now: Instant) -> bool {
        let mut inner = self.inner.lock();
        inner.now = now;

        let count = inner.ready.len();
        for _ in 0..count {
            let runnable = inner.ready.pop_front().unwrap();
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

            if inner.end.is_some() {
                return false;
            }
        }

        count != 0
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
                    Poll::Pending
                })
                .await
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
                Ok(())
            });
            Ok(())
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
            Ok(())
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
            poll_fn(|_| Poll::Pending).await
        });
        assert!(matches!(executor.tick(advancing_clock(0)).unwrap(), NextTick::At(until) if until == Instant::from_epoch_millis(100)));
        assert!(matches!(executor.tick(advancing_clock(100)).unwrap(), NextTick::Idle));

        executor.spawn(|| async {
            for _ in 0..100 {
                YieldFuture::new().await;
            }
            Ok(())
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
                Poll::Pending
            })
            .await
        });
        executor.spawn(|| async { Ok(()) });
        assert_eq!(wakes.load(Ordering::Relaxed), 1);

        executor.tick(advancing_clock(0)).unwrap();
        assert_eq!(wakes.load(Ordering::Relaxed), 1);

        waker.lock().take().unwrap().wake();
        assert_eq!(wakes.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn no_task_runs_after_a_failed_one() {
        let executor = Executor::new(|| {});
        executor.spawn(|| async { Err(WieError::FatalError("test error".into())) });
        let polled = Arc::new(AtomicBool::new(false));
        let observed = polled.clone();
        executor.spawn(move || async move {
            observed.store(true, Ordering::Relaxed);
            Ok(())
        });

        assert!(matches!(executor.tick(advancing_clock(0)), Err(WieError::FatalError(message)) if message == "test error"));
        assert!(!polled.load(Ordering::Relaxed));
    }

    #[test]
    fn no_task_runs_after_an_exit() {
        let executor = Executor::new(|| {});
        let task_executor = executor.clone();
        executor.spawn(move || async move {
            task_executor.exit();
            Err(WieError::FatalError("error after the exit".into()))
        });
        let polled = Arc::new(AtomicBool::new(false));
        let observed = polled.clone();
        executor.spawn(move || async move {
            observed.store(true, Ordering::Relaxed);
            Ok(())
        });

        assert!(matches!(executor.tick(advancing_clock(0)), Ok(NextTick::Exited)));
        assert!(!polled.load(Ordering::Relaxed));
    }

    #[test]
    fn yields_give_other_tasks_a_turn_within_the_tick_budget() {
        let executor = Executor::new(|| {});
        let polls = Arc::new(Mutex::new(Vec::new()));
        for _ in 0..2 {
            let polls = polls.clone();
            let task_executor = executor.clone();
            executor.spawn(move || async move {
                for _ in 0..10 {
                    polls.lock().push(task_executor.current_task_id());
                    YieldFuture::new().await;
                }
                Ok(())
            });
        }

        executor.tick(advancing_clock(0)).unwrap();
        assert_eq!(*polls.lock(), [1, 2].repeat(8));
        executor.tick(advancing_clock(100)).unwrap();
        assert_eq!(*polls.lock(), [1, 2].repeat(10));
    }

    #[test]
    fn sleeping_tasks_resume_in_deadline_order() {
        let executor = Executor::new(|| {});
        let completed = Arc::new(Mutex::new(Vec::new()));
        for deadline in [150, 100] {
            let observed = completed.clone();
            let task_executor = executor.clone();
            executor.spawn(move || async move {
                SleepFuture::new(Instant::from_epoch_millis(deadline), &task_executor).await;
                observed.lock().push(deadline);
                Ok(())
            });
        }

        executor.tick(advancing_clock(0)).unwrap();
        assert!(completed.lock().is_empty());

        executor.tick(advancing_clock(200)).unwrap();
        assert_eq!(*completed.lock(), [100, 150]);
    }
}
