use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub type DownloadId = String;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Queued,
    Connecting,
    Downloading,
    Paused,
    Completed,
    Failed,
}

impl Status {
    pub fn is_active(self) -> bool {
        matches!(self, Status::Connecting | Status::Downloading)
    }
}

/// Byte range `[start, end)`; `pos` is the next byte to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Segment {
    pub start: u64,
    pub end: u64,
    pub pos: u64,
}

impl Segment {
    pub fn new(start: u64, end: u64) -> Self {
        Self { start, end, pos: start }
    }
    pub fn remaining(&self) -> u64 {
        self.end.saturating_sub(self.pos)
    }
    pub fn done(&self) -> u64 {
        self.pos.saturating_sub(self.start)
    }
    pub fn is_complete(&self) -> bool {
        self.pos >= self.end
    }
}

/// Extra request data, usually supplied by the browser extension.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestMeta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referrer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cookies: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadRecord {
    pub id: DownloadId,
    pub url: String,
    pub file_name: String,
    /// True when the user picked the name; server-provided names won't override it.
    #[serde(default)]
    pub name_locked: bool,
    /// Save dir chosen automatically (category folder may follow the final name).
    #[serde(default)]
    pub auto_dir: bool,
    pub save_dir: PathBuf,
    pub total_size: Option<u64>,
    pub downloaded: u64,
    pub status: Status,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub resumable: bool,
    #[serde(default)]
    pub segments: Vec<Segment>,
    /// Max connections for this download (0 = use global setting).
    #[serde(default)]
    pub connections: u8,
    #[serde(default)]
    pub meta: RequestMeta,
    pub category: String,
    pub created_at: u64,
    #[serde(default)]
    pub completed_at: Option<u64>,
    /// Probe done and target path reserved.
    #[serde(default)]
    pub prepared: bool,
}

impl DownloadRecord {
    pub fn target_path(&self) -> PathBuf {
        self.save_dir.join(&self.file_name)
    }
    pub fn part_path(&self) -> PathBuf {
        self.save_dir.join(format!("{}.inetfast-part", self.file_name))
    }
}

/// Lightweight live progress sent to the UI.
#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub id: DownloadId,
    pub downloaded: u64,
    pub total_size: Option<u64>,
    pub speed: u64,
    pub eta: Option<u64>,
    pub connections: usize,
}

#[derive(Debug, Clone)]
pub enum Event {
    Upsert(DownloadRecord),
    Removed(DownloadId),
    Progress(Vec<Progress>),
    Completed(DownloadRecord),
    Failed(DownloadRecord),
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
