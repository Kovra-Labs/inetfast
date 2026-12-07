//! Shared constants and per-user paths (also used by the native host, outside Tauri).

use std::path::PathBuf;

pub const IDENTIFIER: &str = "com.inetfast.desktop";
/// Dev builds keep their settings and history apart from an installed release.
const DIR_NAME: &str = if cfg!(debug_assertions) {
    "com.inetfast.desktop.dev"
} else {
    IDENTIFIER
};

/// Dev builds (`cargo run` / `cargo tauri dev`) only run: they never register themselves
/// with browsers or the login session unless asked from the UI.
pub const IS_DEV: bool = cfg!(debug_assertions);
pub const HOST_NAME: &str = "com.inetfast.host";
pub const CHROME_EXTENSION_ID: &str = "aogljnobbcjoleemlkppgebbpnkhhimj";
pub const FIREFOX_EXTENSION_ID: &str = "inetfast@inetfast.app";
/// Listing page on addons.mozilla.org (slug set in .github/amo-metadata.json).
pub const FIREFOX_ADDON_URL: &str = "https://addons.mozilla.org/firefox/addon/inetfast-integration/";

pub fn config_dir() -> PathBuf {
    dirs::config_dir().unwrap_or_else(std::env::temp_dir).join(DIR_NAME)
}

pub fn data_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(std::env::temp_dir).join(DIR_NAME)
}

pub fn settings_file() -> PathBuf {
    config_dir().join("settings.json")
}

pub fn bridge_file() -> PathBuf {
    config_dir().join("bridge.json")
}

pub fn extension_seen_file() -> PathBuf {
    data_dir().join("extension-seen.json")
}

/// Stable copy of the bundled extension for "Load unpacked" (an AppImage mount path changes every run).
pub fn extension_copy_dir() -> PathBuf {
    data_dir().join("extension")
}

pub fn downloads_file() -> PathBuf {
    data_dir().join("downloads.json")
}

pub fn default_download_dir() -> PathBuf {
    dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
        .unwrap_or_else(std::env::temp_dir)
        .join("iNetFast")
}

/// Path browsers should launch: the AppImage itself when running from one.
pub fn launcher_exe() -> std::io::Result<PathBuf> {
    if let Some(p) = std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file()) {
        return Ok(p);
    }
    std::env::current_exe()
}
