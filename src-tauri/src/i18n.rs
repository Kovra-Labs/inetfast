//! Strings shown by the Rust side (tray menu, notifications). UI strings live in ui/js/i18n.js.

pub const LANGUAGES: &[&str] = &["en", "id"];

#[derive(Clone, Copy)]
pub enum Key {
    TrayShow,
    TrayResumeAll,
    TrayPauseAll,
    TrayQuit,
    DownloadStarted,
    DownloadComplete,
    DownloadFailed,
    UpdateAvailable,
    UpdateReady,
}

/// Translated text; `{}` in the result is replaced by the caller.
pub fn tr(lang: &str, key: Key) -> &'static str {
    use Key::*;
    let id = lang == "id";
    match key {
        TrayShow => {
            if id {
                "Tampilkan iNetFast"
            } else {
                "Show iNetFast"
            }
        }
        TrayResumeAll => {
            if id {
                "Lanjutkan semua"
            } else {
                "Resume all"
            }
        }
        TrayPauseAll => {
            if id {
                "Jeda semua"
            } else {
                "Pause all"
            }
        }
        TrayQuit => {
            if id {
                "Keluar"
            } else {
                "Quit"
            }
        }
        DownloadStarted => {
            if id {
                "Unduhan dimulai"
            } else {
                "Download started"
            }
        }
        DownloadComplete => {
            if id {
                "Unduhan selesai"
            } else {
                "Download complete"
            }
        }
        DownloadFailed => {
            if id {
                "Unduhan gagal"
            } else {
                "Download failed"
            }
        }
        UpdateAvailable => {
            if id {
                "Pembaruan tersedia"
            } else {
                "Update available"
            }
        }
        UpdateReady => {
            if id {
                "iNetFast {} siap dipasang. Buka aplikasi untuk melihat yang baru."
            } else {
                "iNetFast {} is ready to install. Open the app to see what's new."
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falls_back_to_english() {
        assert_eq!(tr("xx", Key::TrayQuit), "Quit");
        assert_eq!(tr("id", Key::TrayQuit), "Keluar");
    }
}
