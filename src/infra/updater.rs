// Background GitHub release update detector & silent downloader.
//
// Queries `https://api.github.com/repos/nursahid/rustenv/releases/latest`
// using the system `curl.exe` (respecting Settings proxy) so zero extra HTTP
// crates are required. Never blocks the UI thread.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const GITHUB_RELEASES_API: &str = "https://api.github.com/repos/nursahid/rustenv/releases/latest";

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub download_url: String,
    pub notes: String,
}

pub enum UpdateEvent {
    Available(UpdateInfo),
    UpToDate,
    CheckFailed(String),
    DownloadFinished(Result<PathBuf, String>),
}

pub struct UpdateManager {
    tx: Sender<UpdateEvent>,
    rx: Receiver<UpdateEvent>,
    pub checking: bool,
    pub downloading: bool,
    pub manual_check: bool,
    pub available: Option<UpdateInfo>,
    pub prompt_open: bool,
    pub downloaded_path: Option<PathBuf>,
}

impl Default for UpdateManager {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdateManager {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            checking: false,
            downloading: false,
            manual_check: false,
            available: None,
            prompt_open: false,
            downloaded_path: None,
        }
    }

    pub fn check_now(&mut self, proxy: Option<String>, manual: bool) {
        if self.checking || self.downloading {
            return;
        }
        self.checking = true;
        self.manual_check = manual;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let ev = match fetch_latest_release(proxy.as_deref()) {
                Ok(Some(info)) => UpdateEvent::Available(info),
                Ok(None) => UpdateEvent::UpToDate,
                Err(e) => UpdateEvent::CheckFailed(e),
            };
            let _ = tx.send(ev);
        });
    }

    pub fn start_download(&mut self, info: &UpdateInfo, proxy: Option<String>) {
        if self.downloading {
            return;
        }
        self.downloading = true;
        self.prompt_open = false;
        let url = info.download_url.clone();
        let ver = info.version.clone();
        let tx = self.tx.clone();

        std::thread::spawn(move || {
            let res = download_update_file(&url, &ver, proxy.as_deref());
            let _ = tx.send(UpdateEvent::DownloadFinished(res));
        });
    }

    pub fn poll(&self) -> Vec<UpdateEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }
}

pub fn launch_installer(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err(format!("update file not found: {}", path.display()));
    }
    #[cfg(target_os = "windows")]
    {
        Command::new(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("failed to launch update installer: {}", e))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        Err("installer execution is only supported on Windows".to_string())
    }
}

/// Extract the first `MAJOR.MINOR.PATCH` semantic version found in `text`
/// (e.g. `"v0.2.21"` -> `"0.2.21"`, `"RustEnv-Setup-0.2.19.exe"` -> `"0.2.19"`).
pub fn extract_semver(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            let mut j = i;
            let mut dots = 0usize;
            let mut seg_digits = 0usize;
            while j < bytes.len() {
                let b = bytes[j];
                if b.is_ascii_digit() {
                    seg_digits += 1;
                    j += 1;
                } else if b == b'.' && seg_digits > 0 && dots < 2 {
                    dots += 1;
                    seg_digits = 0;
                    j += 1;
                } else {
                    break;
                }
            }
            if dots == 2 && seg_digits > 0 {
                let candidate = &text[start..j];
                if candidate.split('.').all(|p| p.parse::<u32>().is_ok()) {
                    return Some(candidate.to_string());
                }
            }
            i = j.max(i + 1);
            continue;
        }
        i += 1;
    }
    None
}

fn parse_semver_tuple(s: &str) -> Option<(u32, u32, u32)> {
    let ver = extract_semver(s)?;
    let mut it = ver.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    Some((
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
    ))
}

/// Compare semantic version strings (`"0.2.0"` vs `"v0.2.1"` -> `true`,
/// `"0.2.9"` vs `"RustEnv-Setup-0.2.19.exe"` -> `true`).
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver_tuple(current), parse_semver_tuple(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

/// Resolve the version string from a GitHub release JSON payload by checking
/// `tag_name`, the selected installer asset URL/filename, and release `name`.
fn resolve_release_version(
    tag: Option<&str>,
    asset_url: Option<&str>,
    release_name: Option<&str>,
) -> Option<String> {
    tag.and_then(extract_semver)
        .or_else(|| asset_url.and_then(extract_semver))
        .or_else(|| release_name.and_then(extract_semver))
}

fn curl_exe() -> &'static str {
    if Path::new(r"C:\Windows\System32\curl.exe").is_file() {
        r"C:\Windows\System32\curl.exe"
    } else {
        "curl"
    }
}

