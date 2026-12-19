#[cfg(target_os = "android")]
mod android;
#[cfg(not(target_os = "ios"))]
mod aot_cache;
mod audio;
mod database;
mod filesystem;
mod library;
mod runtime;
#[cfg(not(target_os = "ios"))]
mod screen;
mod settings;
mod store;

use sentry::integrations::tracing::{BreadcrumbLayer, ErrorLayer};
use tauri::{AppHandle, Manager, RunEvent, WindowEvent, webview::PageLoadEvent};
#[cfg(desktop)]
use tauri_plugin_updater::{Result as UpdaterResult, UpdaterExt};
use tracing::Level;
use tracing_subscriber::{
    Layer,
    filter::{LevelFilter, filter_fn},
    layer::SubscriberExt,
};

use runtime::AppState;

#[tauri::command]
async fn initialize_advertising(_app: AppHandle) -> Result<&'static str, String> {
    #[cfg(mobile)]
    {
        wie_app_platform::initialize_advertising(&_app).await.map_err(|error| error.to_string())?;
        Ok(if cfg!(debug_assertions) { "adsense-test" } else { "adsense" })
    }
    #[cfg(desktop)]
    Ok("sponsor")
}

#[cfg(desktop)]
async fn update(app: AppHandle) -> UpdaterResult<()> {
    if let Some(update) = app.updater()?.check().await? {
        update.download_and_install(|_, _| {}, || {}).await?;
        app.restart();
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _guard = sentry::init((
        option_env!("SENTRY_DSN"),
        sentry::ClientOptions::new()
            .environment(option_env!("ENVIRONMENT").unwrap_or("development"))
            .release(option_env!("SENTRY_RELEASE").unwrap_or("local")),
    ));
    tracing::subscriber::set_global_default(
        tracing_subscriber::registry()
            .with(BreadcrumbLayer::new().with_filter(filter_fn(|metadata| matches!(*metadata.level(), Level::WARN | Level::INFO))))
            .with(ErrorLayer::new().with_filter(LevelFilter::ERROR)),
    )
    .expect("error while installing tracing subscriber");

    let builder = tauri::Builder::default().plugin(tauri_plugin_opener::Builder::new().open_js_links_on_click(false).build());
    #[cfg(mobile)]
    let builder = builder.plugin(wie_app_platform::init());
    builder
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle()
                    .plugin(tauri_plugin_log::Builder::default().level(log::LevelFilter::Info).build())?;
            }

            #[cfg(mobile)]
            app.handle().plugin(tauri_plugin_haptics::init())?;
            // The update manifest only describes stable releases; nightly and local builds must not be replaced by them.
            #[cfg(desktop)]
            if option_env!("ENVIRONMENT") == Some("production") {
                app.handle().plugin(tauri_plugin_updater::Builder::new().build())?;
                let app = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(error) = update(app).await {
                        tracing::warn!("Failed to update: {error}");
                    }
                });
            }
            #[cfg(not(target_os = "ios"))]
            let view = screen::NativeView::new(app.get_webview_window("main").ok_or("Main window is unavailable")?)?;
            app.manage(AppState::new(
                app.handle().clone(),
                app.path().app_data_dir()?,
                #[cfg(not(target_os = "ios"))]
                view,
            )?);
            #[cfg(target_os = "ios")]
            runtime::platform::register(app.handle())?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            initialize_advertising,
            runtime::runtime_kind,
            runtime::list_apps,
            runtime::import_app,
            runtime::pack_j2me_suite,
            runtime::install_additional_archive,
            runtime::delete_app,
            runtime::delete_app_storage,
            runtime::read_settings,
            runtime::write_settings,
            runtime::start_app,
            #[cfg(not(target_os = "ios"))]
            runtime::platform::key_event,
            #[cfg(not(target_os = "ios"))]
            runtime::platform::release_keys,
            #[cfg(not(target_os = "ios"))]
            runtime::platform::text_input,
            #[cfg(target_os = "ios")]
            runtime::platform::guest_storage,
            #[cfg(target_os = "ios")]
            runtime::platform::guest_audio,
            #[cfg(target_os = "ios")]
            runtime::platform::guest_vibrate,
            runtime::stop_app,
        ])
        .on_page_load(|webview, payload| {
            if webview.label() == "main"
                && payload.event() == PageLoadEvent::Started
                && let Some(state) = webview.try_state::<AppState>()
            {
                let _ = state.stop_app();
            }
        })
        .on_window_event(|window, event| {
            let Some(state) = window.try_state::<AppState>() else {
                return;
            };
            match event {
                #[cfg(not(target_os = "ios"))]
                WindowEvent::Focused(false) => state.release_keys(),
                #[cfg(target_os = "android")]
                WindowEvent::Suspended => state.suspend(true),
                #[cfg(target_os = "android")]
                WindowEvent::Resumed => state.suspend(false),
                WindowEvent::CloseRequested { api, .. } => {
                    if let Some(completion) = state.stop_app() {
                        api.prevent_close();
                        let window = window.clone();
                        tauri::async_runtime::spawn(async move {
                            completion.await;
                            let _ = window.close();
                        });
                    }
                }
                _ => {}
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let RunEvent::ExitRequested { api, code, .. } = event
                && let Some(state) = app.try_state::<AppState>()
                && let Some(completion) = state.stop_app()
            {
                api.prevent_exit();
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    completion.await;
                    app.exit(code.unwrap_or(0));
                });
            }
        });
}

#[cfg(all(test, desktop))]
mod tests {
    use tauri::{
        WebviewUrl, WebviewWindowBuilder,
        ipc::{CallbackFn, InvokeBody},
        test::{INVOKE_KEY, get_ipc_response, mock_builder},
        utils::config::FrontendDist,
        webview::InvokeRequest,
    };

    use crate::runtime;

    #[test]
    fn hosted_frontend_ipc_is_limited_to_the_main_webview_and_origin() {
        let app = mock_builder()
            .invoke_handler(tauri::generate_handler![runtime::runtime_kind])
            .build(tauri::generate_context!(test = true))
            .unwrap();
        let Some(FrontendDist::Url(frontend_url)) = &app.config().build.frontend_dist else {
            panic!("Expected a hosted frontend URL");
        };

        for label in ["main", "other"] {
            let webview = WebviewWindowBuilder::new(&app, label, WebviewUrl::External(frontend_url.clone()))
                .build()
                .unwrap();
            for origin in [
                "https://wie.dlunch.net/",
                "https://wie.dlunch.net/library",
                "https://wie-dev.dlunch.net/",
                "https://wie-dev.dlunch.net/library",
                "http://wie.dlunch.net/",
                "http://wie-dev.dlunch.net/",
                "https://wie.dlunch.net.example.com/",
                "https://wie-dev.dlunch.net.example.com/",
                "https://pagead2.googlesyndication.com/",
            ] {
                let response = get_ipc_response(
                    &webview,
                    InvokeRequest {
                        cmd: "runtime_kind".into(),
                        callback: CallbackFn(0),
                        error: CallbackFn(1),
                        url: origin.parse().unwrap(),
                        body: InvokeBody::default(),
                        headers: Default::default(),
                        invoke_key: INVOKE_KEY.to_string(),
                    },
                );
                if label == "main" && origin.starts_with(frontend_url.as_str()) {
                    assert_eq!(response.unwrap().deserialize::<String>().unwrap(), "native");
                } else {
                    assert!(response.unwrap_err().as_str().unwrap().contains("not allowed"), "{label}: {origin}");
                }
            }
        }
    }
}
