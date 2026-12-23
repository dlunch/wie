#![no_std]
extern crate alloc;

mod aot;
mod audio_sink;
mod database;
mod filesystem;
mod host;
mod indexed_db_store;
mod util;
mod window;

use alloc::{
    boxed::Box,
    string::{String, ToString},
    sync::Arc,
    vec::Vec,
};
use core::{
    str,
    sync::atomic::{AtomicBool, Ordering},
};

use hashbrown::HashMap;
use js_sys::Uint8Array;
use tracing_subscriber::{Layer, filter::LevelFilter, fmt::time::UtcTime, layer::SubscriberExt, util::SubscriberInitExt};
use tracing_web::MakeConsoleWriter;
use wasm_bindgen::{JsError, prelude::*};
use web_sys::HtmlCanvasElement;

use wie_backend::{
    DatabaseRepository as BackendDatabaseRepository, Emulator, Event, Filesystem, Font, Instant, KeyCode, NextTick, Options, Platform, Screen,
    create_zip,
};
use wie_util::WieError;

use self::{
    audio_sink::{AudioPlayer, AudioSink},
    database::DatabaseRepository,
    filesystem::WebFilesystem,
    host::WasmHost,
    util::run_js_future,
    window::WindowImpl,
};

#[wasm_bindgen(module = "panic.ts")]
extern "C" {
    #[wasm_bindgen(js_name = recordPanic)]
    fn record_panic(message: &str);
}

#[wasm_bindgen(module = "text_input.ts")]
extern "C" {
    #[wasm_bindgen(js_name = requestTextInput, catch)]
    async fn request_text_input(initial: &str) -> Result<JsValue, JsValue>;
}

struct WieWebPlatform {
    audio_player: AudioPlayer,
    database_repository: Box<dyn BackendDatabaseRepository>,
    filesystem: Box<dyn Filesystem>,
    host: Option<WasmHost>,
    exited: Arc<AtomicBool>,
    font: Font,
    window: WindowImpl,
    external_waker: js_sys::Function,
}

// XXX we're on single thread
unsafe impl Sync for WieWebPlatform {}
unsafe impl Send for WieWebPlatform {}

impl WieWebPlatform {
    fn new(
        window: WindowImpl,
        font: Font,
        audio_player: AudioPlayer,
        host: Option<WasmHost>,
        exited: Arc<AtomicBool>,
        external_waker: js_sys::Function,
    ) -> Self {
        let (database_repository, filesystem): (Box<dyn BackendDatabaseRepository>, Box<dyn Filesystem>) = match &host {
            Some(host) => (Box::new(host.clone()), Box::new(host.clone())),
            None => (Box::new(DatabaseRepository::new()), Box::new(WebFilesystem::new())),
        };
        Self {
            audio_player,
            database_repository,
            filesystem,
            host,
            exited,
            font,
            window,
            external_waker,
        }
    }
}

#[async_trait::async_trait]
impl Platform for WieWebPlatform {
    fn font(&self) -> &Font {
        &self.font
    }

    fn screen(&self) -> &dyn Screen {
        &self.window
    }

    fn now(&self) -> Instant {
        let millis = self.host.as_ref().map_or_else(js_sys::Date::now, WasmHost::now);

        Instant::from_epoch_millis(millis as _)
    }

    fn database_repository(&self) -> &dyn BackendDatabaseRepository {
        self.database_repository.as_ref()
    }

    fn filesystem(&self) -> &dyn Filesystem {
        self.filesystem.as_ref()
    }

    fn audio_sink(&self) -> Box<dyn wie_backend::AudioSink> {
        Box::new(AudioSink::new(self.audio_player.clone()))
    }

    fn write_stdout(&self, data: &[u8]) {
        let string = str::from_utf8(data).unwrap();
        tracing::info!("{}", string);
    }

    fn write_stderr(&self, data: &[u8]) {
        let string = str::from_utf8(data).unwrap();
        tracing::info!("{}", string);
    }

