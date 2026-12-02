use core::future::Future;

use futures::channel::oneshot;
use js_sys::Function;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::spawn_local;

// The running session's callback that schedules a tick; JS promises are the only wakes between ticks.
static mut TICK_REQUEST: Option<Function> = None;

pub fn set_tick_request(callback: Function) {
    // SAFETY: wasm runs on a single thread.
    unsafe { TICK_REQUEST = Some(callback) };
}

/// Asks the session to tick so a task woken by a resolved JS promise resumes.
pub fn request_tick() {
    // SAFETY: wasm runs on a single thread, and the callback only queues a microtask.
    if let Some(Some(callback)) = unsafe { (&raw const TICK_REQUEST).as_ref() } {
        let _ = callback.call0(&JsValue::NULL);
    }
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
