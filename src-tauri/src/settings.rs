use crate::paths;
use inetfast_core::store::write_private_atomic;
use inetfast_core::EngineConfig;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BrowserSettings {
    /// Capture downloads started in the browser.
    pub capture: bool,
    /// Show the "add download" dialog instead of starting immediately.
    pub show_dialog: bool,
    /// Extensions to capture, space separated (lowercase, no dots).
    pub extensions: String,
    /// Ignore smaller files (KiB, 0 = no minimum). Unknown sizes are captured.
    pub min_size_kib: u64,
    /// Additional Chromium extension IDs allowed to talk to the app.
    pub extra_extension_ids: Vec<String>,
}

pub const DEFAULT_EXTENSIONS: &str = "3gp 7z aac apk appimage avi bin bz2 deb dmg doc docx epub exe flac flv gz iso m4a m4v mkv mov mp3 mp4 mpeg mpg msi ogg pdf pkg ppt pptx rar rpm run tar tgz ts wav webm wma wmv xls xlsx xz zip zst";

impl Default for BrowserSettings {
    fn default() -> Self {
        Self {
            capture: true,
            show_dialog: false,
            extensions: DEFAULT_EXTENSIONS.to_string(),
            min_size_kib: 0,
            extra_extension_ids: Vec::new(),
        }
    }
}

pub const SETTINGS_VERSION: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// Schema version, used to migrate older settings files.
    #[serde(default)]
    pub version: u32,
    pub engine: EngineConfig,
    /// "system" | "light" | "dark"
    pub theme: String,
    /// UI language: "en" | "id".
    pub language: String,
    /// App version that last ran; a change shows "What's new".
    pub last_run_version: String,
    pub close_to_tray: bool,
    pub start_minimized: bool,
    pub autostart: bool,
    pub notify_on_complete: bool,
    pub resume_on_start: bool,
    pub auto_check_updates: bool,
    /// Offer copied download links in the add dialog.
    pub clipboard_monitor: bool,
    /// First-run browser setup guide was confirmed.
    pub onboarding_done: bool,
    pub browser: BrowserSettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            engine: EngineConfig {
                download_dir: paths::default_download_dir(),
                ..Default::default()
            },
            theme: "system".into(),
            language: "en".into(),
            last_run_version: String::new(),
            close_to_tray: true,
            start_minimized: false,
            autostart: false,
            notify_on_complete: true,
            resume_on_start: false,
            auto_check_updates: true,
            clipboard_monitor: true,
            onboarding_done: false,
            browser: BrowserSettings::default(),
        }
    }
}

impl AppSettings {
    pub fn load() -> Self {
        let Some(mut s) = std::fs::read(paths::settings_file())
            .ok()
            .and_then(|b| serde_json::from_slice::<AppSettings>(&b).ok())
        else {
            return Self::default().sanitized();
        };
        if s.migrate() {
            let _ = s.save();
        }
        s.sanitized()
    }

    /// Upgrade settings written by older versions; returns true when something changed.
    fn migrate(&mut self) -> bool {
        if self.version >= SETTINGS_VERSION {
            return false;
        }
        if self.version < 2 {
            // v2: browser downloads start in the app right away; the dialog is opt-in.
            self.browser.show_dialog = false;
        }
        self.version = SETTINGS_VERSION;
        true
    }

    pub fn save(&self) -> std::io::Result<()> {
        let data = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        write_private_atomic(&paths::settings_file(), &data)
    }

    /// Validate everything coming from the UI or disk.
    pub fn sanitized(mut self) -> Self {
        self.version = SETTINGS_VERSION;
        self.engine = self.engine.sanitized();
        if !self.engine.download_dir.is_absolute() {
            self.engine.download_dir = paths::default_download_dir();
        }
        if !matches!(self.theme.as_str(), "system" | "light" | "dark") {
            self.theme = "system".into();
        }
        if !crate::i18n::LANGUAGES.contains(&self.language.as_str()) {
            self.language = "en".into();
        }
        let mut exts: Vec<String> = self
            .browser
            .extensions
            .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
            .map(|e| e.trim_start_matches('.').to_ascii_lowercase())
            .filter(|e| !e.is_empty() && e.len() <= 16 && e.chars().all(|c| c.is_ascii_alphanumeric()))
            .collect();
        exts.sort();
        exts.dedup();
        self.browser.extensions = exts.join(" ");
        self.browser.extra_extension_ids = self
            .browser
            .extra_extension_ids
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| is_chrome_extension_id(s))
            .take(16)
            .collect();
        self
    }
}

pub fn is_chrome_extension_id(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

/// The subset of settings the browser extension needs.
pub fn capture_config(s: &AppSettings) -> serde_json::Value {
    serde_json::json!({
        "capture": s.browser.capture,
        "extensions": s.browser.extensions.split(' ').filter(|e| !e.is_empty()).collect::<Vec<_>>(),
        "minSize": s.browser.min_size_kib * 1024,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_old_settings_to_auto_capture() {
        let mut s: AppSettings = serde_json::from_str(r#"{"browser":{"show_dialog":true}}"#).unwrap();
        assert_eq!(s.version, 0);
        assert!(s.migrate());
        assert!(!s.browser.show_dialog);
        assert_eq!(s.version, SETTINGS_VERSION);
    }

    #[test]
    fn keeps_dialog_choice_on_current_version() {
        let mut s: AppSettings =
            serde_json::from_str(&format!(r#"{{"version":{SETTINGS_VERSION},"browser":{{"show_dialog":true}}}}"#)).unwrap();
        assert!(!s.migrate());
        assert!(s.browser.show_dialog);
    }
}
