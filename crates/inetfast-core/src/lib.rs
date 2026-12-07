//! iNetFast download engine: segmented, resumable HTTP(S) downloads.

pub mod config;
pub mod engine;
pub mod error;
pub mod filename;
pub mod http;
pub mod limiter;
pub mod manager;
pub mod model;
pub mod store;

pub use config::{ConflictPolicy, EngineConfig, ProxyMode};
pub use error::{Error, Result};
pub use manager::{AddRequest, Manager};
pub use model::{DownloadRecord, Event, Progress, RequestMeta, Status};
