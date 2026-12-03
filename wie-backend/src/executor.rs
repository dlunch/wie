use alloc::{
    boxed::Box,
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Weak},
    task::Wake,
    vec::Vec,
};
use core::{
    future::Future,
    pin::Pin,
    sync::atomic::{AtomicBool, Ordering},
    task::{Context, Poll, Waker},
};

use spin::Mutex;

use wie_util::{Result, WieError};

use crate::time::Instant;

type Task = Pin<Box<dyn Future<Output = Result<()>> + Send>>;

// Each task owns its waker and is polled only after that waker runs or its sleep deadline passes, like the
// scheduled flag and run queue of async-task and embassy-executor.
struct TaskWaker {
    id: usize,
    scheduled: AtomicBool,
    executor: Weak<Mutex<ExecutorInner>>,
}

impl Wake for TaskWaker {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        if self.scheduled.swap(true, Ordering::AcqRel) {
            return;
        }
        let Some(executor) = self.executor.upgrade() else { return };
        executor.lock().schedule(self.id);
    }
}

struct TaskEntry {
    // Taken while the task is being polled.
    future: Option<Task>,
    waker: Arc<TaskWaker>,
    // Matches the entry in `ExecutorInner::sleeping` that may still resume this task.
    sleep_until: Option<Instant>,
}

struct RunningTask {
    id: usize,
    sleep_until: Option<Instant>,
}

struct ExecutorInner {
    current_task: Option<RunningTask>,
    ticking: bool,
    // embassy-executor's pender: tells the host to tick when a task becomes ready outside a tick.
    pender: Box<dyn Fn() + Send + Sync>,
    now: Instant,
    tasks: BTreeMap<usize, TaskEntry>,
    ready: VecDeque<usize>,
    // Sorted with the next deadline last; entries for tasks woken early are skipped when they come due.
    sleeping: Vec<(Instant, usize)>,
    last_task_id: usize,
}

impl ExecutorInner {
    fn schedule(&mut self, task_id: usize) {
        let was_empty = self.ready.is_empty();
        self.ready.push_back(task_id);
        // A running tick reports pending work itself.
        if was_empty && !self.ticking {
            (self.pender)();
        }
    }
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

impl Executor {
    pub fn new<P>(pender: P) -> Self
    where
        P: Fn() + Send + Sync + 'static,
    {
        Self {
            inner: Arc::new(Mutex::new(ExecutorInner {
                current_task: None,
                ticking: false,
                pender: Box::new(pender),
                now: Instant::from_epoch_millis(0),
                tasks: BTreeMap::new(),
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
        let fut = async move {
            let result = callable.call().await;
            if let Some(err) = result.err() {
                return Err(err);
            }

            Ok(())
        };

        let mut inner = self.inner.lock();
        inner.last_task_id += 1;
        let task_id = inner.last_task_id;
        inner.tasks.insert(
            task_id,
            TaskEntry {
                future: Some(Box::pin(fut)),
                waker: Arc::new(TaskWaker {
                    id: task_id,
                    scheduled: AtomicBool::new(true),
                    executor: Arc::downgrade(&self.inner),
                }),
                sleep_until: None,
            },
        );
        inner.schedule(task_id);

        task_id
    }

    // TODO we need to remove error handling from here. we need to JoinHandle like on spawn..
    pub fn tick<T>(&self, now: T) -> Result<NextTick>
    where
        T: Fn() -> Instant,
    {
        let end = now() + 8; // TODO hardcoded
        self.inner.lock().ticking = true;
        let result = loop {
            let now = now();

            if now > end {
                break Ok(self.next_tick());
            }

            match self.step(now) {
                Ok(true) => {}
                Ok(false) => break Ok(self.next_tick()),
                Err(err) => break Err(err),
            }
        };
        self.inner.lock().ticking = false;

        result
    }

    fn next_tick(&self) -> NextTick {
        let inner = self.inner.lock();
        if !inner.ready.is_empty() {
            return NextTick::Ready;
        }
        // Entries of tasks that were woken early no longer resume anything.
        let next_sleep = inner
            .sleeping
            .iter()
            .rev()
            .find(|(until, task_id)| inner.tasks.get(task_id).is_some_and(|entry| entry.sleep_until == Some(*until)));
        match next_sleep {
            Some(&(until, _)) => NextTick::At(until),
            None => NextTick::Idle,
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
        while let Some(&(until, task_id)) = inner.sleeping.last()
            && until <= now
        {
            inner.sleeping.pop();
            if let Some(entry) = inner.tasks.get_mut(&task_id)
                && entry.sleep_until == Some(until)
                && !entry.waker.scheduled.swap(true, Ordering::AcqRel)
            {
                inner.ready.push_back(task_id);
            }
        }
        if inner.ready.is_empty() {
            return Ok(false);
        }

        let mut first_error = None;
        // A task woken in this round goes to the back and cannot run again until the next one.
        for _ in 0..inner.ready.len() {
            let task_id = inner.ready.pop_front().unwrap();
            let Some(entry) = inner.tasks.get_mut(&task_id) else { continue };
            let Some(mut task) = entry.future.take() else { continue };
            entry.waker.scheduled.store(false, Ordering::Release);
            entry.sleep_until = None;
            let waker = Waker::from(entry.waker.clone());
            inner.current_task = Some(RunningTask {
                id: task_id,
                sleep_until: None,
            });
            drop(inner);
            let result = task.as_mut().poll(&mut Context::from_waker(&waker));
            inner = self.inner.lock();
            let sleep_until = inner.current_task.take().unwrap().sleep_until;

            match result {
                Poll::Ready(result) => {
                    let entry = inner.tasks.remove(&task_id);
                    // Dropping a future can call back into the executor.
                    drop(inner);
                    drop((task, entry));
                    inner = self.inner.lock();
                    if let Err(err) = result
                        && first_error.is_none()
                    {
                        first_error = Some(err);
                    }
                }
                Poll::Pending => {
                    let entry = inner.tasks.get_mut(&task_id).unwrap();
                    entry.future = Some(task);
                    if let Some(until) = sleep_until {
                        entry.sleep_until = Some(until);
                        // Keep the next deadline at the end so resuming it is a pop.
                        let index = inner.sleeping.partition_point(|&(deadline, id)| (deadline, id) > (until, task_id));
                        inner.sleeping.insert(index, (until, task_id));
                    }
                }
            }
        }

        if let Some(err) = first_error { Err(err) } else { Ok(true) }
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
    fn zero_duration_sleeps_and_newly_spawned_tasks_resume_in_the_same_tick() {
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
    fn pender_runs_when_a_task_becomes_ready_outside_a_tick() {
        let pends = Arc::new(AtomicUsize::new(0));
        let observed = pends.clone();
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
        assert_eq!(pends.load(Ordering::Relaxed), 1);

        executor.tick(advancing_clock(0)).unwrap();
        assert_eq!(pends.load(Ordering::Relaxed), 1);

        waker.lock().take().unwrap().wake();
        assert_eq!(pends.load(Ordering::Relaxed), 2);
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
