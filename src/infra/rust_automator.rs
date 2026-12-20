// Bundled Rust Automator local AI automation engine launcher.
//
// Runs `apps/rust-automator/bin/rust-automator.exe serve` in the background
// (port 8088), automatically pointing `LLM_BASE_URL` at whichever local AI
// backend (Ollama :11434 or llama.cpp :8080) is currently active in RustEnv.

use std::fs::OpenOptions;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct RustAutomatorManager {
    child: Option<Child>,
    pub active_backend: String,
}

impl Default for RustAutomatorManager {
    fn default() -> Self {
        Self::new()
    }
}

impl RustAutomatorManager {
    pub fn new() -> Self {
        Self {
            child: None,
            active_backend: String::new(),
        }
    }

    pub fn app_dir() -> PathBuf {
        crate::model::apps_dir().join("rust-automator")
    }

    pub fn bundled_exe_path() -> PathBuf {
        let name = if cfg!(windows) {
            "rust-automator.exe"
        } else {
            "rust-automator"
        };
        Self::app_dir().join("bin").join(name)
    }

    pub fn config_dir() -> PathBuf {
        Self::app_dir().join("config")
    }

    pub fn log_path() -> PathBuf {
        Self::app_dir().join("logs").join("rust-automator.log")
    }

    pub fn find_exe() -> Option<PathBuf> {
        let bundled = Self::bundled_exe_path();
        if bundled.is_file() {
            return Some(bundled);
        }
        let dev = PathBuf::from(
            r"F:\rust-projects\rustenv\assets\sources\rust-automator\target\release\rust-automator.exe",
        );
        if dev.is_file() {
            return Some(dev);
        }
        None
    }

    pub fn visual_bundled_exe_path() -> PathBuf {
        let name = if cfg!(windows) {
            "rust-visual-automator.exe"
        } else {
            "rust-visual-automator"
        };
        crate::model::apps_dir()
            .join("rust-visual-automator")
            .join("bin")
            .join(name)
    }

    pub fn find_visual_exe() -> Option<PathBuf> {
        let bundled = Self::visual_bundled_exe_path();
        if bundled.is_file() {
            return Some(bundled);
        }
        None
    }

    pub fn launch_visual(&mut self) -> Result<(), String> {
        let exe = Self::find_visual_exe().ok_or_else(|| {
            format!(
                "rust-visual-automator.exe not found in {}",
                Self::visual_bundled_exe_path().display()
            )
        })?;
        let mut cmd = Command::new(&exe);
        if let Some(dir) = exe.parent() {
            cmd.current_dir(dir);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("failed to launch Rust Visual Automator: {}", e))
    }

    pub fn is_running(&mut self) -> bool {
        if let Some(c) = self.child.as_mut() {
            if c.try_wait().ok().flatten().is_none() {
                return true;
            }
            self.child = None;
            self.active_backend.clear();
        }
        false
    }

    pub fn start(&mut self, llm_base_url: &str, backend_label: &str) -> Result<u32, String> {
        if self.is_running() {
            return Ok(self.child.as_ref().map(|c| c.id()).unwrap_or(0));
        }
        let exe = Self::find_exe().ok_or_else(|| {
            format!(
                "rust-automator.exe not found in {}",
                Self::bundled_exe_path().display()
            )
        })?;

        let app_root = Self::app_dir();
        let cfg_dir = Self::config_dir();
        let log_file_path = Self::log_path();
        let data_dir = crate::model::service_data_dir("rust-automator");
        let _ = std::fs::create_dir_all(&cfg_dir);
        let _ = std::fs::create_dir_all(&data_dir);
        if let Some(p) = log_file_path.parent() {
            let _ = std::fs::create_dir_all(p);
        }

        let db_url = format!(
            "sqlite://{}?mode=rwc",
            data_dir
                .join("automator.db")
                .display()
                .to_string()
                .replace('\\', "/")
        );

        let mut cmd = Command::new(&exe);
        cmd.arg("serve")
            .current_dir(&app_root)
            .env("CONFIG_DIR", &cfg_dir)
            .env("DATABASE_URL", &db_url)
            .env("SERVER_BIND", "127.0.0.1:8088")
            .env("LLM_BASE_URL", llm_base_url)
            .env("WEBHOOK_TOKEN", "rustenv-local-token")
            .stdin(Stdio::null());

        if let Ok(file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_file_path)
        {
            if let Ok(err_file) = file.try_clone() {
                cmd.stdout(Stdio::from(file));
                cmd.stderr(Stdio::from(err_file));
            }
        } else {
            cmd.stdout(Stdio::null()).stderr(Stdio::null());
        }

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let child = cmd
            .spawn()
            .map_err(|e| format!("failed to launch Rust Automator ({}): {}", exe.display(), e))?;
        let pid = child.id();
        self.child = Some(child);
        self.active_backend = backend_label.to_string();
        Ok(pid)
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.active_backend.clear();
    }
}

impl Drop for RustAutomatorManager {
    fn drop(&mut self) {
        self.stop();
    }
}
