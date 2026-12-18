// Safe OS openers for folders and URLs without invoking cmd.exe shell parsing (SC-01).

use std::path::Path;
use std::process::Command;

/// Open a folder in the platform file manager without passing it through a shell.
pub fn open_folder(dir: &Path) -> Result<(), String> {
    let target = dir.to_string_lossy().to_string();
    #[cfg(target_os = "windows")]
    let status = Command::new("explorer.exe").arg(&target).spawn();
    #[cfg(target_os = "macos")]
    let status = Command::new("open").arg(&target).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let status = Command::new("xdg-open").arg(&target).spawn();

    status.map(|_| ()).map_err(|e| e.to_string())
}

/// Open an http/https URL in the default browser without cmd.exe metacharacter parsing.
pub fn open_in_browser(url: &str) -> Result<(), String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("only http:// and https:// URLs can be opened".to_string());
    }
    #[cfg(target_os = "windows")]
    let status = Command::new("rundll32.exe")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
    #[cfg(target_os = "macos")]
    let status = Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let status = Command::new("xdg-open").arg(url).spawn();

    status.map(|_| ()).map_err(|e| e.to_string())
}

/// Open a local file in the default text editor/viewer safely.
pub fn open_file(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err(format!("file does not exist: {}", path.display()));
    }
    let target = path.to_string_lossy().to_string();
    #[cfg(target_os = "windows")]
    let status = Command::new("rundll32.exe")
        .args(["shell32.dll,ShellExec_RunDLL", &target])
        .spawn();
    #[cfg(target_os = "macos")]
    let status = Command::new("open").arg(&target).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let status = Command::new("xdg-open").arg(&target).spawn();

    status.map(|_| ()).map_err(|e| e.to_string())
}

/// Open the official Windows Security -> App & browser control settings page.
pub fn open_windows_security() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer.exe")
            .arg("windowsdefender://appbrowser")
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Windows Security is only available on Windows".to_string())
    }
}
