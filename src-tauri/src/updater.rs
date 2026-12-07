//! In-app updates from GitHub Releases (signed with the Tauri updater key).

use crate::i18n::{tr, Key};
use crate::state::AppState;
use serde::Serialize;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_updater::UpdaterExt;

const FIRST_CHECK: Duration = Duration::from_secs(10);
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Serialize, Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub current: String,
    pub notes: Option<String>,
    pub date: Option<String>,
}

fn friendly(e: impl std::fmt::Display) -> String {
    log::warn!("updater: {e}");
    "Could not check for updates. Check your connection or download the latest release manually.".into()
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    let update = app.updater().map_err(friendly)?.check().await.map_err(friendly)?;
    Ok(update.map(|u| UpdateInfo {
        version: u.version.clone(),
        current: u.current_version.clone(),
        notes: u.body.clone(),
        date: u.date.map(|d| d.to_string()),
    }))
}

/// Check at start-up and every few hours; announce each new version once.
pub fn start_auto_check(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut announced: Option<String> = None;
        tokio::time::sleep(FIRST_CHECK).await;
        loop {
            let settings = app.state::<AppState>().settings();
            if settings.auto_check_updates {
                if let Ok(Some(info)) = check_update(app.clone()).await {
                    if announced.as_deref() != Some(info.version.as_str()) {
                        announced = Some(info.version.clone());
                        let _ = app.emit("update-available", &info);
                        if settings.notify_on_complete {
                            let body = tr(&settings.language, Key::UpdateReady).replace("{}", &info.version);
                            let _ = app
                                .notification()
                                .builder()
                                .title(tr(&settings.language, Key::UpdateAvailable))
                                .body(body)
                                .show();
                        }
                    }
                }
            }
            tokio::time::sleep(CHECK_EVERY).await;
        }
    });
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let Some(update) = app.updater().map_err(friendly)?.check().await.map_err(friendly)? else {
        return Err("You already have the latest version.".into());
    };
    // Save queue state before the installer replaces the binary.
    if let Some(state) = tauri::Manager::try_state::<crate::state::AppState>(&app) {
        state.manager.flush();
    }
    let mut received: u64 = 0;
    let emitter = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                received += chunk as u64;
                let _ = emitter.emit("update-progress", serde_json::json!({ "received": received, "total": total }));
            },
            || {},
        )
        .await
        .map_err(|e| {
            log::error!("update install failed: {e}");
            "Update failed to install. Please download it manually from the releases page.".to_string()
        })?;
    app.restart();
}
