use crate::integration::{self, BrowserStatus};
use crate::settings::AppSettings;
use crate::state::AppState;
use inetfast_core::http::ProbeInfo;
use inetfast_core::{AddRequest, DownloadRecord, Status};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_opener::OpenerExt;

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddArgs {
    pub url: String,
    pub file_name: Option<String>,
    pub save_dir: Option<String>,
    pub connections: Option<u8>,
    pub start: Option<bool>,
    /// Id from an "external-add" event (browser request headers).
    pub pending_id: Option<String>,
}

#[tauri::command]
pub fn list_downloads(state: State<'_, AppState>) -> Vec<DownloadRecord> {
    state.manager.list()
}

#[tauri::command]
pub fn add_downloads(state: State<'_, AppState>, items: Vec<AddArgs>) -> CmdResult<Vec<DownloadRecord>> {
    if items.is_empty() || items.len() > 500 {
        return Err("Provide between 1 and 500 URLs".into());
    }
    let mut out = Vec::new();
    for a in items {
        let meta = a.pending_id.as_deref().and_then(|id| state.take_pending(id)).unwrap_or_default();
        let save_dir = a.save_dir.filter(|d| !d.trim().is_empty()).map(PathBuf::from);
        let req = AddRequest {
            url: a.url,
            file_name: a.file_name,
            save_dir,
            connections: a.connections,
            meta,
            start: a.start.unwrap_or(true),
        };
        out.push(state.manager.add(req).map_err(err)?);
    }
    Ok(out)
}

#[tauri::command]
pub fn discard_pending(state: State<'_, AppState>, pending_id: String) {
    state.take_pending(&pending_id);
}

#[tauri::command]
pub async fn probe_url(state: State<'_, AppState>, url: String, pending_id: Option<String>) -> CmdResult<ProbeInfo> {
    let meta = pending_id.and_then(|id| state.peek_pending(&id)).unwrap_or_default();
    state.manager.probe(&url, &meta).await.map_err(err)
}

#[tauri::command]
pub fn pause(state: State<'_, AppState>, ids: Vec<String>) -> CmdResult<()> {
    ids.iter().try_for_each(|id| state.manager.pause(id)).map_err(err)
}

#[tauri::command]
pub fn resume(state: State<'_, AppState>, ids: Vec<String>) -> CmdResult<()> {
    ids.iter().try_for_each(|id| state.manager.resume(id)).map_err(err)
}

#[tauri::command]
pub fn pause_all(state: State<'_, AppState>) {
    state.manager.pause_all();
}

#[tauri::command]
pub fn resume_all(state: State<'_, AppState>) {
    state.manager.resume_all();
}

