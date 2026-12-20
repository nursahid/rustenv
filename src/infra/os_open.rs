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

/// Open an http/https URL in a dedicated frameless app window (Edge/Chrome `--app=`)
/// on Windows so local web GUIs like n8n behave like native desktop apps, falling back
/// to the default browser when unavailable.
pub fn open_app_window(url: &str) -> Result<(), String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("only http:// and https:// URLs can be opened".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        let app_arg = format!("--app={}", url);
        let candidates = [
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
        ];
        for browser in candidates {
            if Path::new(browser).is_file()
                && Command::new(browser).arg(&app_arg).spawn().is_ok()
            {
                return Ok(());
            }
        }
    }
    open_in_browser(url)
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

/// Open the native Windows Explorer folder picker dialog (`FolderBrowserDialog`)
/// and return the selected directory path, or `None` if cancelled.
pub fn browse_folder_native(initial_dir: &str) -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let ps = if Path::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe").is_file()
        {
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
        } else {
            "powershell.exe"
        };
        let init = initial_dir.replace('\'', "''");
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
             $d.Description = 'Select folder for site'; \
             $d.UseDescriptionForTitle = $true; \
             if (Test-Path '{init}') {{ $d.SelectedPath = (Resolve-Path '{init}').Path }}; \
             if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ Write-Output $d.SelectedPath }}",
            init = init
        );
        let out = Command::new(ps)
            .args(["-STA", "-NoProfile", "-NonInteractive", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if picked.is_empty() {
            None
        } else {
            Some(picked)
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = initial_dir;
        None
    }
}

/// Open the native Windows Explorer file picker dialog (`OpenFileDialog`) to pick
/// a custom executable binary for a service.
pub fn browse_file_native(initial_path: &str, title: &str) -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let ps = if Path::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe").is_file()
        {
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
        } else {
            "powershell.exe"
        };
        let init_dir = Path::new(initial_path)
            .parent()
            .filter(|p| p.is_dir())
            .map(|p| p.display().to_string())
            .unwrap_or_default()
            .replace('\'', "''");
        let safe_title = title.replace('\'', "''");
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.OpenFileDialog; \
             $d.Title = '{title}'; \
             $d.Filter = 'Executables (*.exe;*.cmd;*.bat)|*.exe;*.cmd;*.bat|All files (*.*)|*.*'; \
             if ('{dir}' -ne '' -and (Test-Path '{dir}')) {{ $d.InitialDirectory = '{dir}' }}; \
             if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ Write-Output $d.FileName }}",
            title = safe_title,
            dir = init_dir
        );
        let out = Command::new(ps)
            .args(["-STA", "-NoProfile", "-NonInteractive", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if picked.is_empty() {
            None
        } else {
            Some(picked)
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (initial_path, title);
        None
    }
}
