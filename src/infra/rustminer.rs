// Native Rustminer desktop database manager launcher (SQLite, MySQL, MariaDB, PostgreSQL).
//
// Launches `data/rustminer/bin/rustminer.exe` as an independent native desktop
// window (built from `F:\rust-projects\rustminer`). If Rustminer is already open,
// restores and brings its window to the foreground.

use crate::model::app_base_dir;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

#[cfg(windows)]
const SW_SHOW: i32 = 5;
#[cfg(windows)]
const SW_RESTORE: i32 = 9;

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn FindWindowW(lp_class_name: *const u16, lp_window_name: *const u16) -> isize;
    fn ShowWindow(hwnd: isize, n_cmd_show: i32) -> i32;
    fn SetForegroundWindow(hwnd: isize) -> i32;
}

#[cfg(windows)]
fn focus_existing_rustminer() -> bool {
    for title in ["Rustminer — database manager\0", "Rustminer\0"] {
        let wide: Vec<u16> = title.encode_utf16().collect();
        unsafe {
            let hwnd = FindWindowW(std::ptr::null(), wide.as_ptr());
            if hwnd != 0 {
                ShowWindow(hwnd, SW_SHOW);
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
                return true;
            }
        }
    }
    false
}

#[cfg(not(windows))]
fn focus_existing_rustminer() -> bool {
    false
}

pub struct RustminerManager {
    child: Option<Child>,
}

impl Default for RustminerManager {
    fn default() -> Self {
        Self::new()
    }
}

impl RustminerManager {
    pub fn new() -> Self {
        Self { child: None }
    }

    pub fn bundled_exe_path() -> PathBuf {
        let name = if cfg!(windows) {
            "rustminer.exe"
        } else {
            "rustminer"
        };
        app_base_dir()
            .join("data")
            .join("rustminer")
            .join("bin")
            .join(name)
    }

    pub fn find_exe() -> Option<PathBuf> {
        let bundled = Self::bundled_exe_path();
        if bundled.is_file() {
            return Some(bundled);
        }
        let dev_path = PathBuf::from(r"F:\rust-projects\rustminer\target\release\rustminer.exe");
        if dev_path.is_file() {
            return Some(dev_path);
        }
        None
    }

    pub fn is_running(&mut self) -> bool {
        if let Some(c) = self.child.as_mut() {
            if c.try_wait().ok().flatten().is_none() {
                return true;
            }
            self.child = None;
        }
        false
    }

    pub fn launch(&mut self) -> Result<(), String> {
        if self.is_running() && focus_existing_rustminer() {
            return Ok(());
        }
        let exe = Self::find_exe().ok_or_else(|| {
            format!(
                "rustminer.exe not found in {}",
                Self::bundled_exe_path().display()
            )
        })?;

        let mut cmd = Command::new(&exe);
        if let Some(dir) = exe.parent() {
            cmd.current_dir(dir);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        let child = cmd
            .spawn()
            .map_err(|e| format!("failed to launch Rustminer ({}): {}", exe.display(), e))?;
        self.child = Some(child);
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
