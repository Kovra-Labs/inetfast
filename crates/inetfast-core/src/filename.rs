use percent_encoding::percent_decode_str;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const MAX_NAME_BYTES: usize = 200;
const WINDOWS_RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4",
    "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Make an untrusted name safe as a single path component on Linux and Windows.
pub fn sanitize(name: &str) -> String {
    // Keep only the last component so "../../x" or "C:\\x" can't escape the folder.
    let last = name.rsplit(['/', '\\']).next().unwrap_or("");
    let mut out: String = last
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    out = out.trim().trim_end_matches(['.', ' ']).trim_start_matches('.').to_string();

    let stem = out.split('.').next().unwrap_or("").to_ascii_uppercase();
    if WINDOWS_RESERVED.contains(&stem.as_str()) {
        out = format!("_{out}");
    }
    if out.len() > MAX_NAME_BYTES {
        out = truncate_keep_ext(&out, MAX_NAME_BYTES);
    }
    if out.is_empty() {
        out = "download".to_string();
    }
    out
}

fn truncate_keep_ext(name: &str, max: usize) -> String {
    let (stem, ext) = split_ext(name);
    let ext = if ext.len() > 20 { "" } else { ext };
    let budget = max.saturating_sub(ext.len() + 1);
    let mut cut = budget.min(stem.len());
    while !stem.is_char_boundary(cut) {
        cut -= 1;
    }
    if ext.is_empty() {
        stem[..cut].to_string()
    } else {
        format!("{}.{}", &stem[..cut], ext)
    }
}

pub fn split_ext(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 && i < name.len() - 1 => (&name[..i], &name[i + 1..]),
        _ => (name, ""),
    }
}

/// Parse `filename*=` (RFC 5987) or `filename=` from a Content-Disposition header.
pub fn from_content_disposition(header: &str) -> Option<String> {
    let mut plain = None;
    for part in header.split(';').map(str::trim) {
        let Some((key, value)) = part.split_once('=') else { continue };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        if key == "filename*" {
            // charset'lang'percent-encoded
            let encoded = value.splitn(3, '\'').nth(2).unwrap_or(value);
            let decoded = percent_decode_str(encoded.trim_matches('"')).decode_utf8_lossy();
            if !decoded.is_empty() {
                return Some(decoded.into_owned());
            }
        } else if key == "filename" {
            let v = value.trim_matches('"');
            if !v.is_empty() {
                plain = Some(percent_decode_str(v).decode_utf8_lossy().into_owned());
            }
        }
    }
    plain
}

pub fn from_url(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    let seg = parsed.path_segments()?.rfind(|s| !s.is_empty())?;
    let decoded = percent_decode_str(seg).decode_utf8_lossy().into_owned();
    (!decoded.is_empty()).then_some(decoded)
}

pub fn ext_from_mime(mime: &str) -> Option<&'static str> {
    let m = mime.split(';').next()?.trim().to_ascii_lowercase();
    Some(match m.as_str() {
        "application/zip" => "zip",
        "application/pdf" => "pdf",
        "application/x-7z-compressed" => "7z",
        "application/vnd.rar" | "application/x-rar-compressed" => "rar",
        "application/gzip" => "gz",
        "application/x-msdownload" => "exe",
        "application/x-iso9660-image" => "iso",
        "video/mp4" => "mp4",
        "video/x-matroska" => "mkv",
        "video/webm" => "webm",
        "audio/mpeg" => "mp3",
        "audio/flac" => "flac",
        "image/jpeg" => "jpg",
        "image/png" => "png",
        _ => return None,
    })
}

/// Return a path that doesn't exist yet and isn't reserved, e.g. `file (1).zip`.
pub fn unique_path(dir: &Path, name: &str, reserved: &HashSet<PathBuf>) -> PathBuf {
    let taken = |p: &Path| {
        p.exists()
            || reserved.contains(p)
            || p.with_file_name(format!("{}.inetfast-part", p.file_name().unwrap_or_default().to_string_lossy()))
                .exists()
    };
    let first = dir.join(name);
    if !taken(&first) {
        return first;
    }
    let (stem, ext) = split_ext(name);
    for i in 1..10_000 {
        let candidate = if ext.is_empty() {
            format!("{stem} ({i})")
        } else {
            format!("{stem} ({i}).{ext}")
        };
        let p = dir.join(candidate);
        if !taken(&p) {
            return p;
        }
    }
    dir.join(format!("{}-{}", crate::model::now_ms(), name))
}

pub fn category_of(name: &str) -> &'static str {
    let ext = split_ext(name).1.to_ascii_lowercase();
    match ext.as_str() {
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" | "m4v" | "mpg" | "mpeg" | "3gp" | "ts" => "Video",
        "mp3" | "flac" | "wav" | "aac" | "ogg" | "m4a" | "wma" | "opus" => "Music",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "odt" | "ods" | "epub" | "csv" | "rtf" => "Documents",
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "zst" | "tgz" | "iso" => "Compressed",
        "exe" | "msi" | "deb" | "rpm" | "appimage" | "apk" | "dmg" | "pkg" | "bin" | "run" | "flatpak" | "snap" => "Programs",
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "avif" | "tiff" => "Images",
        _ => "Other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_blocks_traversal_and_reserved() {
        assert_eq!(sanitize("../../etc/passwd"), "passwd");
        assert_eq!(sanitize("..\\..\\win.ini"), "win.ini");
        assert_eq!(sanitize("CON.txt"), "_CON.txt");
        assert_eq!(sanitize("a<b>:c?.zip"), "a_b__c_.zip");
        assert_eq!(sanitize("..."), "download");
        assert_eq!(sanitize(".bashrc"), "bashrc");
        assert_eq!(sanitize("x\u{0}y\n.bin"), "x_y_.bin");
        assert!(sanitize(&"a".repeat(500)).len() <= MAX_NAME_BYTES);
    }

    #[test]
    fn content_disposition() {
        assert_eq!(
            from_content_disposition("attachment; filename=\"a b.zip\"").as_deref(),
            Some("a b.zip")
        );
        assert_eq!(
            from_content_disposition("attachment; filename=x.zip; filename*=UTF-8''%E2%82%AC%20rates.zip").as_deref(),
            Some("€ rates.zip")
        );
        assert_eq!(from_content_disposition("inline"), None);
    }

    #[test]
    fn url_names() {
        assert_eq!(from_url("https://h/a/b/My%20File.iso?x=1").as_deref(), Some("My File.iso"));
        assert_eq!(from_url("https://h/"), None);
    }

    #[test]
    fn categories() {
        assert_eq!(category_of("a.MP4"), "Video");
        assert_eq!(category_of("setup.exe"), "Programs");
        assert_eq!(category_of("noext"), "Other");
    }
}