    fn exit(&self) {
        self.exited.store(true, Ordering::SeqCst);
    }

    fn wake(&self) {
        let _ = self.external_waker.call0(&JsValue::NULL);
    }

    fn vibrate(&self, duration_ms: u64, intensity: u8) {
        if let Some(host) = &self.host {
            host.vibrate(duration_ms as f64, intensity);
            return;
        }

        if duration_ms == 0 || intensity == 0 {
            return;
        }

        let Some(window) = web_sys::window() else { return };
        let navigator = window.navigator();
        if !js_sys::Reflect::has(navigator.as_ref(), &JsValue::from_str("vibrate")).unwrap_or(false) {
            return;
        }
        let duration = core::cmp::min(duration_ms, u32::MAX as u64) as u32;
        navigator.vibrate_with_duration(duration);
    }

    async fn text_input(&self, initial: &str) -> Option<String> {
        let initial = initial.to_string();
        run_js_future(async move { request_text_input(&initial).await.ok()?.as_string() }).await
    }
}

#[wasm_bindgen(js_name = packJ2meSuite)]
pub fn pack_j2me_suite(jad_filename: &str, jad: &[u8], jar_filename: &str, jar: &[u8]) -> Result<Vec<u8>, JsError> {
    wie::pack_j2me_suite(jad_filename, jad, jar_filename, jar).map_err(|error| JsError::new(&error.to_string()))
}

#[wasm_bindgen]
pub struct WieWeb {
    emulator: Box<dyn Emulator>,
    audio_player: AudioPlayer,
    host: Option<WasmHost>,
    exited: Arc<AtomicBool>,
    should_redraw: Arc<AtomicBool>,
    key_events: HashMap<KeyCode, f64>,
}

impl Drop for WieWeb {
    fn drop(&mut self) {
        // Runtime tasks can retain platform references after the view closes.
        self.audio_player.dispose();
    }
}

#[wasm_bindgen]
pub struct ImportedAppMetadata {
    id: String,
    title: String,
    icon: Vec<u8>,
}

