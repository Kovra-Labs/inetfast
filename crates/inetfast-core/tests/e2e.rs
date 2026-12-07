//! End-to-end tests against a tiny local HTTP server.

use inetfast_core::{AddRequest, EngineConfig, Event, Manager, Status};
use std::path::PathBuf;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const SIZE: usize = 6 * 1024 * 1024 + 123;

fn body() -> Vec<u8> {
    (0..SIZE).map(|i| (i * 31 % 251) as u8).collect()
}

/// Serve `body()`; `ranges` toggles Range support, `delay` slows each 64 KiB chunk.
async fn server(ranges: bool, delay_ms: u64, disposition: Option<&'static str>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let data = std::sync::Arc::new(body());
    tokio::spawn(async move {
        loop {
            let (mut s, _) = listener.accept().await.unwrap();
            let data = data.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let range = req
                    .lines()
                    .find_map(|l| l.to_ascii_lowercase().strip_prefix("range: bytes=").map(str::to_string));
                let (status, start, end) = match (ranges, range) {
                    (true, Some(r)) => {
                        let (a, b) = r.trim().split_once('-').unwrap();
                        let a: usize = a.parse().unwrap();
                        let b: usize = if b.is_empty() {
                            SIZE - 1
                        } else {
                            b.parse::<usize>().unwrap().min(SIZE - 1)
                        };
                        ("206 Partial Content", a, b + 1)
                    }
                    _ => ("200 OK", 0, SIZE),
                };
                let mut head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n", end - start);
                if status.starts_with("206") {
                    head += &format!("Content-Range: bytes {}-{}/{}\r\n", start, end - 1, SIZE);
                }
                if let Some(d) = disposition {
                    head += &format!("Content-Disposition: {d}\r\n");
                }
                head += "\r\n";
                if s.write_all(head.as_bytes()).await.is_err() {
                    return;
                }
                for chunk in data[start..end].chunks(64 * 1024) {
                    if s.write_all(chunk).await.is_err() {
                        return;
                    }
                    if delay_ms > 0 {
                        tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                    }
                }
            });
        }
    });
    format!("http://{addr}/files/test%20file.bin")
}

fn setup(conns: u8) -> (Manager, tokio::sync::mpsc::UnboundedReceiver<Event>, PathBuf) {
    let dir = std::env::temp_dir().join(format!("inetfast-test-{}", uuid_like()));
    let cfg = EngineConfig {
        download_dir: dir.clone(),
        categorize: false,
        connections: conns,
        retry_delay_secs: 1,
        ..Default::default()
    };
    let (m, rx) = Manager::new(cfg, dir.join("state/downloads.json")).unwrap();
    (m, rx, dir)
}

fn uuid_like() -> String {
    format!(
        "{:?}{}",
        std::thread::current().id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )
    .chars()
    .filter(|c| c.is_ascii_alphanumeric())
    .collect()
}

async fn wait_done(rx: &mut tokio::sync::mpsc::UnboundedReceiver<Event>, secs: u64) -> inetfast_core::DownloadRecord {
    tokio::time::timeout(Duration::from_secs(secs), async {
        loop {
            match rx.recv().await.unwrap() {
                Event::Completed(r) => return r,
                Event::Failed(r) => panic!("download failed: {:?}", r.error),
                _ => {}
            }
        }
    })
    .await
    .expect("timed out")
}

#[tokio::test(flavor = "multi_thread")]
async fn segmented_download_matches() {
    let url = server(true, 0, None).await;
    let (m, mut rx, dir) = setup(8);
    m.add(AddRequest {
        url,
        start: true,
        ..Default::default()
    })
    .unwrap();
    let rec = wait_done(&mut rx, 30).await;
    assert_eq!(rec.file_name, "test file.bin");
    assert!(rec.resumable);
    assert_eq!(std::fs::read(rec.target_path()).unwrap(), body());
    assert!(!rec.part_path().exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn pause_and_resume() {
    let url = server(true, 80, None).await;
    let (m, mut rx, dir) = setup(4);
    let rec = m
        .add(AddRequest {
            url,
            start: true,
            ..Default::default()
        })
        .unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    m.pause(&rec.id).unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    let paused = m.get(&rec.id).unwrap();
    assert_eq!(paused.status, Status::Paused);
    assert!(
        paused.downloaded > 0 && paused.downloaded < SIZE as u64,
        "downloaded {}",
        paused.downloaded
    );
    m.resume(&rec.id).unwrap();
    let done = wait_done(&mut rx, 60).await;
    assert_eq!(std::fs::read(done.target_path()).unwrap(), body());
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn server_without_ranges() {
    let url = server(false, 0, None).await;
    let (m, mut rx, dir) = setup(8);
    m.add(AddRequest {
        url,
        start: true,
        ..Default::default()
    })
    .unwrap();
    let rec = wait_done(&mut rx, 30).await;
    assert!(!rec.resumable);
    assert_eq!(std::fs::read(rec.target_path()).unwrap(), body());
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn hostile_filename_stays_in_folder_and_duplicates_renamed() {
    let url = server(true, 0, Some("attachment; filename=\"../../evil.sh\"")).await;
    let (m, mut rx, dir) = setup(2);
    m.add(AddRequest {
        url: url.clone(),
        start: true,
        ..Default::default()
    })
    .unwrap();
    let a = wait_done(&mut rx, 30).await;
    m.add(AddRequest {
        url,
        start: true,
        ..Default::default()
    })
    .unwrap();
    let b = wait_done(&mut rx, 30).await;
    assert_eq!(a.file_name, "evil.sh");
    assert_eq!(b.file_name, "evil (1).sh");
    assert_eq!(a.target_path().parent().unwrap(), dir.as_path());
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn rejects_bad_urls() {
    let (m, _rx, dir) = setup(1);
    for u in ["file:///etc/passwd", "javascript:alert(1)", "ftp://x/y", "not a url"] {
        assert!(
            m.add(AddRequest {
                url: u.into(),
                ..Default::default()
            })
            .is_err(),
            "{u}"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}
