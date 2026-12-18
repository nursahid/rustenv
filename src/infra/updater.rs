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

/// Compare semantic version strings (`"0.2.0"` vs `"v0.2.1"` -> `true`).
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    let parse = |s: &str| -> (u32, u32, u32) {
        let clean = s
            .trim()
            .trim_start_matches(['v', 'V'])
            .split(['-', '+'])
            .next()
            .unwrap_or("");
        let mut it = clean.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
        (
            it.next().unwrap_or(0),
            it.next().unwrap_or(0),
            it.next().unwrap_or(0),
        )
    };
    parse(candidate) > parse(current)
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
    let tag = json_str(&body, "\"tag_name\"")
        .ok_or_else(|| "GitHub release response missing tag_name".to_string())?;
    if !is_newer_version(CURRENT_VERSION, &tag) {
        return Ok(None);
    }

    let version = tag.trim_start_matches(['v', 'V']).to_string();
    let download_url = find_installer_asset_url(&body)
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
    let mut fallback: Option<String> = None;
    let mut search_from = 0usize;
    while let Some(pos) = body[search_from..].find("\"browser_download_url\"") {
        let start = search_from + pos + "\"browser_download_url\"".len();
        if let Some(url) = read_json_value_after_colon(&body[start..]) {
            let low = url.to_ascii_lowercase();
            if low.ends_with(".exe") {
                if !low.contains("nginx-php-mysql") && !low.contains("full") {
                    return Some(url);
                }
                if fallback.is_none() {
                    fallback = Some(url);
                }
            }
        }
        search_from = start;
    }
    fallback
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
        assert!(is_newer_version("0.2.0", "0.3.0"));
        assert!(is_newer_version("0.2.0", "v1.0.0"));
        assert!(!is_newer_version("0.2.0", "v0.2.0"));
        assert!(!is_newer_version("0.2.0", "0.1.9"));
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