#[wasm_bindgen]
impl ImportedAppMetadata {
    #[wasm_bindgen(getter)]
    pub fn id(&self) -> String {
        self.id.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn title(&self) -> String {
        self.title.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn icon(&self) -> Vec<u8> {
        self.icon.clone()
    }
}

// The frontend tells a damaged app archive, which the user must replace, apart from loader failures by the `WieError` variant name.
fn app_load_error(error: anyhow::Error) -> JsValue {
    let js_error = js_sys::Error::new(&error.to_string());
    if let Some(WieError::DamagedArchive(_)) = error.downcast_ref() {
        js_error.set_name("DamagedArchive");
    }
    js_error.into()
}

#[wasm_bindgen(js_name = extractAppMetadata)]
pub fn extract_app_metadata(filename: &str, buf: &[u8]) -> Result<ImportedAppMetadata, JsValue> {
    let file_type = wie::determine_file_type(filename, buf).map_err(app_load_error)?;
    let metadata = wie::extract_app_metadata(filename, buf, file_type).map_err(app_load_error)?;
    Ok(ImportedAppMetadata {
        id: metadata.id,
        title: metadata.title,
        icon: metadata.icon.unwrap_or_default(),
    })
}

#[wasm_bindgen(js_name = appPlatform)]
pub fn app_platform(filename: &str, buf: &[u8]) -> Result<String, JsValue> {
    let file_type = wie::determine_file_type(filename, buf).map_err(app_load_error)?;
    Ok(file_type.name().into())
}

#[wasm_bindgen(js_name = validateAdditionalArchive)]
pub fn validate_additional_archive(app_filename: &str, buf: &[u8]) -> Result<(), JsError> {
    wie::validate_additional_archive(app_filename, buf).map_err(|error| JsError::new(&error.to_string()))
}

#[wasm_bindgen]
impl WieWeb {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        filename: &str,
        buf: &[u8],
        additional_archives: Vec<Uint8Array>,
        canvas: HtmlCanvasElement,
        font_data: Vec<u8>,
        audio_player: AudioPlayer,
        external_waker: js_sys::Function,
        host: Option<WasmHost>,
    ) -> Result<WieWeb, JsValue> {
        (|| {
            let should_redraw = Arc::new(AtomicBool::new(true));
            let exited = Arc::new(AtomicBool::new(false));
            let window = WindowImpl::new(canvas, should_redraw.clone());
            let font = Font::try_from_vec(font_data)?;
            let platform = Box::new(WieWebPlatform::new(
                window,
                font,
                audio_player.clone(),
                host.clone(),
                exited.clone(),
                external_waker,
            ));
            let options = Options {
                aot: Some(Box::new(aot::WasmExecutor::default())),
                ..Default::default()
            };

            let additional_archives = additional_archives.into_iter().map(|archive| archive.to_vec()).collect();
            let emulator = wie::load_emulator(filename, buf.to_vec(), additional_archives, platform, options)?;

            anyhow::Ok(Self {
                emulator,
                audio_player,
                host,
                exited,
                should_redraw,
                key_events: HashMap::new(),
            })
        })()
        .map_err(app_load_error)
    }

    pub fn is_preparing(&self) -> bool {
        self.emulator.is_preparing()
    }

    pub fn is_exited(&self) -> bool {
        self.exited.load(Ordering::SeqCst)
    }

    /// Queues the per-frame redraw request and key repeats; returns whether any event was queued.
    pub fn frame(&mut self) -> bool {
        let mut queued = false;
        if self.should_redraw.swap(false, Ordering::SeqCst) {
            self.emulator.handle_event(Event::Redraw);
            queued = true;
        }

        let millis = self.host.as_ref().map_or_else(js_sys::Date::now, WasmHost::now);

        for (key, key_millis) in self.key_events.iter_mut() {
            if millis - *key_millis > 100.0 {
                self.emulator.handle_event(Event::Keyrepeat(*key));
                *key_millis = millis;
                queued = true;
            }
        }

        queued
    }

    /// Runs one tick and returns the milliseconds until the emulator next needs one: 0 while a task is ready,
    /// or `None` until a task is woken.
    pub fn tick(&mut self) -> Result<Option<f64>, JsError> {
        let next = self.emulator.tick().map_err(|e| JsError::new(&e.to_string()))?;
        let millis = self.host.as_ref().map_or_else(js_sys::Date::now, WasmHost::now);

        Ok(match next {
            NextTick::Ready => Some(0.0),
            NextTick::At(until) => Some((until.raw() as f64 - millis).max(0.0)),
            NextTick::Idle => None,
        })
    }

    /// Takes the guest state at the fault behind an error of `tick`, as a ZIP archive.
    pub fn take_fault_dump(&mut self) -> Result<Option<Vec<u8>>, JsError> {
        self.emulator
            .take_fault_dump()
            .map(create_zip)
            .transpose()
            .map_err(|error| JsError::new(&error.to_string()))
    }

    pub fn key_down(&mut self, key: String) -> Result<(), JsError> {
        let millis = self.host.as_ref().map_or_else(js_sys::Date::now, WasmHost::now);
        let key = KeyCode::parse(&key);

        self.emulator.handle_event(Event::Keydown(key));
        self.key_events.insert(key, millis);

        Ok(())
    }

    pub fn key_up(&mut self, key: String) -> Result<(), JsError> {
        let key = KeyCode::parse(&key);

        self.emulator.handle_event(Event::Keyup(key));
        self.key_events.remove(&key);

        Ok(())
    }
}

#[wasm_bindgen(start)]
pub fn start() {
    extern crate std;
    use std::panic;

    panic::set_hook(Box::new(|info| record_panic(&info.to_string())));

    let fmt_layer = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_timer(UtcTime::rfc_3339())
        .with_writer(MakeConsoleWriter)
        .with_filter(LevelFilter::INFO);

    tracing_subscriber::registry().with(fmt_layer).init();
}