fn fetch_latest_release(proxy: Option<&str>) -> Result<Option<UpdateInfo>, String> {
    let mut cmd = Command::new(curl_exe());
    cmd.args([
        "-sL",
        "--fail",
        "--connect-timeout",
        "10",
        "--max-time",
        "15",
        "-H",
        "User-Agent: RustEnv-Updater",
        "-H",
        "Accept: application/vnd.github+json",
    ]);
    if let Some(p) = proxy {
        cmd.args(["-x", p]);
    }
    cmd.arg(GITHUB_RELEASES_API).stdin(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd
        .output()
        .map_err(|e| format!("could not run curl to check updates: {}", e))?;
    if !out.status.success() {
        return Err("no published GitHub release found yet".to_string());
    }
    let body = String::from_utf8_lossy(&out.stdout);
    let tag = json_str(&body, "\"tag_name\"");
    let release_name = json_str(&body, "\"name\"");
    let asset_url = find_installer_asset_url(&body);
    let version = resolve_release_version(
        tag.as_deref(),
        asset_url.as_deref(),
        release_name.as_deref(),
    )
    .ok_or_else(|| {
        format!(
            "GitHub release ({}) does not contain a recognizable version number",
            tag.as_deref().unwrap_or("unknown")
        )
    })?;
    if !is_newer_version(CURRENT_VERSION, &version) {
        return Ok(None);
    }

    let download_url = asset_url
        .or_else(|| json_str(&body, "\"html_url\""))
        .unwrap_or_else(|| "https://github.com/nursahid/rustenv/releases/latest".to_string());
    let notes = json_str(&body, "\"body\"")
        .unwrap_or_default()
        .lines()
        .take(4)
        .collect::<Vec<_>>()
        .join("\n");

    Ok(Some(UpdateInfo {
        version,
        download_url,
        notes,
    }))
}

fn download_update_file(url: &str, version: &str, proxy: Option<&str>) -> Result<PathBuf, String> {
    let safe_ver: String = version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
        .collect();
    let dest = std::env::temp_dir().join(format!("RustEnv-Setup-{}.exe", safe_ver));
    let part = std::env::temp_dir().join(format!("RustEnv-Setup-{}.exe.part", safe_ver));

    let mut cmd = Command::new(curl_exe());
    cmd.args([
        "-L",
        "--fail",
        "--silent",
        "--show-error",
        "--connect-timeout",
        "20",
        "-C",
        "-",
        "-o",
    ])
    .arg(&part);
    if let Some(p) = proxy {
        cmd.args(["-x", p]);
    }
    cmd.arg(url).stdin(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd
        .output()
        .map_err(|e| format!("failed launching curl for update download: {}", e))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "update download failed".to_string()
        } else {
            format!("update download failed: {}", err)
        });
    }
    if dest.exists() {
        let _ = std::fs::remove_file(&dest);
    }
    std::fs::rename(&part, &dest).map_err(|e| format!("failed saving update installer: {}", e))?;
    Ok(dest)
}

fn find_installer_asset_url(body: &str) -> Option<String> {
    let mut best_thin: Option<((u32, u32, u32), String)> = None;
    let mut fallback: Option<((u32, u32, u32), String)> = None;
    let mut search_from = 0usize;
    while let Some(pos) = body[search_from..].find("\"browser_download_url\"") {
        let start = search_from + pos + "\"browser_download_url\"".len();
        if let Some(url) = read_json_value_after_colon(&body[start..]) {
            let low = url.to_ascii_lowercase();
            if low.ends_with(".exe") && !low.contains("-private") {
                let ver = parse_semver_tuple(&url).unwrap_or((0, 0, 0));
                if !low.contains("nginx-php-mysql") && !low.contains("full") {
                    if best_thin.as_ref().map(|(v, _)| ver >= *v).unwrap_or(true) {
                        best_thin = Some((ver, url));
                    }
                } else if fallback.as_ref().map(|(v, _)| ver >= *v).unwrap_or(true) {
                    fallback = Some((ver, url));
                }
            }
        }
        search_from = start;
    }
    best_thin.or(fallback).map(|(_, u)| u)
}

fn json_str(body: &str, key: &str) -> Option<String> {
    let pos = body.find(key)?;
    read_json_value_after_colon(&body[pos + key.len()..])
}

fn read_json_value_after_colon(src: &str) -> Option<String> {
    let rest = src.trim_start().strip_prefix(':')?.trim_start();
    let after_q = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = after_q.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                'r' => {}
                't' => out.push('\t'),
                other => out.push(other),
            },
            other => out.push(other),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_versions_accurately() {
        assert!(is_newer_version("0.2.0", "v0.2.1"));
        assert!(is_newer_version("0.2.9", "0.2.19"));
        assert!(is_newer_version("0.2.9", "v0.2.21"));
        assert!(is_newer_version("0.2.0", "0.3.0"));
        assert!(is_newer_version("0.2.0", "v1.0.0"));
        assert!(!is_newer_version("0.2.0", "v0.2.0"));
        assert!(!is_newer_version("0.2.0", "0.1.9"));
        assert!(!is_newer_version("0.2.9", "pra-stable"));
    }

    #[test]
    fn resolves_version_from_asset_when_tag_is_non_semver() {
        let ver = resolve_release_version(
            Some("pra-stable"),
            Some("https://github.com/nursahid/rustenv/releases/download/pra-stable/RustEnv-Setup-0.2.19.exe"),
            Some("Release Tested"),
        );
        assert_eq!(ver.as_deref(), Some("0.2.19"));
        assert!(is_newer_version("0.2.9", ver.as_deref().unwrap()));
    }

    #[test]
    fn prefers_thin_setup_exe_from_release_assets() {
        let sample = r#"{
            "tag_name": "v0.3.0",
            "assets": [
                {"browser_download_url": "https://example.com/RustEnv-Setup-0.3.0-nginx-php-mysql.exe"},
                {"browser_download_url": "https://example.com/RustEnv-Setup-0.3.0.exe"}
            ]
        }"#;
        assert_eq!(
            find_installer_asset_url(sample).as_deref(),
            Some("https://example.com/RustEnv-Setup-0.3.0.exe")
        );
    }
}
