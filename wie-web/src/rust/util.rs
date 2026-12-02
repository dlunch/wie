extern crate std;

use core::{cell::RefCell, future::Future};

use futures::channel::oneshot;
use js_sys::Function;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::spawn_local;

std::thread_local! {
    // The running session's callback that schedules one more emulator tick before its next frame.
    static TICK_REQUEST: RefCell<Option<Function>> = const { RefCell::new(None) };
}

pub fn set_tick_request(callback: Option<Function>) {
    TICK_REQUEST.with(|request| *request.borrow_mut() = callback);
}

/// JS promises resolve between emulator ticks; ask the session to resume the woken task without waiting a frame.
pub fn request_tick() {
    TICK_REQUEST.with(|request| {
        if let Some(callback) = request.borrow().as_ref() {
            let _ = callback.call0(&JsValue::NULL);
        }
    });
}

struct SendWrapper<T>(T);

// Safe on single-threaded wasm; lets us carry !Send JS values through a
// Send oneshot receiver.
unsafe impl<T> Send for SendWrapper<T> {}

// wrapper to run non-send js future from a send future
pub fn run_js_future<F, R>(f: F) -> impl Future<Output = R> + Send
where
    F: Future<Output = R> + 'static,
    R: 'static,
{
    let (tx, rx) = oneshot::channel::<SendWrapper<R>>();
    spawn_local(async move {
        let _ = tx.send(SendWrapper(f.await));
        request_tick();
    });
    async move { rx.await.unwrap().0 }
}
