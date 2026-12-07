//! Native messaging host mode. Browsers start this binary with the extension
//! origin as argument; messages are forwarded to the running app over the
//! local bridge (starting the app when needed).

use crate::paths;
use crate::settings::{self, AppSettings};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const MAX_MESSAGE: usize = 1024 * 1024;

/// Chrome passes `chrome-extension://<id>/`, Firefox passes the manifest path and add-on id.
pub fn is_invocation(args: &[String]) -> bool {
    args.iter()
        .skip(1)
        .any(|a| a.starts_with("chrome-extension://") || a == paths::FIREFOX_EXTENSION_ID)
}

/// Browser family of the calling extension, from the host arguments.
fn browser_family(args: &[String]) -> &'static str {
    if args.iter().skip(1).any(|a| a.starts_with("chrome-extension://")) {
        "chromium"
    } else {
        "firefox"
    }
}

pub fn run(args: &[String]) {
    let browser = browser_family(args);
    let mut stdin = std::io::stdin().lock();
    let mut stdout = std::io::stdout().lock();
    while let Some(mut msg) = read_message(&mut stdin) {
        if let Some(obj) = msg.as_object_mut() {
            obj.insert("browser".into(), json!(browser));
        }
        let reply = handle(msg);
        if write_message(&mut stdout, &reply).is_err() {
            break;
        }
    }
}

fn read_message(r: &mut impl Read) -> Option<Value> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len).ok()?;
    let len = u32::from_ne_bytes(len) as usize;
    if len == 0 || len > MAX_MESSAGE {
        return None;
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).ok()?;
    serde_json::from_slice(&buf).ok()
}

fn write_message(w: &mut impl Write, v: &Value) -> std::io::Result<()> {
    let data = serde_json::to_vec(v)?;
    w.write_all(&(data.len() as u32).to_ne_bytes())?;
    w.write_all(&data)?;
    w.flush()
}

fn handle(msg: Value) -> Value {
    match msg.get("type").and_then(Value::as_str) {
        // Answer pings locally so the extension works even when the app is closed.
        Some("ping") => {
            let s = AppSettings::load();
            json!({ "ok": true, "version": env!("CARGO_PKG_VERSION"), "running": forward(&msg).is_ok(), "config": settings::capture_config(&s) })
        }
        Some("download") | Some("show") => match forward(&msg).or_else(|_| launch_and_forward(&msg)) {
            Ok(v) => v,
            Err(e) => json!({ "ok": false, "error": e }),
        },
        _ => json!({ "ok": false, "error": "unknown message" }),
    }
}

#[derive(serde::Deserialize)]
pub struct BridgeInfo {
    pub port: u16,
    pub token: String,
}

fn forward(msg: &Value) -> Result<Value, String> {
    let data = std::fs::read(paths::bridge_file()).map_err(|_| "app not running")?;
    let info: BridgeInfo = serde_json::from_slice(&data).map_err(|_| "bad bridge file")?;
    let addr = SocketAddr::from(([127, 0, 0, 1], info.port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(800)).map_err(|_| "app not running")?;
    stream.set_read_timeout(Some(Duration::from_secs(10))).ok();
    stream.set_write_timeout(Some(Duration::from_secs(5))).ok();
    let mut line = serde_json::to_vec(&json!({ "token": info.token, "msg": msg })).map_err(|e| e.to_string())?;
    line.push(b'\n');
    stream.write_all(&line).map_err(|e| e.to_string())?;
    let mut reply = String::new();
    BufReader::new(stream.take(MAX_MESSAGE as u64))
        .read_line(&mut reply)
        .map_err(|e| e.to_string())?;
    serde_json::from_str(&reply).map_err(|_| "bad reply from app".to_string())
}

fn launch_and_forward(msg: &Value) -> Result<Value, String> {
    let exe = paths::launcher_exe().map_err(|e| e.to_string())?;
    spawn_detached(&exe).map_err(|e| format!("cannot start iNetFast: {e}"))?;
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        std::thread::sleep(Duration::from_millis(400));
        match forward(msg) {
            Ok(v) => return Ok(v),
            Err(e) if Instant::now() >= deadline => return Err(e),
            Err(_) => {}
        }
    }
}

fn spawn_detached(exe: &std::path::Path) -> std::io::Result<()> {
    let mut cmd = Command::new(exe);
    // Never inherit the browser's stdio pipes.
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        // Break away from the browser's job object so closing the host won't kill the app.
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_BREAKAWAY_FROM_JOB);
        if cmd.spawn().is_ok() {
            return Ok(());
        }
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    cmd.spawn().map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_browsers() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert!(is_invocation(&s(&["app", "chrome-extension://abc/"])));
        assert!(is_invocation(&s(&[
            "app",
            "/x/com.inetfast.host.json",
            paths::FIREFOX_EXTENSION_ID
        ])));
        assert!(!is_invocation(&s(&["app"])));
        assert_eq!(browser_family(&s(&["app", "chrome-extension://abc/"])), "chromium");
        assert_eq!(browser_family(&s(&["app", "/x.json", paths::FIREFOX_EXTENSION_ID])), "firefox");
    }

    #[test]
    fn framing_roundtrip() {
        let mut buf = Vec::new();
        write_message(&mut buf, &json!({"type":"ping"})).unwrap();
        let v = read_message(&mut buf.as_slice()).unwrap();
        assert_eq!(v["type"], "ping");
    }
}
