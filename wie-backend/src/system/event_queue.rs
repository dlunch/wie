use alloc::{boxed::Box, collections::VecDeque, string::String};
use core::pin::Pin;

use event_listener::EventListener;

use wie_util::Result;

use crate::Instant;

#[allow(clippy::upper_case_acronyms, non_camel_case_types)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum KeyCode {
    UP,
    DOWN,
    LEFT,
    RIGHT,
    OK,
    LEFT_SOFT_KEY,
    RIGHT_SOFT_KEY,
    CLEAR,
    CALL,
    HANGUP,
    VOLUME_UP,
    VOLUME_DOWN,

    NUM0,
    NUM1,
    NUM2,
    NUM3,
    NUM4,
    NUM5,
    NUM6,
    NUM7,
    NUM8,
    NUM9,
    HASH,
    STAR,
}

impl KeyCode {
    // TODO we can use libraries like strum
    pub fn parse(string: &str) -> KeyCode {
        match string {
            "UP" => KeyCode::UP,
            "DOWN" => KeyCode::DOWN,
            "LEFT" => KeyCode::LEFT,
            "RIGHT" => KeyCode::RIGHT,
            "OK" => KeyCode::OK,
            "0" => KeyCode::NUM0,
            "1" => KeyCode::NUM1,
            "2" => KeyCode::NUM2,
            "3" => KeyCode::NUM3,
            "4" => KeyCode::NUM4,
            "5" => KeyCode::NUM5,
            "6" => KeyCode::NUM6,
            "7" => KeyCode::NUM7,
            "8" => KeyCode::NUM8,
            "9" => KeyCode::NUM9,
            "#" => KeyCode::HASH,
            "*" => KeyCode::STAR,
            "CLR" => KeyCode::CLEAR,
            "SOFT1" => KeyCode::LEFT_SOFT_KEY,
            "SOFT2" => KeyCode::RIGHT_SOFT_KEY,
            _ => unimplemented!("Unknown key: {string}"),
        }
    }
}

type TimerCallback = Box<dyn FnOnce() -> Pin<Box<dyn Future<Output = Result<()>> + Send>> + Send + Sync>;

pub enum Event {
    Redraw,
    Repaint,
    Keydown(KeyCode),
    Keyup(KeyCode),
    Keyrepeat(KeyCode),
    /// Text delivered through a key press and release.
    TextInput {
        key: KeyCode,
        text: String,
    },
    Timer {
        due: Instant,
        callback: TimerCallback,
    },
    Notify {
        r#type: i32,
        param1: i32,
        param2: i32,
    }, // wipi notifyEvent
}

impl Event {
    fn priority(&self) -> u8 {
        match self {
            Self::Keydown(_) | Self::Keyup(_) | Self::Keyrepeat(_) => 0,
            Self::TextInput { .. } => 1,
            _ => 2,
        }
    }

    pub fn timer<F, Fut>(due: Instant, callback: F) -> Self
    where
        F: FnOnce() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<()>> + Send + 'static,
    {
        Event::Timer {
            due,
            callback: Box::new(move || Box::pin(callback())),
        }
    }
}

#[derive(Default)]
pub struct EventQueue {
    events: VecDeque<Event>,
    // Wakes event loops waiting for work.
    work: event_listener::Event,
}

impl EventQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, event: Event) {
        if matches!(event, Event::Redraw) && self.events.iter().any(|event| matches!(event, Event::Redraw)) {
            return;
        }
        if matches!(event, Event::Repaint) && self.events.iter().any(|event| matches!(event, Event::Repaint)) {
            return;
        }
        let priority = event.priority();
        let index = self.events.partition_point(|queued| queued.priority() <= priority);
        self.events.insert(index, event);
        self.work.notify(usize::MAX);
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Resolves after the next push or `wake`.
    pub fn listen(&self) -> EventListener {
        self.work.listen()
    }

    /// Wakes listeners for work kept outside this queue, such as runnables queued with `callSerially`.
    pub fn wake(&self) {
        self.work.notify(usize::MAX);
    }

    pub fn pop(&mut self) -> Option<Event> {
        self.events.pop_front()
    }
}

#[cfg(test)]
mod tests {
    use core::{
        pin::pin,
        task::{Context, Waker},
    };

    use crate::Instant;

    use super::{Event, EventQueue, KeyCode};

    #[test]
    fn listeners_resume_on_push_and_wake() {
        let mut queue = EventQueue::new();
        let mut context = Context::from_waker(Waker::noop());

        let mut pushed = pin!(queue.listen());
        assert!(pushed.as_mut().poll(&mut context).is_pending());
        queue.push(Event::Keydown(KeyCode::OK));
        assert!(pushed.as_mut().poll(&mut context).is_ready());

        let mut woken = pin!(queue.listen());
        assert!(woken.as_mut().poll(&mut context).is_pending());
        queue.wake();
        assert!(woken.as_mut().poll(&mut context).is_ready());
    }

    #[test]
    fn prioritizes_input_and_coalesces_pending_redraws() {
        let mut queue = EventQueue::new();
        queue.push(Event::Keydown(KeyCode::DOWN));
        queue.push(Event::Redraw);
        queue.push(Event::Keyrepeat(KeyCode::DOWN));
        for _ in 0..100 {
            queue.push(Event::Redraw);
            queue.push(Event::Repaint);
        }
        queue.push(Event::Keyup(KeyCode::DOWN));

        assert!(matches!(queue.pop(), Some(Event::Keydown(KeyCode::DOWN))));
        assert!(matches!(queue.pop(), Some(Event::Keyrepeat(KeyCode::DOWN))));
        assert!(matches!(queue.pop(), Some(Event::Keyup(KeyCode::DOWN))));
        assert!(matches!(queue.pop(), Some(Event::Redraw)));
        assert!(matches!(queue.pop(), Some(Event::Repaint)));
        // A repaint requested while painting still needs another delivery.
        queue.push(Event::Redraw);
        assert!(matches!(queue.pop(), Some(Event::Redraw)));
        assert!(queue.pop().is_none());
    }

    #[test]
    fn new_input_precedes_timers_and_notifications_without_reordering_them() {
        let mut queue = EventQueue::new();
        queue.push(Event::timer(Instant::from_epoch_millis(10), || async { Ok(()) }));
        queue.push(Event::Notify {
            r#type: 1,
            param1: 2,
            param2: 3,
        });
        queue.push(Event::Keyup(KeyCode::CLEAR));
        queue.push(Event::Keydown(KeyCode::OK));
        queue.push(Event::TextInput {
            key: KeyCode::STAR,
            text: "a".into(),
        });
        assert!(matches!(queue.pop(), Some(Event::Keyup(KeyCode::CLEAR))));
        assert!(matches!(queue.pop(), Some(Event::Keydown(KeyCode::OK))));
        queue.push(Event::Keyup(KeyCode::OK));
        assert!(matches!(queue.pop(), Some(Event::Keyup(KeyCode::OK))));
        assert!(matches!(queue.pop(), Some(Event::TextInput { key: KeyCode::STAR, text }) if text == "a"));
        assert!(matches!(queue.pop(), Some(Event::Timer { due, .. }) if due.raw() == 10));
        assert!(matches!(
            queue.pop(),
            Some(Event::Notify {
                r#type: 1,
                param1: 2,
                param2: 3
            })
        ));
        assert!(queue.pop().is_none());
    }
}
