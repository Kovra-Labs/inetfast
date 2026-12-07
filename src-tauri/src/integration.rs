//! Registers the native messaging host with installed browsers (per user, no admin rights).

use crate::paths::{self, CHROME_EXTENSION_ID, FIREFOX_EXTENSION_ID, HOST_NAME};
use crate::settings::AppSettings;
use inetfast_core::store::write_private_atomic;
use serde::Serialize;
use serde_json::json;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    Chromium,
    Firefox,
}

#[derive(Serialize)]
pub struct BrowserStatus {
    pub name: &'static str,
    pub installed: bool,
    pub registered: bool,
}

fn manifest(family: Family, exe: &Path, settings: &AppSettings) -> serde_json::Value {
    let path = exe.to_string_lossy();
    match family {
        Family::Chromium => {
            let origins: Vec<String> = std::iter::once(CHROME_EXTENSION_ID.to_string())
                .chain(settings.browser.extra_extension_ids.iter().cloned())
                .map(|id| format!("chrome-extension://{id}/"))
                .collect();
            json!({ "name": HOST_NAME, "description": "iNetFast download manager", "path": path, "type": "stdio", "allowed_origins": origins })
        }
        Family::Firefox => {
            json!({ "name": HOST_NAME, "description": "iNetFast download manager", "path": path, "type": "stdio", "allowed_extensions": [FIREFOX_EXTENSION_ID] })
        }
    }
}

// ---------- Linux: manifest files in each browser's NativeMessagingHosts dir ----------

#[cfg(not(windows))]
fn targets() -> Vec<(&'static str, Family, PathBuf, PathBuf)> {
    let home = dirs::home_dir().unwrap_or_default();
    let cfg = dirs::config_dir().unwrap_or_else(|| home.join(".config"));
    // (name, family, browser profile root, host dir)
    let chromium = |name: &'static str, rel: &str| {
        let root = cfg.join(rel);
        (name, Family::Chromium, root.clone(), root.join("NativeMessagingHosts"))
    };
    vec![
        chromium("Google Chrome", "google-chrome"),
        chromium("Chromium", "chromium"),
        chromium("Microsoft Edge", "microsoft-edge"),
        chromium("Brave", "BraveSoftware/Brave-Browser"),
        chromium("Vivaldi", "vivaldi"),
        chromium("Opera", "opera"),
        (
            "Firefox",
            Family::Firefox,
            home.join(".mozilla"),
            home.join(".mozilla/native-messaging-hosts"),
        ),
        (
            "Firefox (Snap)",
            Family::Firefox,
            home.join("snap/firefox/common/.mozilla"),
            home.join("snap/firefox/common/.mozilla/native-messaging-hosts"),
        ),
        (
            "LibreWolf",
            Family::Firefox,
            home.join(".librewolf"),
            home.join(".librewolf/native-messaging-hosts"),
        ),
    ]
}

#[cfg(not(windows))]
pub fn register(settings: &AppSettings) -> Result<Vec<BrowserStatus>, String> {
    let exe = paths::launcher_exe().map_err(|e| e.to_string())?;
    for (_, family, root, dir) in targets() {
        if !root.exists() {
            continue;
        }
        let data = serde_json::to_vec_pretty(&manifest(family, &exe, settings)).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        write_private_atomic(&dir.join(format!("{HOST_NAME}.json")), &data).map_err(|e| e.to_string())?;
    }
    Ok(status())
}

#[cfg(not(windows))]
pub fn unregister() -> Result<Vec<BrowserStatus>, String> {
    for (_, _, _, dir) in targets() {
        let _ = std::fs::remove_file(dir.join(format!("{HOST_NAME}.json")));
    }
    Ok(status())
}

#[cfg(not(windows))]
pub fn status() -> Vec<BrowserStatus> {
    targets()
        .into_iter()
        .map(|(name, _, root, dir)| BrowserStatus {
            name,
            installed: root.exists(),
            registered: dir.join(format!("{HOST_NAME}.json")).exists(),
        })
        .collect()
}

// ---------- Windows: manifest files + HKCU registry keys ----------

#[cfg(windows)]
const REG_KEYS: &[(&str, Family, &str)] = &[
    ("Google Chrome", Family::Chromium, r"Software\Google\Chrome\NativeMessagingHosts"),
    ("Chromium", Family::Chromium, r"Software\Chromium\NativeMessagingHosts"),
    ("Microsoft Edge", Family::Chromium, r"Software\Microsoft\Edge\NativeMessagingHosts"),
    (
        "Brave",
        Family::Chromium,
        r"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts",
    ),
    ("Firefox", Family::Firefox, r"Software\Mozilla\NativeMessagingHosts"),
];

#[cfg(windows)]
fn manifest_path(family: Family) -> PathBuf {
    let name = if family == Family::Firefox { "firefox" } else { "chromium" };
    paths::config_dir().join("native-hosts").join(format!("{HOST_NAME}.{name}.json"))
}

#[cfg(windows)]
pub fn register(settings: &AppSettings) -> Result<Vec<BrowserStatus>, String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let exe = paths::launcher_exe().map_err(|e| e.to_string())?;
    for family in [Family::Chromium, Family::Firefox] {
        let data = serde_json::to_vec_pretty(&manifest(family, &exe, settings)).map_err(|e| e.to_string())?;
        write_private_atomic(&manifest_path(family), &data).map_err(|e| e.to_string())?;
    }
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    for (_, family, base) in REG_KEYS {
        let (key, _) = hkcu.create_subkey(format!(r"{base}\{HOST_NAME}")).map_err(|e| e.to_string())?;
        key.set_value("", &manifest_path(*family).to_string_lossy().to_string())
            .map_err(|e| e.to_string())?;
    }
    Ok(status())
}

#[cfg(windows)]
pub fn unregister() -> Result<Vec<BrowserStatus>, String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    for (_, _, base) in REG_KEYS {
        let _ = hkcu.delete_subkey_all(format!(r"{base}\{HOST_NAME}"));
    }
    Ok(status())
}

#[cfg(windows)]
pub fn status() -> Vec<BrowserStatus> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    REG_KEYS
        .iter()
        .map(|(name, _, base)| {
            let browser_root = base.trim_end_matches(r"\NativeMessagingHosts");
            BrowserStatus {
                name,
                installed: hkcu.open_subkey(browser_root).is_ok(),
                registered: hkcu.open_subkey(format!(r"{base}\{HOST_NAME}")).is_ok(),
            }
        })
        .collect()
}
