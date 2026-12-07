//! Multi-connection downloader with dynamic segment splitting.

use crate::error::{Error, Result};
use crate::http;
use crate::limiter::RateLimiter;
use crate::model::{RequestMeta, Segment};
use futures_util::StreamExt;
use reqwest::header::{CONTENT_RANGE, RANGE};
use reqwest::{Client, StatusCode};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::fs::{File, OpenOptions};
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

/// Don't split a segment if each half would be smaller than this.
const MIN_SPLIT: u64 = 1024 * 1024;
const WRITE_BUF: usize = 256 * 1024;
const UNKNOWN_END: u64 = u64::MAX;

pub struct Job {
    pub url: String,
    pub meta: RequestMeta,
    pub part_path: PathBuf,
    pub total: Option<u64>,
    pub resumable: bool,
    pub connections: usize,
    pub max_retries: u32,
    pub retry_delay: Duration,
}

#[derive(Default)]
struct Table {
    segs: Vec<Segment>,
    owned: Vec<bool>,
}

/// Live state shared between workers and the manager.
#[derive(Default)]
pub struct Shared {
    table: Mutex<Table>,
    pub active: AtomicUsize,
}

impl Shared {
    pub fn new(segs: Vec<Segment>) -> Self {
        let owned = vec![false; segs.len()];
        Self {
            table: Mutex::new(Table { segs, owned }),
            active: AtomicUsize::new(0),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Table> {
        self.table.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set_segments(&self, segs: Vec<Segment>) {
        let mut t = self.lock();
        t.owned = vec![false; segs.len()];
        t.segs = segs;
    }

    pub fn snapshot(&self) -> Vec<Segment> {
        self.lock().segs.clone()
    }

    pub fn downloaded(&self) -> u64 {
        self.lock().segs.iter().map(Segment::done).sum()
    }

    fn get(&self, idx: usize) -> Segment {
        self.lock().segs[idx]
    }

    fn advance(&self, idx: usize, n: u64) {
        let mut t = self.lock();
        let s = &mut t.segs[idx];
        s.pos = (s.pos + n).min(s.end);
    }

    fn reset(&self, idx: usize) {
        let mut t = self.lock();
        let s = &mut t.segs[idx];
        s.pos = s.start;
    }

    fn release(&self, idx: usize) {
        self.lock().owned[idx] = false;
    }

    /// Take an unowned unfinished segment, or split the largest running one.
    fn claim(&self, allow_split: bool) -> Option<usize> {
        let mut t = self.lock();
        if let Some(i) = (0..t.segs.len()).find(|&i| !t.owned[i] && !t.segs[i].is_complete()) {
            t.owned[i] = true;
            return Some(i);
        }
        if !allow_split {
            return None;
        }
        let (victim, rem) = t
            .segs
            .iter()
            .enumerate()
            .filter(|(_, s)| s.end != UNKNOWN_END)
            .map(|(i, s)| (i, s.remaining()))
            .max_by_key(|&(_, r)| r)?;
        if rem < MIN_SPLIT * 2 {
            return None;
        }
        let v = t.segs[victim];
        let mid = v.pos + rem / 2;
        t.segs[victim].end = mid;
        t.segs.push(Segment::new(mid, v.end));
        t.owned.push(true);
        Some(t.segs.len() - 1)
    }
}

/// Initial segments for a fresh download.
pub fn plan_segments(total: Option<u64>, resumable: bool, connections: usize) -> Vec<Segment> {
    match total {
        Some(total) if resumable && total > 0 => {
            let n = (connections as u64).clamp(1, (total / MIN_SPLIT).max(1));
            let size = total / n;
            (0..n)
                .map(|i| {
                    let start = i * size;
                    let end = if i == n - 1 { total } else { start + size };
                    Segment::new(start, end)
                })
                .collect()
        }
        Some(total) => vec![Segment::new(0, total)],
        None => vec![Segment::new(0, UNKNOWN_END)],
    }
}

/// Run the job until finished, failed or cancelled. Returns the final file size.
pub async fn run(job: Job, client: Client, limiter: Arc<RateLimiter>, shared: Arc<Shared>, cancel: CancellationToken) -> Result<u64> {
    let job = Arc::new(job);
    prepare_file(&job, &shared).await?;

    let workers = if job.resumable && job.total.is_some() {
        job.connections.max(1)
    } else {
        1
    };
    let stop = cancel.child_token();
    let mut set = JoinSet::new();
    for _ in 0..workers {
        let (job, client, limiter, shared, stop) = (job.clone(), client.clone(), limiter.clone(), shared.clone(), stop.clone());
        set.spawn(async move {
            let allow_split = job.resumable;
            while let Some(idx) = shared.claim(allow_split) {
                let r = run_segment(&job, &client, &limiter, &shared, idx, &stop).await;
                shared.release(idx);
                r?;
            }
            Ok::<(), Error>(())
        });
    }

    let mut first_err = None;
    while let Some(res) = set.join_next().await {
        let res = res.unwrap_or_else(|e| Err(Error::Network(format!("worker crashed: {e}"))));
        if let Err(e) = res {
            stop.cancel();
            if first_err.is_none() || matches!(first_err, Some(Error::Cancelled)) {
                first_err = Some(e);
            }
        }
    }
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    if let Some(e) = first_err {
        return Err(e);
    }

    let segs = shared.snapshot();
    if segs.iter().any(|s| s.end != UNKNOWN_END && !s.is_complete()) {
        return Err(Error::Network("download ended before all parts finished".into()));
    }
    let size = match job.total {
        Some(t) => t,
        None => segs.iter().map(|s| s.pos).max().unwrap_or(0),
    };
    let f = OpenOptions::new().write(true).open(&job.part_path).await?;
    f.set_len(size).await?;
    f.sync_all().await?;
    Ok(size)
}

async fn prepare_file(job: &Job, shared: &Shared) -> Result<()> {
    if let Some(dir) = job.part_path.parent() {
        tokio::fs::create_dir_all(dir).await?;
    }
    let exists = tokio::fs::try_exists(&job.part_path).await.unwrap_or(false);
    let can_resume = exists && job.resumable && shared.downloaded() > 0;
    if can_resume {
        return Ok(());
    }
    // Fresh start: reset progress and (pre)allocate the file.
    {
        let mut t = shared.lock();
        for s in t.segs.iter_mut() {
            s.pos = s.start;
        }
    }
    let f = File::create(&job.part_path).await?;
    if let (Some(total), true) = (job.total, job.resumable) {
        f.set_len(total).await?;
    }
    Ok(())
}

async fn run_segment(
    job: &Job,
    client: &Client,
    limiter: &RateLimiter,
    shared: &Shared,
    idx: usize,
    stop: &CancellationToken,
) -> Result<()> {
    let mut failures: u32 = 0;
    loop {
        if stop.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let seg = shared.get(idx);
        if seg.is_complete() {
            return Ok(());
        }
        if !job.resumable && seg.pos > seg.start {
            // Can't continue mid-file without range support.
            shared.reset(idx);
        }
        shared.active.fetch_add(1, Ordering::Relaxed);
        let res = fetch(job, client, limiter, shared, idx, stop).await;
        shared.active.fetch_sub(1, Ordering::Relaxed);
        match res {
            Ok(written) => {
                let seg = shared.get(idx);
                if seg.end == UNKNOWN_END {
                    // Unknown size: stream end means done.
                    let mut t = shared.lock();
                    let s = &mut t.segs[idx];
                    s.end = s.pos;
                    return Ok(());
                }
                if seg.is_complete() {
                    return Ok(());
                }
                if written > 0 {
                    failures = 0;
                    continue;
                }
                failures += 1;
            }
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            Err(e) if e.is_transient() => {
                failures += 1;
                if job.max_retries > 0 && failures > job.max_retries {
                    return Err(e);
                }
                log::debug!("segment {idx} retry {failures}: {e}");
            }
            Err(e) => return Err(e),
        }
        if job.max_retries > 0 && failures > job.max_retries {
            return Err(Error::Network("connection keeps closing early".into()));
        }
        let delay = job.retry_delay * failures.clamp(1, 5);
        tokio::select! {
            _ = stop.cancelled() => return Err(Error::Cancelled),
            _ = tokio::time::sleep(delay) => {}
        }
    }
}

/// One HTTP request for the remaining part of a segment. Returns bytes written.
async fn fetch(job: &Job, client: &Client, limiter: &RateLimiter, shared: &Shared, idx: usize, stop: &CancellationToken) -> Result<u64> {
    let seg = shared.get(idx);
    let mut req = http::request(client, &job.url, &job.meta);
    if job.resumable {
        let range = if seg.end == UNKNOWN_END {
            format!("bytes={}-", seg.pos)
        } else {
            format!("bytes={}-{}", seg.pos, seg.end - 1)
        };
        req = req.header(RANGE, range);
    }
    let resp = tokio::select! {
        _ = stop.cancelled() => return Err(Error::Cancelled),
        r = req.send() => r?,
    };
    let status = resp.status();
    if !status.is_success() {
        return Err(Error::Http(status.as_u16()));
    }
    if job.resumable {
        if status != StatusCode::PARTIAL_CONTENT {
            return Err(Error::RangeUnsupported);
        }
        let total = resp
            .headers()
            .get(CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit('/').next())
            .and_then(|t| t.trim().parse::<u64>().ok());
        if let (Some(a), Some(b)) = (total, job.total) {
            if a != b {
                return Err(Error::SizeMismatch);
            }
        }
    }

    let mut file = OpenOptions::new().write(true).open(&job.part_path).await?;
    file.seek(std::io::SeekFrom::Start(seg.pos)).await?;
    let mut stream = resp.bytes_stream();
    let mut buf: Vec<u8> = Vec::with_capacity(WRITE_BUF);
    let mut written: u64 = 0;

    // Write the buffer and only then record progress, so saved state never runs ahead of disk.
    async fn flush(file: &mut File, buf: &mut Vec<u8>, shared: &Shared, idx: usize, written: &mut u64) -> Result<()> {
        if buf.is_empty() {
            return Ok(());
        }
        file.write_all(buf).await?;
        file.flush().await?;
        shared.advance(idx, buf.len() as u64);
        *written += buf.len() as u64;
        buf.clear();
        Ok(())
    }

    loop {
        let next = tokio::select! {
            biased;
            _ = stop.cancelled() => {
                flush(&mut file, &mut buf, shared, idx, &mut written).await?;
                return Err(Error::Cancelled);
            }
            n = stream.next() => n,
        };
        let bytes = match next {
            None => break,
            Some(Ok(b)) => b,
            Some(Err(e)) => {
                flush(&mut file, &mut buf, shared, idx, &mut written).await?;
                return Err(e.into());
            }
        };
        limiter.acquire(bytes.len()).await;
        // The segment may have been shortened by a split meanwhile.
        let cur = shared.get(idx);
        let room = cur.end.saturating_sub(cur.pos + buf.len() as u64);
        let take = (bytes.len() as u64).min(room) as usize;
        buf.extend_from_slice(&bytes[..take]);
        if take < bytes.len() || room == take as u64 {
            flush(&mut file, &mut buf, shared, idx, &mut written).await?;
            return Ok(written);
        }
        if buf.len() >= WRITE_BUF {
            flush(&mut file, &mut buf, shared, idx, &mut written).await?;
        }
    }
    flush(&mut file, &mut buf, shared, idx, &mut written).await?;
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_splits_evenly() {
        let segs = plan_segments(Some(10 * MIN_SPLIT + 3), true, 4);
        assert_eq!(segs.len(), 4);
        assert_eq!(segs.first().unwrap().start, 0);
        assert_eq!(segs.last().unwrap().end, 10 * MIN_SPLIT + 3);
        for w in segs.windows(2) {
            assert_eq!(w[0].end, w[1].start);
        }
        assert_eq!(plan_segments(Some(100), true, 8).len(), 1);
        assert_eq!(plan_segments(None, false, 8)[0].end, UNKNOWN_END);
    }

    #[test]
    fn claim_steals_largest() {
        let s = Shared::new(vec![Segment::new(0, 8 * MIN_SPLIT)]);
        assert_eq!(s.claim(true), Some(0));
        assert_eq!(s.claim(true), Some(1));
        let snap = s.snapshot();
        assert_eq!(snap[0].end, 4 * MIN_SPLIT);
        assert_eq!(snap[1], Segment::new(4 * MIN_SPLIT, 8 * MIN_SPLIT));
        assert_eq!(s.claim(false), None);
    }
}
