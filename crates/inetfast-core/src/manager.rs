//! Download queue: scheduling, pause/resume, persistence and progress events.

use crate::config::{ConflictPolicy, EngineConfig};
use crate::engine::{self, Job, Shared};
use crate::error::{Error, Result};
use crate::filename;
use crate::http::{self, ProbeInfo};
use crate::limiter::RateLimiter;
use crate::model::*;
use crate::store::Store;
use reqwest::Client;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use tokio_util::sync::CancellationToken;

const TICK: Duration = Duration::from_millis(500);
const SAVE_EVERY_TICKS: u32 = 4;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct AddRequest {
    pub url: String,
    #[serde(default)]
    pub file_name: Option<String>,
    #[serde(default)]
    pub save_dir: Option<PathBuf>,
    #[serde(default)]
    pub connections: Option<u8>,
    #[serde(default)]
    pub meta: RequestMeta,
    #[serde(default = "yes")]
    pub start: bool,
}

fn yes() -> bool {
    true
}

struct Running {
    cancel: CancellationToken,
    finished: CancellationToken,
    shared: Arc<Shared>,
    last_bytes: u64,
    speed: f64,
}

struct Entry {
    rec: DownloadRecord,
    run: Option<Running>,
}

#[derive(Default)]
struct State {
    order: Vec<DownloadId>,
    items: HashMap<DownloadId, Entry>,
}

struct Inner {
    state: Mutex<State>,
    config: RwLock<EngineConfig>,
    client: RwLock<Client>,
    limiter: Arc<RateLimiter>,
    store: Store,
    events: UnboundedSender<Event>,
    dirty: AtomicBool,
    /// Runtime handle so methods can be called from non-Tokio threads (UI, tray).
    rt: tokio::runtime::Handle,
}

#[derive(Clone)]
pub struct Manager {
    inner: Arc<Inner>,
}

