use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Sender},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::Result;
use futures::{
    FutureExt,
    channel::oneshot,
    future::{BoxFuture, Shared},
    lock::Mutex as AsyncMutex,
};
use sentry::protocol::Context;
use serde::Serialize;
use tauri::{AppHandle, Manager, State, ipc::Channel};

use wie::determine_file_type;
use wie_backend::Instant as GuestInstant;
use wie_util::WieError;

use crate::{
    library::{Library, LibraryApp},
    settings::{Settings, SettingsStore},
    store::{self, Store},
};

#[cfg(not(target_os = "ios"))]
use crate::screen::NativeView;

use platform::{Command, StartedApp};

#[cfg_attr(target_os = "ios", path = "runtime/ios.rs")]
#[cfg_attr(not(target_os = "ios"), path = "runtime/native.rs")]
pub(crate) mod platform;

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum SessionEvent {
    #[cfg(not(target_os = "ios"))]
    Ready,
    #[cfg(target_os = "ios")]
    Lifecycle {
        suspended: bool,
        #[serde(rename = "guestTimeMs")]
        guest_time_ms: u64,
    },
    #[cfg(not(target_os = "ios"))]
    #[serde(rename = "textInput")]
    TextInput {
        initial: String,
    },
    Warning {
        message: String,
    },
    Stopped {
        failed: bool,
    },
}

// Serialized like a JS `Error`, so the frontend can tell a damaged app archive, which the user must replace, apart by its name.
#[derive(Serialize)]
#[serde(tag = "name", content = "message")]
pub enum CommandError {
    #[serde(rename = "DamagedArchiveError")]
    DamagedArchive(String),
    #[serde(rename = "Error")]
    Other(String),
}

impl From<String> for CommandError {
    fn from(message: String) -> Self {
        Self::Other(message)
    }
}

impl From<anyhow::Error> for CommandError {
    fn from(error: anyhow::Error) -> Self {
        match error.downcast_ref() {
            Some(WieError::DamagedArchive(_)) => Self::DamagedArchive(error.to_string()),
            _ => Self::Other(error.to_string()),
        }
    }
}

type Completion = Shared<BoxFuture<'static, ()>>;

struct Session {
    id: u64,
    app_id: String,
    commands: Option<Sender<Command>>,
    completion: Completion,
}

impl Session {
    fn stop(&mut self) -> Completion {
        // Taking the sender closes admission before the ordered stop is enqueued.
        if let Some(commands) = self.commands.take() {
            let _ = commands.send(Command::Stop);
        }
        self.completion.clone()
    }
}

struct Runtime {
    session: Option<Session>,
    next_id: u64,
    stop_generation: u64,
    #[cfg(mobile)]
    suspended: bool,
}

pub struct AppState {
    store: Store,
    library: Arc<Mutex<Library>>,
    settings: AsyncMutex<SettingsStore>,
    #[cfg(not(target_os = "ios"))]
    view: NativeView,
    runtime: Mutex<Runtime>,
}

impl AppState {
    pub fn new(app: AppHandle, root: PathBuf, #[cfg(not(target_os = "ios"))] view: NativeView) -> Result<Self> {
        let store = store::open(&root)?;
        Ok(Self {
            runtime: Mutex::new(Runtime {
                session: None,
                next_id: 1,
                stop_generation: 0,
                #[cfg(mobile)]
                suspended: false,
            }),
            library: Arc::new(Mutex::new(Library::new(root)?)),
            settings: AsyncMutex::new(SettingsStore::new(app)),
            store,
            #[cfg(not(target_os = "ios"))]
            view,
        })
    }

    pub fn stop_app(&self) -> Option<Completion> {
        let mut runtime = self.runtime.lock().unwrap();
        // A reload can interrupt a launch before it registers its session.
        runtime.stop_generation += 1;
        runtime.session.as_mut().map(Session::stop)
    }

    #[cfg(mobile)]
    pub fn suspend(&self, paused: bool) {
        let mut runtime = self.runtime.lock().unwrap();
        runtime.suspended = paused;
        if let Some(session) = &runtime.session
            && let Some(commands) = &session.commands
        {
            let _ = commands.send(Command::Suspend(paused));
        }
    }
}

#[tauri::command]
pub fn runtime_kind() -> &'static str {
    if cfg!(target_os = "ios") { "wasm" } else { "native" }
}