#[tauri::command]
pub async fn remove(state: State<'_, AppState>, ids: Vec<String>, delete_file: bool) -> CmdResult<()> {
    for id in ids {
        state.manager.remove(&id, delete_file).await.map_err(err)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn restart(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    state.manager.restart(&id).await.map_err(err)
}

#[tauri::command]
pub fn clear_completed(state: State<'_, AppState>) {
    state.manager.clear_completed();
}

fn completed_path(state: &AppState, id: &str) -> CmdResult<PathBuf> {
    let rec = state.manager.get(id).ok_or("Download not found")?;
    if rec.status != Status::Completed {
        return Err("Download is not finished yet".into());
    }
    let p = rec.target_path();
    if !p.exists() {
        return Err("File was moved or deleted".into());
    }
    Ok(p)
}

#[tauri::command]
pub fn open_file(app: AppHandle, state: State<'_, AppState>, id: String) -> CmdResult<()> {
    let p = completed_path(&state, &id)?;
    app.opener().open_path(p.to_string_lossy(), None::<&str>).map_err(err)
}

#[tauri::command]
pub fn show_in_folder(app: AppHandle, state: State<'_, AppState>, id: String) -> CmdResult<()> {
    let rec = state.manager.get(&id).ok_or("Download not found")?;
    let p = rec.target_path();
    if p.exists() {
        app.opener().reveal_item_in_dir(p).map_err(err)
    } else {
        std::fs::create_dir_all(&rec.save_dir).map_err(err)?;
        app.opener().open_path(rec.save_dir.to_string_lossy(), None::<&str>).map_err(err)
    }
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppSettings {
    state.settings()
}

#[tauri::command]
pub fn save_settings(app: AppHandle, state: State<'_, AppState>, settings: AppSettings) -> CmdResult<AppSettings> {
    let s = settings.sanitized();
    std::fs::create_dir_all(&s.engine.download_dir).map_err(|_| "Cannot create the download folder")?;
    state.manager.set_config(s.engine.clone()).map_err(err)?;
    s.save().map_err(err)?;
    if !crate::paths::IS_DEV {
        let autolaunch = app.autolaunch();
        let _ = if s.autostart { autolaunch.enable() } else { autolaunch.disable() };
        // Keep the browser allow-list in sync with settings.
        let _ = integration::register(&s);
    }
    let language_changed = state.settings().language != s.language;
    state.set_settings(s.clone());
    if language_changed {
        crate::tray::refresh_menu(&app);
    }
    let _ = app.emit("settings-changed", &s);
    Ok(s)
}

#[tauri::command]
pub fn reset_settings(app: AppHandle, state: State<'_, AppState>) -> CmdResult<AppSettings> {
    save_settings(app, state, AppSettings::default())
}

#[tauri::command]
pub fn browser_status() -> Vec<BrowserStatus> {
    integration::status()
}

#[tauri::command]
pub fn register_browsers(state: State<'_, AppState>) -> CmdResult<Vec<BrowserStatus>> {
    integration::register(&state.settings())
}

#[tauri::command]
pub fn unregister_browsers() -> CmdResult<Vec<BrowserStatus>> {
    integration::unregister()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: &'static str,
    os: &'static str,
    chrome_extension_id: &'static str,
    extension_dir: Option<String>,
    firefox_addon_url: &'static str,
    config_dir: String,
}

/// The extension shipped with the app (resources); dev builds use the repo folder.
fn bundled_extension_dir(app: &AppHandle) -> Option<PathBuf> {
    if cfg!(debug_assertions) {
        let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../extension");
        return d.join("manifest.json").exists().then_some(d);
    }
    let d = app.path().resource_dir().ok()?.join("extension");
    d.join("manifest.json").exists().then_some(d)
}

/// Copy the bundled extension to a stable per-user folder for "Load unpacked".
pub fn sync_extension_copy(app: &AppHandle) {
    if cfg!(debug_assertions) {
        return;
    }
    let Some(src) = bundled_extension_dir(app) else {
        return;
    };
    if let Err(e) = copy_dir(&src, &crate::paths::extension_copy_dir()) {
        log::warn!("cannot copy browser extension: {e}");
    }
}

fn copy_dir(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let target = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn extension_dir(app: &AppHandle) -> Option<String> {
    let copy = crate::paths::extension_copy_dir();
    let dir = if !cfg!(debug_assertions) && copy.join("manifest.json").exists() {
        copy
    } else {
        bundled_extension_dir(app)?
    };
    dir.canonicalize()
        .ok()
        .map(|d| d.to_string_lossy().trim_start_matches(r"\\?\").to_string())
}

#[tauri::command]
pub fn app_info(app: AppHandle) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        os: std::env::consts::OS,
        chrome_extension_id: crate::paths::CHROME_EXTENSION_ID,
        extension_dir: extension_dir(&app),
        firefox_addon_url: crate::paths::FIREFOX_ADDON_URL,
        config_dir: crate::paths::config_dir().to_string_lossy().into_owned(),
    }
}

#[tauri::command]
pub fn open_extension_dir(app: AppHandle) -> CmdResult<()> {
    let dir = extension_dir(&app).ok_or("Extension folder not found")?;
    app.opener().open_path(dir, None::<&str>).map_err(err)
}

#[tauri::command]
pub fn extension_status(state: State<'_, AppState>) -> crate::extension_status::ExtensionSeen {
    state.extensions.get()
}

#[tauri::command]
pub fn open_firefox_addon(app: AppHandle) -> CmdResult<()> {
    app.opener().open_url(crate::paths::FIREFOX_ADDON_URL, None::<&str>).map_err(err)
}

#[tauri::command]
pub fn changelog(state: State<'_, AppState>) -> String {
    crate::changelog::full(&state.settings().language)
}

#[derive(Serialize)]
pub struct WhatsNew {
    version: &'static str,
    notes: String,
}

/// Notes for this version when it runs for the first time after an update (None on a fresh install).
#[tauri::command]
pub fn whats_new(state: State<'_, AppState>) -> Option<WhatsNew> {
    let version = env!("CARGO_PKG_VERSION");
    let mut s = state.settings();
    if s.last_run_version == version {
        return None;
    }
    let updated = !s.last_run_version.is_empty() || s.onboarding_done;
    s.last_run_version = version.to_string();
    let _ = s.save();
    let lang = s.language.clone();
    state.set_settings(s);
    if !updated {
        return None;
    }
    crate::changelog::for_version(&lang, version).map(|notes| WhatsNew { version, notes })
}

#[tauri::command]
pub fn finish_onboarding(state: State<'_, AppState>) -> CmdResult<()> {
    let mut s = state.settings();
    s.onboarding_done = true;
    s.save().map_err(err)?;
    state.set_settings(s);
    Ok(())
}
