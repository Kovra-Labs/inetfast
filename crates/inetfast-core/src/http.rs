use crate::config::{EngineConfig, ProxyMode};
use crate::error::{Error, Result};
use crate::filename;
use crate::model::RequestMeta;
use reqwest::header::{self, HeaderMap, HeaderValue};
use reqwest::{Client, RequestBuilder, StatusCode};
use std::time::Duration;

pub fn build_client(cfg: &EngineConfig) -> Result<Client> {
    let mut b = Client::builder()
        .connect_timeout(Duration::from_secs(cfg.connect_timeout_secs))
        .read_timeout(Duration::from_secs(cfg.read_timeout_secs))
        .redirect(reqwest::redirect::Policy::limited(15))
        .user_agent(cfg.user_agent.clone())
        .tcp_keepalive(Duration::from_secs(30));
    b = match &cfg.proxy {
        ProxyMode::System => b,
        ProxyMode::None => b.no_proxy(),
        ProxyMode::Custom(url) => b.proxy(reqwest::Proxy::all(url.trim()).map_err(|_| Error::Config("invalid proxy URL".into()))?),
    };
    b.build().map_err(|e| Error::Config(e.to_string()))
}

pub fn validate_url(raw: &str) -> Result<url::Url> {
    let u = url::Url::parse(raw.trim()).map_err(|_| Error::InvalidUrl)?;
    match u.scheme() {
        "http" | "https" if u.host().is_some() => Ok(u),
        _ => Err(Error::InvalidUrl),
    }
}

fn header_value(v: &str) -> Option<HeaderValue> {
    HeaderValue::from_str(v).ok()
}

pub fn request(client: &Client, url: &str, meta: &RequestMeta) -> RequestBuilder {
    let mut h = HeaderMap::new();
    // Raw bytes only; compressed bodies would break range offsets.
    h.insert(header::ACCEPT_ENCODING, HeaderValue::from_static("identity"));
    if let Some(v) = meta.referrer.as_deref().and_then(header_value) {
        h.insert(header::REFERER, v);
    }
    if let Some(v) = meta.cookies.as_deref().and_then(header_value) {
        h.insert(header::COOKIE, v);
    }
    if let Some(v) = meta.user_agent.as_deref().and_then(header_value) {
        h.insert(header::USER_AGENT, v);
    }
    client.get(url).headers(h)
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ProbeInfo {
    pub total_size: Option<u64>,
    pub resumable: bool,
    pub file_name: Option<String>,
    pub content_type: Option<String>,
}

/// Ask for the first byte to learn size, range support and file name.
pub async fn probe(client: &Client, url: &str, meta: &RequestMeta) -> Result<ProbeInfo> {
    let resp = request(client, url, meta).header(header::RANGE, "bytes=0-0").send().await?;
    let status = resp.status();
    if !status.is_success() {
        return Err(Error::Http(status.as_u16()));
    }
    let headers = resp.headers();
    let get = |k: header::HeaderName| headers.get(k).and_then(|v| v.to_str().ok()).map(str::to_string);

    let content_type = get(header::CONTENT_TYPE);
    let (total_size, resumable) = if status == StatusCode::PARTIAL_CONTENT {
        let total = get(header::CONTENT_RANGE).and_then(|cr| cr.rsplit('/').next().and_then(|t| t.trim().parse::<u64>().ok()));
        (total, total.is_some())
    } else {
        (resp.content_length().filter(|_| get(header::CONTENT_ENCODING).is_none()), false)
    };

    let mut file_name = get(header::CONTENT_DISPOSITION)
        .and_then(|cd| filename::from_content_disposition(&cd))
        .or_else(|| filename::from_url(resp.url().as_str()))
        .map(|n| filename::sanitize(&n));
    if let (Some(name), Some(ct)) = (&mut file_name, &content_type) {
        if filename::split_ext(name).1.is_empty() {
            if let Some(ext) = filename::ext_from_mime(ct) {
                name.push('.');
                name.push_str(ext);
            }
        }
    }
    drop(resp);
    Ok(ProbeInfo {
        total_size,
        resumable,
        file_name,
        content_type,
    })
}
