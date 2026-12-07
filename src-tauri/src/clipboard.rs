//! Clipboard monitor: a copied download link opens the add dialog (works without the extension).

use crate::state::AppState;
use serde_json::json;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;

const POLL: Duration = Duration::from_millis(800);
const MAX_LEN: usize = 4096;

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last: Option<String> = None;
        let mut primed = false;
        loop {
            std::thread::sleep(POLL);
            let settings = app.state::<AppState>().settings();
            if !settings.clipboard_monitor {
                primed = false;
                continue;
            }
            let Ok(text) = app.clipboard().read_text() else {
                continue;
            };
            // Ignore whatever was copied before the monitor was (re)enabled.
            if !primed || last.as_deref() == Some(text.as_str()) {
                last = Some(text);
                primed = true;
                continue;
            }
            last = Some(text.clone());
            let Some(url) = download_url(&text, &settings.browser.extensions) else {
                continue;
            };
            let state = app.state::<AppState>();
            if state.manager.list().iter().any(|r| r.url == url) {
                continue;
            }
            crate::show_main_window(&app);
            let _ = app.emit("external-add", json!({ "url": url, "source": "clipboard" }));
        }
    });
}

/// A single http(s) link whose file extension is in the capture list.
pub fn download_url(text: &str, extensions: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.len() > MAX_LEN || text.contains(char::is_whitespace) {
        return None;
    }
    let url = inetfast_core::http::validate_url(text).ok()?;
    let last = url.path_segments()?.next_back()?;
    let (_, ext) = last.rsplit_once('.')?;
    let ext = ext.to_ascii_lowercase();
    extensions.split(' ').any(|e| !e.is_empty() && e == ext).then(|| url.to_string())
}

#[cfg(test)]
mod tests {
    use super::download_url;

    const EXTS: &str = "iso mp4 zip";

    #[test]
    fn accepts_download_links() {
        assert!(download_url("https://ex.com/a/file.ZIP", EXTS).is_some());
        assert!(download_url("  http://ex.com/v.mp4?token=1  ", EXTS).is_some());
    }

    #[test]
    fn rejects_other_text() {
        for t in [
            "https://ex.com/page.html",
            "https://ex.com/",
            "ftp://ex.com/a.zip",
            "see https://ex.com/a.zip",
            "a.zip",
            "",
        ] {
            assert!(download_url(t, EXTS).is_none(), "{t}");
        }
        assert!(download_url("https://ex.com/a.zip", "").is_none());
    }
}
