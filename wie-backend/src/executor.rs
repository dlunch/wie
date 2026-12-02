use alloc::{boxed::Box, collections::VecDeque, sync::Arc, task::Wake, vec::Vec};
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

struct TaskWake {
    woken: AtomicBool,
    ticking: AtomicBool,
    on_wake: Box<dyn Fn() + Send + Sync>,
}

impl Wake for TaskWake {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.woken.store(true, Ordering::Release);
        // A wake during a tick is picked up by that tick's loop.
        if !self.ticking.load(Ordering::Acquire) {
            (self.on_wake)();
        }
    }
}

struct RunningTask {
    id: usize,
    sleep_until: Option<Instant>,
}

struct ExecutorInner {
    current_task: Option<RunningTask>,
    tasks: VecDeque<(usize, Task)>,
    sleeping_tasks: Vec<(Instant, usize, Task)>,
    last_task_id: usize,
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
    wake: Arc<TaskWake>,
}

impl Executor {
    /// `on_wake` runs when a task is woken outside `tick`, such as by a host future resolving,
    /// so the host can tick again without waiting for its next frame.
    pub fn new<F>(on_wake: F) -> Self
    where
        F: Fn() + Send + Sync + 'static,
    {
        let inner = Arc::new(Mutex::new(ExecutorInner {
            current_task: None,
            tasks: VecDeque::new(),
            sleeping_tasks: Vec::new(),
            last_task_id: 0,
        }));

        Self {
            inner,
            wake: Arc::new(TaskWake {
                woken: AtomicBool::new(false),
                ticking: AtomicBool::new(false),
                on_wake: Box::new(on_wake),
            }),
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

        let task = Box::pin(fut);
        let mut inner = self.inner.lock();
        inner.last_task_id += 1;
        let task_id = inner.last_task_id;
        inner.tasks.push_back((task_id, task));
        self.wake.wake_by_ref();

        task_id
    }

    // TODO we need to remove error handling from here. we need to JoinHandle like on spawn..
    pub fn tick<T>(&self, now: T) -> Result<()>
    where
        T: Fn() -> Instant,
    {
        let end = now() + 8; // TODO hardcoded
        let waker = Waker::from(self.wake.clone());
        let mut context = Context::from_waker(&waker);
        self.wake.ticking.store(true, Ordering::Release);
        let result = loop {
            let now = now();

            if now > end {
                break Ok(());
            }

            self.wake.woken.store(false, Ordering::Release);
            if let Err(err) = self.step(now, &mut context) {
                break Err(err);
            }
            if !self.wake.woken.load(Ordering::Acquire) {
                break Ok(());
            }
        };
        self.wake.ticking.store(false, Ordering::Release);

        result
    }

    pub fn current_task_id(&self) -> u64 {
        self.inner.lock().current_task.as_ref().unwrap().id as _
    }

    fn step(&self, now: Instant, context: &mut Context<'_>) -> Result<()> {
        let mut inner = self.inner.lock();
        while inner.sleeping_tasks.last().is_some_and(|(until, _, _)| *until <= now) {
            let (_, task_id, task) = inner.sleeping_tasks.pop().unwrap();
            inner.tasks.push_back((task_id, task));
        }

        let mut first_error = None;
        // A task that yields goes to the back and cannot run again in this round.
        for _ in 0..inner.tasks.len() {
            let (task_id, mut task) = inner.tasks.pop_front().unwrap();
            inner.current_task = Some(RunningTask {
                id: task_id,
                sleep_until: None,
            });
            drop(inner);
            let result = task.as_mut().poll(context);
            inner = self.inner.lock();
            let sleep_until = inner.current_task.take().unwrap().sleep_until;

            match result {
                Poll::Ready(result) => {
                    // Dropping a future can call back into the executor.
                    drop(inner);
                    drop(task);
                    inner = self.inner.lock();
                    if let Err(err) = result
                        && first_error.is_none()
                    {
                        first_error = Some(err);
                    }
                }
                Poll::Pending => {
                    if let Some(until) = sleep_until {
                        // Keep the next deadline at the end so waking it is a pop.
                        let index = inner
                            .sleeping_tasks
                            .partition_point(|(deadline, id, _)| (*deadline, *id) > (until, task_id));
                        inner.sleeping_tasks.insert(index, (until, task_id, task));
                    } else {
                        inner.tasks.push_back((task_id, task));
                    }
                }
            }
        }

        if let Some(err) = first_error { Err(err) } else { Ok(()) }
    }

    pub fn sleep(&self, until: Instant) {
        self.inner.lock().current_task.as_mut().unwrap().sleep_until = Some(until);
        self.wake.wake_by_ref();
    }
}

#[cfg(test)]
mod tests {
    use alloc::{sync::Arc, vec::Vec};
    use core::{
        cell::Cell,
        future::poll_fn,
        sync::atomic::{AtomicBool, AtomicUsize, Ordering},
        task::Poll,
    };

    use spin::Mutex;

    use wie_util::WieError;

    use super::Executor;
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
    fn pending_tasks_only_repeat_within_a_tick_when_woken() {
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
            assert_eq!(polls.load(Ordering::Relaxed), wakes + 2);
        }
    }

    #[test]
    fn only_wakes_outside_a_tick_request_another_tick() {
        let requests = Arc::new(AtomicUsize::new(0));
        let observed = requests.clone();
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
        assert_eq!(requests.load(Ordering::Relaxed), 1);

        executor.tick(advancing_clock(0)).unwrap();
        assert_eq!(requests.load(Ordering::Relaxed), 1);

        waker.lock().take().unwrap().wake();
        assert_eq!(requests.load(Ordering::Relaxed), 2);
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
