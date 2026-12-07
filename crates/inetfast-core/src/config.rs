use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "mode", content = "url")]
pub enum ProxyMode {
    /// Use HTTP(S)_PROXY / ALL_PROXY environment variables.
    System,
    None,
    /// http://, https://, socks5:// or socks5h:// URL.
    Custom(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConflictPolicy {
    Rename,
    Overwrite,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineConfig {
    pub download_dir: PathBuf,
    pub categorize: bool,
    pub max_concurrent: u8,
    pub connections: u8,
    /// Global speed limit in KiB/s, 0 = unlimited.
    pub speed_limit_kib: u64,
    pub proxy: ProxyMode,
    pub user_agent: String,
    pub connect_timeout_secs: u64,
    pub read_timeout_secs: u64,
    /// Consecutive failures per connection before giving up (0 = retry forever).
    pub max_retries: u32,
    pub retry_delay_secs: u64,
    pub conflict: ConflictPolicy,
}

pub const DEFAULT_USER_AGENT: &str = concat!("iNetFast/", env!("CARGO_PKG_VERSION"));

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            download_dir: PathBuf::from("."),
            categorize: true,
            max_concurrent: 3,
            connections: 8,
            speed_limit_kib: 0,
            proxy: ProxyMode::System,
            user_agent: DEFAULT_USER_AGENT.to_string(),
            connect_timeout_secs: 20,
            read_timeout_secs: 30,
            max_retries: 20,
            retry_delay_secs: 3,
            conflict: ConflictPolicy::Rename,
        }
    }
}

impl EngineConfig {
    /// Clamp values into safe ranges.
    pub fn sanitized(mut self) -> Self {
        self.max_concurrent = self.max_concurrent.clamp(1, 16);
        self.connections = self.connections.clamp(1, 32);
        self.connect_timeout_secs = self.connect_timeout_secs.clamp(3, 300);
        self.read_timeout_secs = self.read_timeout_secs.clamp(5, 600);
        self.retry_delay_secs = self.retry_delay_secs.clamp(1, 300);
        self.max_retries = self.max_retries.min(1000);
        self.user_agent = self.user_agent.trim().chars().filter(|c| !c.is_control()).take(512).collect();
        if self.user_agent.is_empty() {
            self.user_agent = DEFAULT_USER_AGENT.to_string();
        }
        if let ProxyMode::Custom(u) = &self.proxy {
            if u.trim().is_empty() {
                self.proxy = ProxyMode::System;
            }
        }
        self
    }
}