#[tauri::command]
pub async fn list_apps(state: State<'_, AppState>) -> Result<Vec<LibraryApp>, String> {
    let library = state.library.clone();
    tauri::async_runtime::spawn_blocking(move || library.lock().unwrap().list())
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn import_app(state: State<'_, AppState>, filename: String, bytes: Vec<u8>) -> Result<(), CommandError> {
    let library = state.library.clone();
    tauri::async_runtime::spawn_blocking(move || library.lock().unwrap().import(&filename, &bytes))
        .await
        .map_err(|error| error.to_string())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn pack_j2me_suite(jad_filename: String, jad: Vec<u8>, jar_filename: String, jar: Vec<u8>) -> Result<Vec<u8>, String> {
    wie::pack_j2me_suite(&jad_filename, &jad, &jar_filename, &jar).map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn install_additional_archive(state: State<'_, AppState>, id: String, filename: String, bytes: Vec<u8>) -> Result<(), String> {
    let library = state.library.clone();
    tauri::async_runtime::spawn_blocking(move || library.lock().unwrap().install_additional_archive(&id, &filename, &bytes))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn delete_app(app: AppHandle, id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut library = state.library.lock().unwrap();
        if state.runtime.lock().unwrap().session.as_ref().is_some_and(|session| session.app_id == id) {
            return Err("Cannot delete a running app".into());
        }
        library.delete(&id).map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn delete_app_storage(app: AppHandle, id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        // Session registration holds the library lock, so the app cannot start while its storage is deleted.
        let _library = state.library.lock().unwrap();
        if state.runtime.lock().unwrap().session.as_ref().is_some_and(|session| session.app_id == id) {
            return Err("Cannot delete the storage of a running app".into());
        }
        store::delete_app_storage(&state.store, &id).map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn read_settings(state: State<'_, AppState>) -> Result<Settings, String> {
    state.settings.lock().await.read().await.map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn write_settings(state: State<'_, AppState>, settings: Settings) -> Result<(), String> {
    let store = state.settings.lock().await;
    let volumes = Command::Volumes(settings.midi_volume, settings.pcm_volume);
    store.write(settings).await.map_err(|error| error.to_string())?;
    if let Some(session) = &state.runtime.lock().unwrap().session
        && let Some(commands) = &session.commands
    {
        let _ = commands.send(volumes);
    }
    Ok(())
}

#[tauri::command]
pub async fn start_app(app: AppHandle, state: State<'_, AppState>, id: String, events: Channel<SessionEvent>) -> Result<Option<StartedApp>, CommandError> {
    let (stop_generation, stopping) = {
        let runtime = state.runtime.lock().unwrap();
        let stopping = runtime
            .session
            .as_ref()
            .filter(|session| session.commands.is_none())
            .map(|session| session.completion.clone());
        (runtime.stop_generation, stopping)
    };
    // Native view cleanup needs the UI thread, so wait here instead of in the page load hook.
    if let Some(completion) = stopping {
        completion.await;
    }
    let (started_app, startup, completion) = {
        let settings_store = state.settings.lock().await;
        let settings = settings_store.read().await.map_err(|error| error.to_string())?;
        tauri::async_runtime::spawn_blocking(move || {
            let state = app.state::<AppState>();
            // Library operations serialize deletion with session registration without blocking input.
            let library = state.library.lock().unwrap();
            if state.runtime.lock().unwrap().session.is_some() {
                return Err(CommandError::Other("An app is already running".to_owned()));
            }
            let (metadata, bytes) = library.read_archive(&id).map_err(|error| error.to_string())?;
            let additional_archives = library.read_additional_archives(&id).map_err(|error| error.to_string())?;
            let platform = determine_file_type(&metadata.filename, &bytes)?.name();
            let app_id = metadata.id.clone();
            let app_context = Context::Other(
                [
                    ("id".into(), metadata.id.into()),
                    ("title".into(), metadata.title.into()),
                    ("filename".into(), metadata.filename.clone().into()),
                ]
                .into_iter()
                .collect(),
            );
            let mut runtime = state.runtime.lock().unwrap();
            if runtime.stop_generation != stop_generation {
                return Err("App session has stopped".to_owned());
            }
            let session_id = runtime.next_id;
            runtime.next_id += 1;
            let (sender, receiver) = mpsc::channel();
            let (started, startup) = oneshot::channel();
            let initialized = Arc::new(AtomicBool::new(false));
            let (started_app, worker) = SessionWorker {
                app: app.clone(),
                store: state.store.clone(),
                settings,
                events: events.clone(),
                initialized: initialized.clone(),
                #[cfg(mobile)]
                suspended: runtime.suspended,
            }
            .prepare(session_id, metadata.filename, bytes, additional_archives);
            let worker = tauri::async_runtime::spawn_blocking(move || {
                sentry::with_scope(
                    |scope| {
                        scope.set_context("emulated_app", app_context);
                        // Stack-only grouping merges unrelated apps that fail in the same host frames.
                        scope.set_fingerprint(Some(&["{{ default }}", platform, &app_id]));
                    },
                    || {
                        if let Err(error) = worker.run(receiver, started) {
                            sentry::integrations::anyhow::capture_anyhow(&error);
                            true
                        } else {
                            false
                        }
                    },
                )
            });
            #[cfg(not(target_os = "ios"))]
            let view = state.view.clone();
            let app = app.clone();
            let completion = async move {
                // Panics are captured by the Rust Sentry hook before the worker joins.
                let failed = worker.await.unwrap_or(true);
                #[cfg(not(target_os = "ios"))]
                let failed = match view.set_playing(false) {
                    Ok(()) => failed,
                    Err(error) => {
                        sentry::integrations::anyhow::capture_anyhow(&error);
                        true
                    }
                };
                let state = app.state::<AppState>();
                state.runtime.lock().unwrap().session = None;
                if initialized.load(Ordering::Acquire) {
                    let _ = events.send(SessionEvent::Stopped { failed });
                }
            }
            .boxed()
            .shared();
            runtime.session = Some(Session {
                id: session_id,
                app_id: id,
                commands: Some(sender),
                completion: completion.clone(),
            });
            Ok((started_app, startup, completion))
        })
        .await
        .map_err(|error| error.to_string())??
    };
    tauri::async_runtime::spawn(completion.clone());
    if startup.await.is_err() {
        completion.await;
        return Ok(None);
    }
    Ok(Some(started_app))
}

#[tauri::command]
pub async fn stop_app(state: State<'_, AppState>, session_id: u64) -> Result<(), String> {
    let completion = {
        let mut runtime = state.runtime.lock().unwrap();
        runtime.session.as_mut().filter(|session| session.id == session_id).map(Session::stop)
    };
    if let Some(completion) = completion {
        completion.await;
    }
    Ok(())
}

struct Clock {
    origin: Instant,
    epoch: u64,
    paused_at: Option<Instant>,
    paused_duration: Duration,
}

impl Clock {
    fn new() -> Result<Self> {
        Ok(Self {
            origin: Instant::now(),
            epoch: SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64,
            paused_at: None,
            paused_duration: Duration::ZERO,
        })
    }

    fn now(&self) -> GuestInstant {
        let elapsed = self.paused_at.unwrap_or_else(Instant::now).duration_since(self.origin) - self.paused_duration;
        GuestInstant::from_epoch_millis(self.epoch + elapsed.as_millis() as u64)
    }

    #[cfg(any(mobile, test))]
    fn set_paused(&mut self, paused: bool) {
        if paused {
            self.paused_at.get_or_insert_with(Instant::now);
        } else if let Some(since) = self.paused_at.take() {
            self.paused_duration += since.elapsed();
        }
    }
}

struct SessionWorker {
    app: AppHandle,
    store: Store,
    settings: Settings,
    events: Channel<SessionEvent>,
    initialized: Arc<AtomicBool>,
    #[cfg(mobile)]
    suspended: bool,
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::Clock;

    #[test]
    fn guest_clock_excludes_background_time() {
        let mut clock = Clock::new().unwrap();
        clock.set_paused(true);
        let before = clock.now().raw();
        clock.set_paused(true);
        assert_eq!(clock.now().raw(), before);
        let suspended = Duration::from_secs(20);
        clock.origin -= suspended;
        clock.paused_at = Some(Instant::now() - suspended);
        clock.set_paused(false);
        assert!(clock.now().raw() < clock.epoch + 1000);
        assert!(clock.paused_duration >= suspended);
        let duration = clock.paused_duration;
        clock.set_paused(false);
        assert_eq!(clock.paused_duration, duration);
    }
}
