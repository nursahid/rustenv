// sql-web integration (assets/sources/sql-web) for RustEnv Database Management.
//
// Launches the compiled `sql-web` Rust/Axum web database browser against live
// MySQL, MariaDB, PostgreSQL, or SQLite databases, and supports building
// `sql-web.exe` directly from `assets/sources/sql-web` when not yet compiled.

use crate::model::app_base_dir;
use std::fs::OpenOptions;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct SqlWebManager {
    child: Option<Child>,
    pub port: u16,
    pub active_url: Option<String>,
    pub last_error: Option<String>,
    pub password: String,
    pub building: bool,
    build_rx: Option<Receiver<Result<PathBuf, String>>>,
}

impl Default for SqlWebManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SqlWebManager {
    pub fn new() -> Self {
        Self {
            child: None,
            port: 8089,
            active_url: None,
            last_error: None,
            password: "rustenv".to_string(),
            building: false,
            build_rx: None,
        }
    }

    pub fn source_dir() -> PathBuf {
        app_base_dir().join("assets").join("sources").join("sql-web")
    }

    pub fn bundled_exe_path() -> PathBuf {
        let name = if cfg!(windows) {
            "sql-web.exe"
        } else {
            "sql-web"
        };
        app_base_dir()
            .join("data")
            .join("sql-web")
            .join("bin")
            .join(name)
    }

    pub fn find_exe() -> Option<PathBuf> {
        let bundled = Self::bundled_exe_path();
        if bundled.is_file() {
            return Some(bundled);
        }
        let name = if cfg!(windows) {
            "sql-web.exe"
        } else {
            "sql-web"
        };
        let dev_release = Self::source_dir().join("target").join("release").join(name);
        if dev_release.is_file() {
            return Some(dev_release);
        }
        None
    }

    pub fn is_running(&mut self) -> bool {
        if let Some(c) = self.child.as_mut() {
            if c.try_wait().ok().flatten().is_none() {
                return true;
            }
            self.child = None;
            self.active_url = None;
        }
        false
    }

    pub fn launch(&mut self, db_url: &str, preferred_port: u16) -> Result<String, String> {
        self.last_error = None;
        let exe = Self::find_exe().ok_or_else(|| {
            let msg = "sql-web binary not built yet. Click 'Build sql-web' to compile assets/sources/sql-web.".to_string();
            self.last_error = Some(msg.clone());
            msg
        })?;

        self.stop();

        let port = (preferred_port..preferred_port.saturating_add(20))
            .find(|&p| TcpListener::bind(("127.0.0.1", p)).is_ok())
            .unwrap_or(preferred_port);

        let log_path = app_base_dir().join("data").join("sql-web").join("sql-web.log");
        if let Some(parent) = log_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let log_file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&log_path)
            .ok();

        let mut cmd = Command::new(&exe);
        cmd.args([
            "--host",
            "127.0.0.1",
            "--port",
            &port.to_string(),
            "--database-url",
            db_url,
            "--open",
        ])
        .env("SQL_WEB_PASSWORD", &self.password)
        .stdin(Stdio::null());

        if let Some(f) = log_file {
            if let Ok(ef) = f.try_clone() {
                cmd.stdout(Stdio::from(f)).stderr(Stdio::from(ef));
            } else {
                cmd.stdout(Stdio::null()).stderr(Stdio::from(f));
            }
        } else {
            cmd.stdout(Stdio::null()).stderr(Stdio::null());
        }
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd.spawn().map_err(|e| {
            let msg = format!("failed to launch sql-web ({}): {}", exe.display(), e);
            self.last_error = Some(msg.clone());
            msg
        })?;

        // Wait up to 3.5s for sql-web to either bind its HTTP port or exit with a DB error.
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        for _ in 0..35 {
            if let Ok(Some(_status)) = child.try_wait() {
                let raw = std::fs::read_to_string(&log_path).unwrap_or_default();
                let detail = raw
                    .lines()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("sql-web exited before listening (check database status & credentials)")
                    .trim()
                    .to_string();
                let hint = if detail.to_ascii_lowercase().contains("access denied") {
                    format!(
                        "{} — add password in Database URL (e.g. mysql://root:root@127.0.0.1:3306/mysql)",
                        detail
                    )
                } else {
                    detail
                };
                self.last_error = Some(hint.clone());
                return Err(hint);
            }
            if TcpStream::connect_timeout(&addr, Duration::from_millis(80)).is_ok() {
                let url = format!("http://127.0.0.1:{}/", port);
                self.child = Some(child);
                self.port = port;
                self.active_url = Some(url.clone());
                return Ok(url);
            }
            std::thread::sleep(Duration::from_millis(100));
        }

        let url = format!("http://127.0.0.1:{}/", port);
        self.child = Some(child);
        self.port = port;
        self.active_url = Some(url.clone());
        Ok(url)
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            #[cfg(windows)]
            {
                let pid = child.id();
                let mut tk = Command::new(r"C:\Windows\System32\taskkill.exe");
                tk.args(["/F", "/T", "/PID", &pid.to_string()])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .creation_flags(CREATE_NO_WINDOW);
                let _ = tk.status();
            }
            let _ = child.kill();
            let _ = child.wait();
        }
        self.active_url = None;
    }

    pub fn start_build(&mut self) -> Result<(), String> {
        if self.building {
            return Ok(());
        }
        let manifest = Self::source_dir().join("Cargo.toml");
        if !manifest.is_file() {
            return Err(format!(
                "sql-web source not found at {}",
                Self::source_dir().display()
            ));
        }
        let bundled_cargo = app_base_dir()
            .join("data")
            .join("rust")
            .join("bin")
            .join("cargo.exe");
        let cargo = if bundled_cargo.is_file() {
            bundled_cargo
        } else {
            PathBuf::from("cargo")
        };

        let dst = Self::bundled_exe_path();
        let src_dir = Self::source_dir();
        let (tx, rx) = mpsc::channel();
        self.building = true;
        self.build_rx = Some(rx);

        std::thread::spawn(move || {
            let res = (|| -> Result<PathBuf, String> {
                let mut cmd = Command::new(&cargo);
                cmd.args(["build", "--release"])
                    .current_dir(&src_dir)
                    .stdin(Stdio::null());
                #[cfg(windows)]
                cmd.creation_flags(CREATE_NO_WINDOW);
                let out = cmd
                    .output()
                    .map_err(|e| format!("failed to run cargo build for sql-web: {}", e))?;
                if !out.status.success() {
                    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    return Err(format!(
                        "sql-web build failed: {}",
                        err.lines().last().unwrap_or("cargo build error")
                    ));
                }
                let name = if cfg!(windows) {
                    "sql-web.exe"
                } else {
                    "sql-web"
                };
                let built = src_dir.join("target").join("release").join(name);
                if let Some(parent) = dst.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                std::fs::copy(&built, &dst)
                    .map_err(|e| format!("failed copying sql-web binary: {}", e))?;
                Ok(dst)
            })();
            let _ = tx.send(res);
        });
        Ok(())
    }

    pub fn poll_build(&mut self) -> Option<Result<PathBuf, String>> {
        let rx = self.build_rx.as_ref()?;
        match rx.try_recv() {
            Ok(res) => {
                self.building = false;
                self.build_rx = None;
                Some(res)
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.building = false;
                self.build_rx = None;
                Some(Err("sql-web build worker stopped unexpectedly".to_string()))
            }
        }
    }
}

impl Drop for SqlWebManager {
    fn drop(&mut self) {
        self.stop();
    }
}
