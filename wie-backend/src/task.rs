use core::{
    future::Future,
    pin::Pin,
    task::{Context, Poll},
};

use crate::{executor::Executor, time::Instant};

/// Preemption: lets other ready tasks run before this task continues within the same tick.
#[derive(Default)]
pub struct YieldFuture {
    polled: bool,
}

impl YieldFuture {
    pub fn new() -> Self {
        Self { polled: false }
    }
}

impl Future for YieldFuture {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        if !self.polled {
            self.polled = true;
            cx.waker().wake_by_ref(); // signal executor to poll again

            Poll::Pending
        } else {
            Poll::Ready(())
        }
    }
}

impl Unpin for YieldFuture {}

pub struct SleepFuture {
    until: Instant,
    // we need executor from outside before rust `context_ext` stabilization
    executor: Executor,
    polled: bool,
}

impl SleepFuture {
    pub fn new(until: Instant, executor: &Executor) -> Self {
        Self {
            until,
            executor: executor.clone(),
            polled: false,
        }
    }
}

impl Future for SleepFuture {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Self::Output> {
        // The first poll always yields, even for a deadline that has passed. A later poll can come
        // from an early wake, so it resumes only once the deadline is reached.
        if self.polled && self.executor.now() >= self.until {
            return Poll::Ready(());
        }
        self.polled = true;
        self.executor.sleep(self.until);

        Poll::Pending
    }
}

impl Unpin for SleepFuture {}
