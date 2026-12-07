//! Localhost bridge between the native messaging host and the running app.
//! Bound to 127.0.0.1 on a random port; every request must carry a random token
//! stored in an owner-only file.

use crate::paths;
use crate::settings::capture_config;
use crate::state::AppState;
use inetfast_core::store::write_private_atomic;
use inetfast_core::{AddRequest, RequestMeta};
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

const MAX_LINE: u64 = 1024 * 1024;

#[derive(Deserialize)]
struct Envelope {
    token: String,
    msg: Value,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct BrowserDownload {
    url: String,
    filename: Option<String>,
    referrer: Option<String>,
    cookies: Option<String>,
    user_agent: Option<String>,
    file_size: Option<u64>,
}

pub async fn start(app: AppHandle) -> std::io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let port = listener.local_addr()?.port();
    let token = random_token();
    let info = json!({ "port": port, "token": token, "pid": std::process::id() });
    write_private_atomic(&paths::bridge_file(), info.to_string().as_bytes())?;
    log::info!("browser bridge listening on 127.0.0.1:{port}");

    tauri::async_runtime::spawn(async move {
        loop {
            let Ok((stream, peer)) = listener.accept().await else {
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            };
            if !peer.ip().is_loopback() {
                continue;
            }
            let (app, token) = (app.clone(), token.clone());
            tauri::async_runtime::spawn(async move {
                let _ = tokio::time::timeout(Duration::from_secs(15), serve(stream, app, &token)).await;
            });
        }
    });
    Ok(())
}

pub fn cleanup() {
    let _ = std::fs::remove_file(paths::bridge_file());
}

fn random_token() -> String {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).expect("OS random generator unavailable");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

async fn serve(stream: TcpStream, app: AppHandle, token: &str) -> std::io::Result<()> {
    let (rd, mut wr) = stream.into_split();
    let mut line = String::new();
    BufReader::new(rd.take(MAX_LINE)).read_line(&mut line).await?;
    let reply = match serde_json::from_str::<Envelope>(&line) {
        Ok(env) if ct_eq(&env.token, token) => handle(&app, env.msg).await,
        _ => json!({ "ok": false, "error": "unauthorized" }),
    };
    let mut out = reply.to_string();
    out.push('\n');
    wr.write_all(out.as_bytes()).await
}

async fn handle(app: &AppHandle, msg: Value) -> Value {
    let state = app.state::<AppState>();
    if let Some(browser) = msg.get("browser").and_then(Value::as_str) {
        state.extensions.mark(browser);
        let _ = app.emit("extension-seen", state.extensions.get());
    }
    match msg.get("type").and_then(Value::as_str) {
        Some("ping") => json!({ "ok": true, "running": true, "config": capture_config(&state.settings()) }),
        Some("show") => {
            crate::show_main_window(app);
            json!({ "ok": true })
        }
        Some("download") => {
            let Ok(d) = serde_json::from_value::<BrowserDownload>(msg) else {
                return json!({ "ok": false, "error": "invalid request" });
            };
            if inetfast_core::http::validate_url(&d.url).is_err() {
                return json!({ "ok": false, "error": "unsupported URL" });
            }
            let meta = RequestMeta {
                referrer: d.referrer,
                cookies: d.cookies,
                user_agent: d.user_agent,
            };
            if state.settings().browser.show_dialog {
                // Keep cookies on the Rust side; the UI only gets an opaque id.
                let pending_id = state.put_pending(meta);
                crate::show_main_window(app);
                let _ = app.emit(
                    "external-add",
                    json!({ "pendingId": pending_id, "url": d.url, "filename": d.filename, "fileSize": d.file_size }),
                );
                json!({ "ok": true, "queued": false })
            } else {
                let req = AddRequest {
                    url: d.url,
                    file_name: d.filename,
                    meta,
                    start: true,
                    ..Default::default()
                };
                match state.manager.add(req) {
                    Ok(rec) => {
                        let _ = app.emit("external-added", &rec.file_name);
                        crate::notify(app, crate::i18n::Key::DownloadStarted, &rec.file_name);
                        json!({ "ok": true, "queued": true })
                    }
                    Err(e) => json!({ "ok": false, "error": e.to_string() }),
                }
            }
        }
        _ => json!({ "ok": false, "error": "unknown message" }),
    }
}
