// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod changelog;
mod clipboard;
mod commands;
mod extension_status;
mod i18n;
mod integration;
mod native_host;
mod paths;
mod settings;
mod state;
mod tray;
mod updater;

use inetfast_core::{Event, Manager as DownloadManager};
use settings::AppSettings;
use state::AppState;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_notification::NotificationExt;
use tokio::sync::mpsc::UnboundedReceiver;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if native_host::is_invocation(&args) {
        native_host::run(&args);
        return;
    }
    run(args.iter().any(|a| a == "--minimized"));
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn run(minimized_arg: bool) {
    let settings = AppSettings::load();
    let start_hidden = minimized_arg || settings.start_minimized;

    let app = tauri::Builder::default()
        // Must be first: a second launch just focuses the running window.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| show_main_window(app)))
        .plugin(tauri_plugin_log::Builder::new().level(log::LevelFilter::Info).build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            let handle = app.handle().clone();
            let _ = std::fs::create_dir_all(&settings.engine.download_dir);
            let (manager, events) =
                tauri::async_runtime::block_on(async { DownloadManager::new(settings.engine.clone(), paths::downloads_file()) })?;
            app.manage(AppState::new(manager.clone(), settings.clone()));

            tauri::async_runtime::spawn(forward_events(handle.clone(), events));
            let bridge_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = bridge::start(bridge_handle).await {
                    log::error!("browser bridge failed to start: {e}");
                }
            });
            if !paths::IS_DEV {
                if let Err(e) = integration::register(&settings) {
                    log::warn!("browser registration failed: {e}");
                }
            }
            if settings.resume_on_start {
                tauri::async_runtime::spawn(async move { manager.resume_all() });
            }
            // Window/taskbar icon (dev builds have no installed .desktop icon).
            if let (Some(w), Some(icon)) = (app.get_webview_window("main"), app.default_window_icon()) {
                let _ = w.set_icon(icon.clone());
            }
            tray::create(app)?;
            commands::sync_extension_copy(&handle);
            clipboard::start(handle.clone());
            updater::start_auto_check(handle.clone());
            if !start_hidden {
                show_main_window(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let close_to_tray = window.app_handle().state::<AppState>().settings().close_to_tray;
                if close_to_tray && !tray::is_quitting() {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_downloads,
            commands::add_downloads,
            commands::discard_pending,
            commands::probe_url,
            commands::pause,
            commands::resume,
            commands::pause_all,
            commands::resume_all,
            commands::remove,
            commands::restart,
            commands::clear_completed,
            commands::open_file,
            commands::show_in_folder,
            commands::get_settings,
            commands::save_settings,
            commands::reset_settings,
            commands::browser_status,
            commands::register_browsers,
            commands::unregister_browsers,
            commands::app_info,
            commands::open_extension_dir,
            commands::extension_status,
            commands::open_firefox_addon,
            commands::finish_onboarding,
            commands::changelog,
            commands::whats_new,
            updater::check_update,
            updater::install_update,
        ])
        .build(tauri::generate_context!())
        .expect("failed to build iNetFast");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            if let Some(state) = app.try_state::<AppState>() {
                state.manager.flush();
            }
            bridge::cleanup();
        }
    });
}

/// Relay engine events to the UI and desktop notifications.
async fn forward_events(app: AppHandle, mut rx: UnboundedReceiver<Event>) {
    while let Some(ev) = rx.recv().await {
        match ev {
            Event::Upsert(rec) => {
                let _ = app.emit("download-upsert", rec);
            }
            Event::Removed(id) => {
                let _ = app.emit("download-removed", id);
            }
            Event::Progress(p) => {
                let _ = app.emit("download-progress", p);
            }
            Event::Completed(rec) => notify(&app, i18n::Key::DownloadComplete, &rec.file_name),
            Event::Failed(rec) => notify(
                &app,
                i18n::Key::DownloadFailed,
                &format!("{}: {}", rec.file_name, rec.error.unwrap_or_default()),
            ),
        }
    }
}

pub fn notify(app: &AppHandle, title: i18n::Key, body: &str) {
    let settings = app.state::<AppState>().settings();
    if settings.notify_on_complete {
        let title = i18n::tr(&settings.language, title);
        let _ = app.notification().builder().title(title).body(body).show();
    }
}