impl Manager {
    /// Create the manager and load saved downloads. Must be called inside a Tokio runtime.
    pub fn new(config: EngineConfig, store_path: PathBuf) -> Result<(Self, UnboundedReceiver<Event>)> {
        let config = config.sanitized();
        let client = http::build_client(&config)?;
        let store = Store::new(store_path);
        let mut state = State::default();
        for mut rec in store.load() {
            if rec.status.is_active() || rec.status == Status::Queued {
                rec.status = Status::Paused;
            }
            state.order.push(rec.id.clone());
            state.items.insert(rec.id.clone(), Entry { rec, run: None });
        }
        let (tx, rx) = unbounded_channel();
        let inner = Arc::new(Inner {
            state: Mutex::new(state),
            limiter: Arc::new(RateLimiter::new(config.speed_limit_kib * 1024)),
            config: RwLock::new(config),
            client: RwLock::new(client),
            store,
            events: tx,
            dirty: AtomicBool::new(false),
            rt: tokio::runtime::Handle::current(),
        });
        let m = Self { inner };
        m.spawn_ticker();
        Ok((m, rx))
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.inner.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn emit(&self, e: Event) {
        let _ = self.inner.events.send(e);
    }

    fn touch(&self, rec: &DownloadRecord) {
        self.inner.dirty.store(true, Ordering::Relaxed);
        self.emit(Event::Upsert(rec.clone()));
    }

    pub fn config(&self) -> EngineConfig {
        self.inner.config.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn set_config(&self, cfg: EngineConfig) -> Result<()> {
        let cfg = cfg.sanitized();
        let client = http::build_client(&cfg)?;
        self.inner.limiter.set_rate(cfg.speed_limit_kib * 1024);
        *self.inner.client.write().unwrap_or_else(|e| e.into_inner()) = client;
        *self.inner.config.write().unwrap_or_else(|e| e.into_inner()) = cfg;
        self.schedule();
        Ok(())
    }

    fn client(&self) -> Client {
        self.inner.client.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn list(&self) -> Vec<DownloadRecord> {
        let st = self.state();
        st.order.iter().filter_map(|id| st.items.get(id)).map(|e| e.rec.clone()).collect()
    }

    pub fn get(&self, id: &str) -> Option<DownloadRecord> {
        self.state().items.get(id).map(|e| e.rec.clone())
    }

    pub async fn probe(&self, url: &str, meta: &RequestMeta) -> Result<ProbeInfo> {
        let url = http::validate_url(url)?;
        http::probe(&self.client(), url.as_str(), meta).await
    }

    pub fn add(&self, req: AddRequest) -> Result<DownloadRecord> {
        let url = http::validate_url(&req.url)?;
        let cfg = self.config();
        let user_name = req.file_name.as_deref().map(str::trim).filter(|n| !n.is_empty());
        let name = filename::sanitize(
            &user_name
                .map(str::to_string)
                .or_else(|| filename::from_url(url.as_str()))
                .unwrap_or_else(|| "download".into()),
        );
        let category = filename::category_of(&name).to_string();
        let auto_dir = req.save_dir.is_none();
        let save_dir = match req.save_dir {
            Some(d) if d.is_absolute() => d,
            Some(_) => return Err(Error::Config("save folder must be an absolute path".into())),
            None => default_dir(&cfg, &category),
        };
        let rec = DownloadRecord {
            id: uuid::Uuid::new_v4().to_string(),
            url: url.to_string(),
            file_name: name,
            name_locked: user_name.is_some(),
            auto_dir,
            save_dir,
            total_size: None,
            downloaded: 0,
            status: if req.start { Status::Queued } else { Status::Paused },
            error: None,
            resumable: false,
            segments: Vec::new(),
            connections: req.connections.unwrap_or(0).min(32),
            meta: clean_meta(req.meta),
            category,
            created_at: now_ms(),
            completed_at: None,
            prepared: false,
        };
        {
            let mut st = self.state();
            st.order.push(rec.id.clone());
            st.items.insert(
                rec.id.clone(),
                Entry {
                    rec: rec.clone(),
                    run: None,
                },
            );
        }
        self.touch(&rec);
        self.schedule();
        Ok(rec)
    }

    pub fn resume(&self, id: &str) -> Result<()> {
        let rec = {
            let mut st = self.state();
            let e = st.items.get_mut(id).ok_or(Error::NotFound)?;
            if !matches!(e.rec.status, Status::Paused | Status::Failed) {
                return Ok(());
            }
            e.rec.status = Status::Queued;
            e.rec.error = None;
            e.rec.clone()
        };
        self.touch(&rec);
        self.schedule();
        Ok(())
    }

    pub fn pause(&self, id: &str) -> Result<()> {
        let rec = {
            let mut st = self.state();
            let e = st.items.get_mut(id).ok_or(Error::NotFound)?;
            if !(e.rec.status.is_active() || e.rec.status == Status::Queued) {
                return Ok(());
            }
            if let Some(r) = &e.run {
                r.cancel.cancel();
            }
            e.rec.status = Status::Paused;
            e.rec.clone()
        };
        self.touch(&rec);
        self.schedule();
        Ok(())
    }

    pub fn pause_all(&self) {
        for id in self.ids() {
            let _ = self.pause(&id);
        }
    }

    pub fn resume_all(&self) {
        for id in self.ids() {
            let _ = self.resume(&id);
        }
    }

    fn ids(&self) -> Vec<DownloadId> {
        self.state().order.clone()
    }

    /// Stop the task (if any) and wait until it released the file.
    async fn stop_and_wait(&self, id: &str) {
        let finished = {
            let st = self.state();
            st.items.get(id).and_then(|e| e.run.as_ref()).map(|r| {
                r.cancel.cancel();
                r.finished.clone()
            })
        };
        if let Some(f) = finished {
            let _ = tokio::time::timeout(Duration::from_secs(10), f.cancelled()).await;
        }
    }

    pub async fn remove(&self, id: &str, delete_file: bool) -> Result<()> {
        {
            let mut st = self.state();
            let e = st.items.get_mut(id).ok_or(Error::NotFound)?;
            if e.rec.status.is_active() || e.rec.status == Status::Queued {
                e.rec.status = Status::Paused;
            }
        }
        self.stop_and_wait(id).await;
        let rec = {
            let mut st = self.state();
            st.order.retain(|x| x != id);
            st.items.remove(id).map(|e| e.rec)
        };
        if let Some(rec) = rec {
            let _ = tokio::fs::remove_file(rec.part_path()).await;
            if delete_file && rec.status == Status::Completed {
                let _ = tokio::fs::remove_file(rec.target_path()).await;
            }
        }
        self.inner.dirty.store(true, Ordering::Relaxed);
        self.emit(Event::Removed(id.to_string()));
        self.schedule();
        Ok(())
    }

    pub async fn restart(&self, id: &str) -> Result<()> {
        {
            let mut st = self.state();
            let e = st.items.get_mut(id).ok_or(Error::NotFound)?;
            e.rec.status = Status::Paused;
        }
        self.stop_and_wait(id).await;
        let rec = {
            let mut st = self.state();
            let e = st.items.get_mut(id).ok_or(Error::NotFound)?;
            let _ = std::fs::remove_file(e.rec.part_path());
            e.rec.segments.clear();
            e.rec.downloaded = 0;
            e.rec.prepared = false;
            e.rec.total_size = None;
            e.rec.completed_at = None;
            e.rec.error = None;
            e.rec.status = Status::Queued;
            e.rec.clone()
        };
        self.touch(&rec);
        self.schedule();
        Ok(())
    }

    pub fn clear_completed(&self) {
        let removed: Vec<DownloadId> = {
            let mut st = self.state();
            let ids: Vec<_> = st
                .items
                .values()
                .filter(|e| e.rec.status == Status::Completed)
                .map(|e| e.rec.id.clone())
                .collect();
            for id in &ids {
                st.items.remove(id);
            }
            st.order.retain(|x| !ids.contains(x));
            ids
        };
        self.inner.dirty.store(true, Ordering::Relaxed);
        for id in removed {
            self.emit(Event::Removed(id));
        }
    }

    /// Save now (call on shutdown).
    pub fn flush(&self) {
        let records = self.snapshot_records();
        if let Err(e) = self.inner.store.save(&records) {
            log::error!("saving download list failed: {e}");
        }
    }

    fn snapshot_records(&self) -> Vec<DownloadRecord> {
        let st = self.state();
        st.order
            .iter()
            .filter_map(|id| st.items.get(id))
            .map(|e| {
                let mut r = e.rec.clone();
                if let Some(run) = &e.run {
                    r.segments = run.shared.snapshot();
                    r.downloaded = run.shared.downloaded();
                }
                r
            })
            .collect()
    }

    /// Start queued downloads up to the concurrency limit.
    fn schedule(&self) {
        let max = self.config().max_concurrent as usize;
        let mut to_start = Vec::new();
        {
            let mut st = self.state();
            let mut active = st.items.values().filter(|e| e.run.is_some()).count();
            let order = st.order.clone();
            for id in order {
                if active >= max {
                    break;
                }
                let Some(e) = st.items.get_mut(&id) else { continue };
                if e.rec.status != Status::Queued || e.run.is_some() {
                    continue;
                }
                let run = Running {
                    cancel: CancellationToken::new(),
                    finished: CancellationToken::new(),
                    shared: Arc::new(Shared::new(e.rec.segments.clone())),
                    last_bytes: e.rec.downloaded,
                    speed: 0.0,
                };
                to_start.push((id.clone(), run.cancel.clone(), run.finished.clone(), run.shared.clone()));
                e.run = Some(run);
                e.rec.status = Status::Connecting;
                active += 1;
            }
        }
        for (id, cancel, finished, shared) in to_start {
            if let Some(rec) = self.get(&id) {
                self.touch(&rec);
            }
            let me = self.clone();
            self.inner.rt.spawn(async move {
                let result = me.run_task(&id, cancel.clone(), shared.clone()).await;
                me.finish_task(&id, result, &shared);
                finished.cancel();
                me.schedule();
            });
        }
    }

    async fn run_task(&self, id: &str, cancel: CancellationToken, shared: Arc<Shared>) -> Result<u64> {
        let rec = self.get(id).ok_or(Error::NotFound)?;
        let cfg = self.config();
        let client = self.client();

        if !rec.prepared {
            let info = tokio::select! {
                _ = cancel.cancelled() => return Err(Error::Cancelled),
                r = http::probe(&client, &rec.url, &rec.meta) => r?,
            };
            self.prepare(id, &cfg, info, &shared)?;
        }
        let rec = {
            let mut st = self.state();
            let e = st.items.get_mut(id).ok_or(Error::NotFound)?;
            if e.rec.status == Status::Connecting {
                e.rec.status = Status::Downloading;
            }
            e.rec.clone()
        };
        self.touch(&rec);

        let connections = if rec.connections > 0 { rec.connections } else { cfg.connections } as usize;
        let job = Job {
            url: rec.url.clone(),
            meta: rec.meta.clone(),
            part_path: rec.part_path(),
            total: rec.total_size,
            resumable: rec.resumable,
            connections,
            max_retries: cfg.max_retries,
            retry_delay: Duration::from_secs(cfg.retry_delay_secs),
        };
        engine::run(job, client, self.inner.limiter.clone(), shared, cancel).await
    }

    /// Apply probe results: final name, folder, size and segment plan.
    fn prepare(&self, id: &str, cfg: &EngineConfig, info: ProbeInfo, shared: &Shared) -> Result<()> {
        let mut st = self.state();
        let reserved: HashSet<PathBuf> = st
            .items
            .values()
            .filter(|e| e.rec.id != id && e.rec.prepared && e.rec.status != Status::Completed)
            .map(|e| e.rec.target_path())
            .collect();
        let e = st.items.get_mut(id).ok_or(Error::NotFound)?;
        let r = &mut e.rec;
        if !r.name_locked {
            if let Some(n) = info.file_name {
                r.file_name = n;
            }
        }
        r.category = filename::category_of(&r.file_name).to_string();
        if r.auto_dir {
            r.save_dir = default_dir(cfg, &r.category);
        }
        let path = match cfg.conflict {
            ConflictPolicy::Rename => filename::unique_path(&r.save_dir, &r.file_name, &reserved),
            ConflictPolicy::Overwrite if !reserved.contains(&r.target_path()) => r.target_path(),
            ConflictPolicy::Overwrite => filename::unique_path(&r.save_dir, &r.file_name, &reserved),
        };
        r.file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| r.file_name.clone());
        r.total_size = info.total_size;
        r.resumable = info.resumable;
        let connections = if r.connections > 0 { r.connections } else { cfg.connections } as usize;
        r.segments = engine::plan_segments(info.total_size, info.resumable, connections);
        r.downloaded = 0;
        r.prepared = true;
        shared.set_segments(r.segments.clone());
        Ok(())
    }

    fn finish_task(&self, id: &str, result: Result<u64>, shared: &Shared) {
        let policy = self.config().conflict;
        let event;
        let rec = {
            let mut st = self.state();
            let Some(e) = st.items.get_mut(id) else { return };
            e.run = None;
            let r = &mut e.rec;
            r.segments = shared.snapshot();
            r.downloaded = shared.downloaded();
            match result {
                Ok(size) => match finalize(r, policy) {
                    Ok(()) => {
                        r.status = Status::Completed;
                        r.total_size = Some(size);
                        r.downloaded = size;
                        r.completed_at = Some(now_ms());
                        r.segments.clear();
                        r.meta = RequestMeta::default(); // drop cookies once done
                        r.error = None;
                        event = Some(Event::Completed(r.clone()));
                    }
                    Err(err) => {
                        r.status = Status::Failed;
                        r.error = Some(err.to_string());
                        event = Some(Event::Failed(r.clone()));
                    }
                },
                Err(Error::Cancelled) => {
                    if r.status.is_active() {
                        r.status = Status::Paused;
                    }
                    event = None;
                }
                Err(err) => {
                    log::warn!("download {id} failed: {err}");
                    r.status = Status::Failed;
                    r.error = Some(err.to_string());
                    event = Some(Event::Failed(r.clone()));
                }
            }
            r.clone()
        };
        self.touch(&rec);
        if let Some(ev) = event {
            self.emit(ev);
        }
    }

    fn spawn_ticker(&self) {
        let me = self.clone();
        self.inner.rt.spawn(async move {
            let mut tick = tokio::time::interval(TICK);
            let mut last = Instant::now();
            let mut n: u32 = 0;
            loop {
                tick.tick().await;
                let dt = last.elapsed().as_secs_f64().max(0.001);
                last = Instant::now();
                let progress = me.collect_progress(dt);
                if !progress.is_empty() {
                    me.emit(Event::Progress(progress));
                    me.inner.dirty.store(true, Ordering::Relaxed);
                }
                n = n.wrapping_add(1);
                if n.is_multiple_of(SAVE_EVERY_TICKS) && me.inner.dirty.swap(false, Ordering::Relaxed) {
                    let records = me.snapshot_records();
                    let m2 = me.clone();
                    let _ = tokio::task::spawn_blocking(move || {
                        if let Err(e) = m2.inner.store.save(&records) {
                            log::error!("saving download list failed: {e}");
                        }
                    })
                    .await;
                }
            }
        });
    }

    fn collect_progress(&self, dt: f64) -> Vec<Progress> {
        let mut st = self.state();
        st.items
            .values_mut()
            .filter_map(|e| {
                let run = e.run.as_mut()?;
                let now = run.shared.downloaded();
                let inst = now.saturating_sub(run.last_bytes) as f64 / dt;
                run.speed = if run.speed == 0.0 { inst } else { run.speed * 0.6 + inst * 0.4 };
                run.last_bytes = now;
                e.rec.downloaded = now;
                let speed = run.speed as u64;
                let eta = match (e.rec.total_size, speed) {
                    (Some(t), s) if s > 0 => Some(t.saturating_sub(now) / s),
                    _ => None,
                };
                Some(Progress {
                    id: e.rec.id.clone(),
                    downloaded: now,
                    total_size: e.rec.total_size,
                    speed,
                    eta,
                    connections: run.shared.active.load(Ordering::Relaxed),
                })
            })
            .collect()
    }
}

fn default_dir(cfg: &EngineConfig, category: &str) -> PathBuf {
    if cfg.categorize {
        cfg.download_dir.join(category)
    } else {
        cfg.download_dir.clone()
    }
}

/// Drop header values that can't be sent (CR/LF etc.) and cap their size.
fn clean_meta(m: RequestMeta) -> RequestMeta {
    let ok = |v: Option<String>, max: usize| {
        v.map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty() && s.len() <= max && !s.chars().any(|c| c.is_control()))
    };
    RequestMeta {
        referrer: ok(m.referrer, 4096),
        cookies: ok(m.cookies, 16384),
        user_agent: ok(m.user_agent, 512),
    }
}

/// Move the finished `.inetfast-part` file into place.
fn finalize(r: &mut DownloadRecord, policy: ConflictPolicy) -> Result<()> {
    let part = r.part_path();
    let mut target = r.target_path();
    if target.exists() && policy == ConflictPolicy::Overwrite && target.is_file() {
        std::fs::remove_file(&target)?;
    } else if target.exists() {
        // Something appeared there meanwhile; don't clobber it.
        target = filename::unique_path(&r.save_dir, &r.file_name, &HashSet::new());
        r.file_name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    }
    std::fs::rename(&part, &target)?;
    Ok(())
}
