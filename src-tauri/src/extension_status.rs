//! Remembers when each browser family's extension last talked to the app.

use crate::paths;
use inetfast_core::store::write_private_atomic;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ExtensionSeen {
    /// Unix ms of the last message from a Chromium-based browser.
    pub chromium: Option<u64>,
    pub firefox: Option<u64>,
}

pub struct Tracker(Mutex<ExtensionSeen>);

impl Tracker {
    pub fn load() -> Self {
        let seen = std::fs::read(paths::extension_seen_file())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self(Mutex::new(seen))
    }

    pub fn get(&self) -> ExtensionSeen {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn mark(&self, browser: &str) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).ok();
        let mut s = self.0.lock().unwrap_or_else(|e| e.into_inner());
        match browser {
            "chromium" => s.chromium = now,
            "firefox" => s.firefox = now,
            _ => return,
        }
        if let Ok(data) = serde_json::to_vec(&*s) {
            let _ = write_private_atomic(&paths::extension_seen_file(), &data);
        }
    }
}
