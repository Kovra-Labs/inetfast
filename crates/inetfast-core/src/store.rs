use crate::model::DownloadRecord;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Atomic JSON persistence for the download list.
pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn load(&self) -> Vec<DownloadRecord> {
        match std::fs::read(&self.path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|e| {
                log::warn!("download list is corrupt, starting empty: {e}");
                let _ = std::fs::rename(&self.path, self.path.with_extension("json.bak"));
                Vec::new()
            }),
            Err(_) => Vec::new(),
        }
    }

    pub fn save(&self, records: &[DownloadRecord]) -> std::io::Result<()> {
        let data = serde_json::to_vec(records).map_err(std::io::Error::other)?;
        write_private_atomic(&self.path, &data)
    }
}

/// Write via temp file + rename; owner-only permissions on Unix (file may hold cookies).
pub fn write_private_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}
