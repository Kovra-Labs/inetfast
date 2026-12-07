use crate::extension_status::Tracker;
use crate::settings::AppSettings;
use inetfast_core::{Manager, RequestMeta};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const PENDING_TTL: Duration = Duration::from_secs(30 * 60);
const PENDING_MAX: usize = 100;

pub struct AppState {
    pub manager: Manager,
    pub extensions: Tracker,
    settings: Mutex<AppSettings>,
    /// Browser request headers waiting for the user to confirm the add dialog.
    pending: Mutex<HashMap<String, (RequestMeta, Instant)>>,
}

impl AppState {
    pub fn new(manager: Manager, settings: AppSettings) -> Self {
        Self {
            manager,
            extensions: Tracker::load(),
            settings: Mutex::new(settings),
            pending: Mutex::new(HashMap::new()),
        }
    }

    pub fn settings(&self) -> AppSettings {
        self.settings.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn set_settings(&self, s: AppSettings) {
        *self.settings.lock().unwrap_or_else(|e| e.into_inner()) = s;
    }

    pub fn put_pending(&self, meta: RequestMeta) -> String {
        let mut p = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        p.retain(|_, (_, t)| t.elapsed() < PENDING_TTL);
        if p.len() >= PENDING_MAX {
            if let Some(oldest) = p.iter().min_by_key(|(_, (_, t))| *t).map(|(k, _)| k.clone()) {
                p.remove(&oldest);
            }
        }
        let id = uuid::Uuid::new_v4().to_string();
        p.insert(id.clone(), (meta, Instant::now()));
        id
    }

    pub fn peek_pending(&self, id: &str) -> Option<RequestMeta> {
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(id)
            .map(|(m, _)| m.clone())
    }

    pub fn take_pending(&self, id: &str) -> Option<RequestMeta> {
        self.pending.lock().unwrap_or_else(|e| e.into_inner()).remove(id).map(|(m, _)| m)
    }
}
