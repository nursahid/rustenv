// Real process manager for local services (Fase 3).
//
// Spawns actual executables from `<bins_dir>/<id>/bin/<exe>`, captures
// stdout/stderr into `data/<id>/logs/<id>.log`, tracks real OS PIDs, and
// detects exited children via `try_wait()`.
//
// For CLI toolchains (port == 0 in Lang/Other/AiCode, such as Rust/cargo.exe),
// verifies the binary via `--version` and tracks an active toolchain session.

use crate::bins;
use crate::model::{Group, Service};
use std::collections::{HashMap, HashSet};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

#[cfg(windows)]
use std::os::windows::fs::OpenOptionsExt;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct ProcessManager {
    children: HashMap<String, Child>,
    child_meta: HashMap<String, (PathBuf, u16)>,
    pg_managed: HashMap<String, (PathBuf, PathBuf, u16)>,
    active_toolchains: HashSet<String>,
}

impl Default for ProcessManager {
    fn default() -> Self {
        Self::new()
    }
}

fn is_cli_toolchain(s: &Service) -> bool {
    (s.port == 0 || s.id == "flutter") && matches!(s.group, Group::Lang | Group::Other | Group::AiCode)
}

impl ProcessManager {
    pub fn new() -> Self {
        Self {
            children: HashMap::new(),
            child_meta: HashMap::new(),
            pg_managed: HashMap::new(),
            active_toolchains: HashSet::new(),
        }
    }

    /// Gracefully reload Nginx so newly added, edited, or imported vhosts
    /// take effect immediately without stopping active connections.
    pub fn reload_nginx(&self, s: &Service) -> Result<(), String> {
        let exe = bins::program_path(s);
        if !exe.is_file() {
            return Err(format!("nginx binary not found at {}", exe.display()));
        }
        let bin_dir = exe.parent().unwrap_or_else(|| Path::new("."));
        let svc_root = bin_dir.parent().unwrap_or(bin_dir);
        prepare_service_runtime(s, &exe)?;
        let conf_path = nginx_runtime_conf_path(svc_root);
        let mut cmd = build_base_command(&exe);
        cmd.current_dir(bin_dir)
            .arg("-p")
            .arg(bin_dir)
            .arg("-c")
            .arg(&conf_path)
            .arg("-s")
            .arg("reload")
            .stdin(Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let out = cmd.output().map_err(|e| format_launch_error(&exe, &e))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if err.is_empty() {
                "nginx -s reload failed".to_string()
            } else {
                err
            });
        }
        Ok(())
    }

    /// Spawn the real service executable (or activate a verified CLI toolchain).
    /// Returns the real OS PID on success.
    pub fn start(&mut self, s: &Service) -> Result<u32, String> {
        let exe = bins::program_path(s);
        if !exe.is_file() {
            return Err(format!(
                "program '{}' not found in {}",
                bins::program_name(s),
                bins::folder(s).display()
            ));
        }

        let log_path = Path::new(&s.log_path);
        if let Some(parent) = log_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        // CLI toolchains (e.g. Rust cargo.exe, Go, Node, Python, Git) are not
        // background daemons: verify the binary runs cleanly with `--version`
        // and mark the toolchain active until Stopped.
        if is_cli_toolchain(s) {
            let ver_arg = if s.id == "golang" { "version" } else { "--version" };
            if s.id == "ruby" {
                ensure_ruby_sxs_runtime(&exe);
            } else if s.id == "java" {
                if let Some(svc_root) = exe.parent().and_then(|d| d.parent()) {
                    ensure_java_security_conf(svc_root);
                }
            }
            // For Flutter, verify SDK metadata + native `dart.exe --version` directly
            // (<300ms, never hangs on `flutter.bat` lockfile/WHERE/git checks).
            if s.id == "flutter" {
                let check_exe = resolve_valid_flutter_exe(&exe)?;
                let sdk_root = check_exe
                    .parent()
                    .and_then(|d| d.parent())
                    .unwrap_or_else(|| Path::new("."));
                let dart_exe = sdk_root
                    .join("bin")
                    .join("cache")
                    .join("dart-sdk")
                    .join("bin")
                    .join(if cfg!(windows) { "dart.exe" } else { "dart" });
                let mut ver_summary = String::new();
                if dart_exe.is_file() {
                    let mut dcmd = build_base_command(&dart_exe);
                    dcmd.arg("--version").stdin(Stdio::null());
                    #[cfg(windows)]
                    dcmd.creation_flags(CREATE_NO_WINDOW);
                    if let Ok(out) = dcmd.output() {
                        if out.status.success() {
                            let s_out = String::from_utf8_lossy(&out.stdout);
                            let s_err = String::from_utf8_lossy(&out.stderr);
                            let line = s_out
                                .lines()
                                .chain(s_err.lines())
                                .find(|l| !l.trim().is_empty())
                                .unwrap_or("Dart SDK ready");
                            ver_summary = line.trim().to_string();
                        }
                    }
                }
                let fl_ver = std::fs::read_to_string(sdk_root.join("version"))
                    .or_else(|_| std::fs::read_to_string(sdk_root.join("VERSION")))
                    .unwrap_or_else(|_| s.version().to_string());
                let summary = if ver_summary.is_empty() {
                    format!("Flutter {} ({})", fl_ver.trim(), sdk_root.display())
                } else {
                    format!("Flutter {} • {}", fl_ver.trim(), ver_summary)
                };
                // Replace stale old WHERE/git error log with clean active session entry
                if let Ok(mut f) = OpenOptions::new()
                    .create(true)
                    .write(true)
                    .truncate(true)
                    .open(log_path)
                {
                    let _ = writeln!(f, "toolchain active: {}", summary);
                }
                self.active_toolchains.insert(s.id.clone());
                return Ok(std::process::id());
            }
            let check_exe = if s.id == "git" {
                resolve_valid_git_exe(&exe)?
            } else {
                exe.clone()
            };
            let mut cmd = build_base_command(&check_exe);
            if s.id == "golang" {
                if let Some(svc_root) = check_exe.parent().and_then(|d| d.parent()) {
                    cmd.env("GOROOT", svc_root);
                }
            } else if s.id == "dotnet" {
                if let Some(sys_root) = ensure_dotnet_host_runtime(&check_exe) {
                    cmd.env("DOTNET_ROOT", sys_root);
                }
            } else if s.id == "copilotcli" {
                // Isolate Copilot SEA extraction cache inside RustEnv so broken
                // user AppData\Local\copilot NTFS junctions never fail with errno -4094.
                let cache_dir = crate::model::binary_dir().join("copilotcli").join("cache");
                let _ = std::fs::create_dir_all(&cache_dir);
                cmd.env("LOCALAPPDATA", &cache_dir);
            }
            cmd.arg(ver_arg).stdin(Stdio::null());
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
            let out = cmd.output().map_err(|e| format_launch_error(&check_exe, &e))?;
            if !out.status.success() {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                let out_txt = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let detail = if !err.is_empty() {
                    err
                } else if !out_txt.is_empty() {
                    out_txt
                } else {
                    "non-zero exit".to_string()
                };
                return Err(format!("{} check failed: {}", s.name, detail));
            }
            let ver_line = String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .unwrap_or("ready")
                .trim()
                .to_string();
            if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(log_path) {
                let _ = writeln!(f, "toolchain active: {}", ver_line);
            }
            self.active_toolchains.insert(s.id.clone());
            return Ok(std::process::id());
        }

        if let Some(child) = self.children.get_mut(&s.id) {
            if child.try_wait().ok().flatten().is_none() {
                return Ok(child.id());
            }
        }

        // If a previous RustEnv session was force-closed, an orphan copy of this
        // exact bundled executable may still hold the port or InnoDB file lock
        // (`ibdata1`). Clean up ONLY stale processes matching this exact exe path
        // so external services (e.g. FlyEnv) are never touched.
        cleanup_stale_orphan(s, &exe);

        // Service-specific pre-start setup (MariaDB datadir init, Nginx conf/logs/temp).
        prepare_service_runtime(s, &exe)?;

        if s.id == "rabbitmq" && find_erlang_home().is_none() {
            return Err(
                "ERLANG_HOME not found (erl.exe missing). Click Uninstall then Install on RabbitMQ to auto-install portable Erlang/OTP, or install Erlang/OTP."
                    .to_string(),
            );
        }

        // On Windows, PostgreSQL refuses to run directly under an Administrator token.
        // Using PostgreSQL's own `pg_ctl.exe start` automatically drops Admin privileges
        // via CreateRestrictedToken and manages clean startup & shutdown.
        #[cfg(windows)]
        if s.id == "postgresql" {
            let bin_dir = exe.parent().unwrap_or_else(|| Path::new("."));
            let pg_ctl = bin_dir.join("pg_ctl.exe");
            if pg_ctl.is_file() {
                let data_dir = crate::model::service_data_dir("postgresql");
                let mut cmd = Command::new(&pg_ctl);
                cmd.args([
                    "start",
                    "-w",
                    "-D",
                    &data_dir.display().to_string(),
                    "-l",
                    &log_path.display().to_string(),
                    "-o",
                    &format!("-p {} -h 127.0.0.1", s.port),
                ])
                .current_dir(bin_dir)
                .stdin(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW);
                let out = cmd.output().map_err(|e| format_launch_error(&pg_ctl, &e))?;
                if !out.status.success() {
                    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    let msg = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    return Err(format!(
                        "PostgreSQL pg_ctl start failed: {}",
                        if !err.is_empty() { err } else { msg }
                    ));
                }
                let pid = std::fs::read_to_string(data_dir.join("postmaster.pid"))
                    .ok()
                    .and_then(|t| t.lines().next().and_then(|l| l.trim().parse::<u32>().ok()))
                    .unwrap_or(1);
                self.pg_managed
                    .insert(s.id.clone(), (pg_ctl, data_dir, s.port));
                return Ok(pid);
            }
        }

        let log_file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_path)
            .ok();

        let mut cmd = build_base_command(&exe);
        if let Some(dir) = exe.parent() {
            cmd.current_dir(dir);
        }
        apply_default_args(&mut cmd, s, &exe);

        if let Some(file) = log_file {
            if let Ok(err_file) = file.try_clone() {
                cmd.stdout(Stdio::from(file));
                cmd.stderr(Stdio::from(err_file));
            }
        } else {
            cmd.stdout(Stdio::null()).stderr(Stdio::null());
        }
        cmd.stdin(Stdio::null());

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let child = cmd.spawn().map_err(|e| format_launch_error(&exe, &e))?;
        let pid = child.id();
        self.children.insert(s.id.clone(), child);
        self.child_meta.insert(s.id.clone(), (exe.clone(), s.port));

        if s.id == "mysql" || s.id == "mariadb" {
            spawn_ensure_mysql_root(
                exe.clone(),
                s.port,
                s.id == "mariadb",
                PathBuf::from(&s.log_path),
            );
        }
        Ok(pid)
    }

    /// Terminate a tracked service process (or deactivate a CLI toolchain).
    /// For MySQL and MariaDB, sends a graceful SQL `shutdown` first so InnoDB
    /// flushes `ib_logfile0` and `ibdata1` cleanly without data corruption.
    pub fn stop(&mut self, id: &str) -> bool {
        if self.active_toolchains.remove(id) {
            return true;
        }
        if let Some((pg_ctl, data_dir, _port)) = self.pg_managed.remove(id) {
            let mut cmd = Command::new(&pg_ctl);
            cmd.args([
                "stop",
                "-D",
                &data_dir.display().to_string(),
                "-m",
                "fast",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
            let _ = cmd.status();
            return true;
        }
        let meta = self.child_meta.remove(id);
        if let Some(mut child) = self.children.remove(id) {
            if (id == "mariadb" || id == "mysql") && meta.is_some() {
                if let Some((ref exe, port)) = meta {
                    graceful_mysql_shutdown(exe, port, id == "mariadb");
                    for _ in 0..50 {
                        if child.try_wait().ok().flatten().is_some() {
                            return true;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
            }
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
            true
        } else {
            false
        }
    }

    /// Check all tracked children and return `(service_id, exit_code)` for any that exited.
    pub fn poll_exited(&mut self) -> Vec<(String, Option<i32>)> {
        let mut exited = Vec::new();
        let pg_keys: Vec<String> = self.pg_managed.keys().cloned().collect();
        for id in pg_keys {
            let alive = self
                .pg_managed
                .get(&id)
                .map(|(_, data_dir, port)| {
                    data_dir.join("postmaster.pid").is_file() || is_port_in_use(*port)
                })
                .unwrap_or(false);
            if !alive {
                self.pg_managed.remove(&id);
                exited.push((id, Some(0)));
            }
        }
        let keys: Vec<String> = self.children.keys().cloned().collect();
        for id in keys {
            let done = self
                .children
                .get_mut(&id)
                .and_then(|c| c.try_wait().ok().flatten());
            if let Some(status) = done {
                self.children.remove(&id);
                self.child_meta.remove(&id);
                exited.push((id, status.code()));
            }
        }
        exited
    }

    pub fn is_alive(&mut self, id: &str) -> bool {
        if self.active_toolchains.contains(id) {
            return true;
        }
        if let Some((_, data_dir, port)) = self.pg_managed.get(id) {
            return data_dir.join("postmaster.pid").is_file() || is_port_in_use(*port);
        }
        if let Some(child) = self.children.get_mut(id) {
            child.try_wait().ok().flatten().is_none()
        } else {
            false
        }
    }

    pub fn stop_all(&mut self) {
        self.active_toolchains.clear();
        let pg_keys: Vec<String> = self.pg_managed.keys().cloned().collect();
        for id in pg_keys {
            self.stop(&id);
        }
        let keys: Vec<String> = self.children.keys().cloned().collect();
        for id in keys {
            self.stop(&id);
        }
    }
}

impl Drop for ProcessManager {
    fn drop(&mut self) {
        self.stop_all();
    }
}

fn is_port_in_use(port: u16) -> bool {
    if port == 0 {
        return false;
    }
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(60)).is_ok()
}

#[cfg(windows)]
fn is_mariadb_ibdata_locked(svc_id: &str) -> bool {
    let ibdata = crate::model::service_data_dir(svc_id).join("ibdata1");
    if !ibdata.is_file() {
        return false;
    }
    OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(0)
        .open(&ibdata)
        .is_err()
}

#[cfg(not(windows))]
fn is_mariadb_ibdata_locked(_svc_id: &str) -> bool {
    false
}

#[cfg(windows)]
fn terminate_stale_owned_process(exe: &Path) {
    let Some(exe_name) = exe.file_name().and_then(|n| n.to_str()) else {
        return;
    };
    let canonical = std::fs::canonicalize(exe).unwrap_or_else(|_| exe.to_path_buf());
    let target = canonical
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('\'', "''");
    let filter_name = exe_name.replace('\'', "''");
    let script = format!(
        "Get-CimInstance Win32_Process -Filter \"Name='{}'\" -ErrorAction SilentlyContinue | Where-Object {{ $_.ExecutablePath -and $_.ExecutablePath.Equals('{}', [System.StringComparison]::OrdinalIgnoreCase) }} | ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }}",
        filter_name, target
    );
    let mut ps = Command::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe");
    ps.args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    let _ = ps.status();
}

#[cfg(not(windows))]
fn terminate_stale_owned_process(_exe: &Path) {}

/// Send a graceful `shutdown` command to MySQL/MariaDB so InnoDB flushes
/// all dirty pages and checkpoints `ib_logfile0` cleanly before exit.
fn graceful_mysql_shutdown(exe: &Path, port: u16, is_mariadb: bool) {
    let bin_dir = exe.parent().unwrap_or_else(|| Path::new("."));
    let admins: &[&str] = if is_mariadb {
        &["mariadb-admin.exe", "mysqladmin.exe"]
    } else {
        &["mysqladmin.exe", "mariadb-admin.exe"]
    };
    let Some(admin) = admins.iter().map(|n| bin_dir.join(n)).find(|p| p.is_file()) else {
        return;
    };
    let port_str = port.to_string();
    for pass in [Some("root"), None] {
        let mut c = Command::new(&admin);
        c.args([
            "--protocol=tcp",
            "-h",
            "127.0.0.1",
            "-P",
            &port_str,
            "-u",
            "root",
        ]);
        if let Some(pw) = pass {
            c.arg(format!("-p{}", pw));
        }
        c.arg("shutdown")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        c.creation_flags(CREATE_NO_WINDOW);
        if c.status().map(|s| s.success()).unwrap_or(false) {
            return;
        }
    }
}

fn cleanup_stale_orphan(s: &Service, exe: &Path) {
    let is_db = s.id == "mariadb" || s.id == "mysql";
    let locked_db = is_db && is_mariadb_ibdata_locked(&s.id);
    let port_busy = is_port_in_use(s.port);
    if !locked_db && !port_busy {
        return;
    }
    if is_db {
        graceful_mysql_shutdown(exe, s.port, s.id == "mariadb");
        for _ in 0..20 {
            if !is_mariadb_ibdata_locked(&s.id) && !is_port_in_use(s.port) {
                return;
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    }
    terminate_stale_owned_process(exe);
    for _ in 0..15 {
        let still_locked = is_db && is_mariadb_ibdata_locked(&s.id);
        let still_busy = is_port_in_use(s.port);
        if !still_locked && !still_busy {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn format_launch_error(exe: &Path, err: &std::io::Error) -> String {
    if err.raw_os_error() == Some(4551) {
        return format!(
            "Windows Smart App Control / Application Control blocked {} (os error 4551). Open Windows Security -> App & browser control -> Smart App Control before starting this service.",
            exe.display()
        );
    }
    format!("failed to launch {}: {}", exe.display(), err)
}

fn build_base_command(exe: &Path) -> Command {
    let mut extra = Vec::new();
    if let Some(dir) = exe.parent() {
        extra.push(dir.to_path_buf());
    }
    let mut cmd = if cfg!(windows)
        && exe
            .extension()
            .map(|e| e.eq_ignore_ascii_case("bat") || e.eq_ignore_ascii_case("cmd"))
            .unwrap_or(false)
    {
        let cmd_exe = if Path::new(r"C:\Windows\System32\cmd.exe").is_file() {
            r"C:\Windows\System32\cmd.exe"
        } else {
            "cmd.exe"
        };
        let mut c = Command::new(cmd_exe);
        c.arg("/C").arg(exe);
        c
    } else {
        Command::new(exe)
    };
    #[cfg(windows)]
    cmd.env("PATH", crate::infra::env_path::enriched_windows_path(&extra));
    cmd
}

fn prepare_service_runtime(s: &Service, exe: &Path) -> Result<(), String> {
    let bin_dir = exe.parent().unwrap_or_else(|| Path::new("."));
    let svc_root = bin_dir.parent().unwrap_or(bin_dir);
    match s.id.as_str() {
        "mysql" => {
            let data_dir = crate::model::service_data_dir("mysql");
            if !data_dir.join("mysql").is_dir() && !data_dir.join("ibdata1").is_file() {
                let _ = std::fs::create_dir_all(&data_dir);
                let mut c = Command::new(exe);
                c.arg("--initialize-insecure")
                    .arg(format!("--basedir={}", svc_root.display()))
                    .arg(format!("--datadir={}", data_dir.display()))
                    .current_dir(bin_dir);
                #[cfg(windows)]
                c.creation_flags(CREATE_NO_WINDOW);
                let out = c.output().map_err(|e| format_launch_error(exe, &e))?;
                if !out.status.success() {
                    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    return Err(format!("MySQL init failed: {}", err));
                }
            }
        }
        "mariadb" => {
            let data_dir = crate::model::service_data_dir("mariadb");
            if !data_dir.join("mysql").is_dir() {
                let _ = std::fs::create_dir_all(&data_dir);
                let init_exe = bin_dir.join("mariadb-install-db.exe");
                if init_exe.is_file() {
                    let mut c = Command::new(&init_exe);
                    c.arg(format!("--datadir={}", data_dir.display()));
                    c.current_dir(bin_dir);
                    #[cfg(windows)]
                    c.creation_flags(CREATE_NO_WINDOW);
                    let out = c
                        .output()
                        .map_err(|e| format!("mariadb-install-db failed: {}", e))?;
                    if !out.status.success() {
                        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                        return Err(format!("MariaDB init failed: {}", err));
                    }
                }
            }
        }
        "postgresql" => {
            let data_dir = crate::model::service_data_dir("postgresql");
            if !data_dir.join("PG_VERSION").is_file() {
                let _ = std::fs::create_dir_all(&data_dir);
                let pg_ctl = bin_dir.join("pg_ctl.exe");
                let init_exe = bin_dir.join("initdb.exe");
                if cfg!(windows) && pg_ctl.is_file() {
                    // `pg_ctl initdb` automatically drops Administrator privileges on Windows.
                    let mut c = Command::new(&pg_ctl);
                    c.args([
                        "initdb",
                        "-D",
                        &data_dir.display().to_string(),
                        "-o",
                        "-U postgres -A trust --encoding=UTF8",
                    ])
                    .current_dir(bin_dir);
                    #[cfg(windows)]
                    c.creation_flags(CREATE_NO_WINDOW);
                    let out = c.output().map_err(|e| format_launch_error(&pg_ctl, &e))?;
                    if !out.status.success() {
                        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                        return Err(format!("PostgreSQL pg_ctl initdb failed: {}", err));
                    }
                } else if init_exe.is_file() {
                    let mut c = Command::new(&init_exe);
                    c.args([
                        "-D",
                        &data_dir.display().to_string(),
                        "-U",
                        "postgres",
                        "-A",
                        "trust",
                        "--encoding=UTF8",
                    ])
                    .current_dir(bin_dir);
                    #[cfg(windows)]
                    c.creation_flags(CREATE_NO_WINDOW);
                    let out = c.output().map_err(|e| format_launch_error(&init_exe, &e))?;
                    if !out.status.success() {
                        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                        return Err(format!("PostgreSQL initdb failed: {}", err));
                    }
                }
            }
        }
        "mongodb" | "clickhouse" | "redis" | "minio" | "meilisearch" | "typesense"
        | "zincsearch" | "consul" => {
            let _ = std::fs::create_dir_all(crate::model::service_data_dir(&s.id));
        }
        "ollama" | "llamacpp" => {
            let _ = std::fs::create_dir_all(crate::model::models_dir(&s.id));
        }
        "caddy" => {
            let caddy_root = crate::model::binary_dir().join("caddy");
            let vhost_dir = caddy_root.join("vhost");
            let _ = std::fs::create_dir_all(&vhost_dir);
            let caddyfile = caddy_root.join("Caddyfile");
            if !caddyfile.is_file() {
                let vhost_glob = vhost_dir
                    .join("*.conf")
                    .display()
                    .to_string()
                    .replace('\\', "/");
                let body = format!(
                    "http://127.0.0.1:{port} {{\n\
                     \x20   respond \"RustEnv Caddy is running on port {port}\" 200\n\
                     }}\n\n\
                     import \"{vhost}\"\n",
                    port = s.port,
                    vhost = vhost_glob,
                );
                let _ = std::fs::write(&caddyfile, body);
            }
        }
        "apache" => {
            let apache_root = crate::model::binary_dir().join("apache");
            let _ = std::fs::create_dir_all(apache_root.join("vhost"));
            let _ = std::fs::create_dir_all(apache_root.join("logs"));
            let orig_conf = apache_root.join("conf").join("httpd.conf");
            if orig_conf.is_file() {
                if let Ok(text) = std::fs::read_to_string(&orig_conf) {
                    let root_fwd = apache_root.display().to_string().replace('\\', "/");
                    let patched = text
                        .replace("Define SRVROOT \"c:/Apache24\"", &format!("Define SRVROOT \"{}\"", root_fwd))
                        .replace("Define SRVROOT \"C:/Apache24\"", &format!("Define SRVROOT \"{}\"", root_fwd))
                        .replace("\nListen 80\n", &format!("\nListen {}\n", s.port))
                        .replace("\r\nListen 80\r\n", &format!("\r\nListen {}\r\n", s.port));
                    let _ = std::fs::write(apache_root.join("conf").join("httpd-runtime.conf"), patched);
                }
            }
        }
        "nginx" => {
            let _ = std::fs::create_dir_all(bin_dir.join("logs"));
            let _ = std::fs::create_dir_all(bin_dir.join("temp"));
            let vhost_dir = crate::model::binary_dir()
                .join("nginx")
                .join("common")
                .join("conf")
                .join("vhost");
            let _ = std::fs::create_dir_all(&vhost_dir);
            let conf_path = nginx_runtime_conf_path(svc_root);
            if let Some(p) = conf_path.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            let mime_types = bin_dir
                .join("conf")
                .join("mime.types")
                .display()
                .to_string()
                .replace('\\', "/");
            let vhost_glob = vhost_dir
                .join("*.conf")
                .display()
                .to_string()
                .replace('\\', "/");
            let html_dir = bin_dir
                .join("html")
                .display()
                .to_string()
                .replace('\\', "/");
            let default_listen = format!("{} default_server", s.port);
            let conf = format!(
                "worker_processes 1;\n\
                 pid logs/nginx.pid;\n\
                 error_log logs/error.log;\n\
                 events {{\n\
                     worker_connections 1024;\n\
                 }}\n\
                 http {{\n\
                     include \"{mime}\";\n\
                     default_type application/octet-stream;\n\
                     server_names_hash_bucket_size 128;\n\
                     sendfile on;\n\
                     keepalive_timeout 65;\n\
                     include \"{vhost}\";\n\
                     server {{\n\
                         listen {listen};\n\
                         server_name localhost;\n\
                         root \"{html}\";\n\
                         index index.html index.htm;\n\
                     }}\n\
                 }}\n",
                mime = mime_types,
                vhost = vhost_glob,
                listen = default_listen,
                html = html_dir,
            );
            std::fs::write(&conf_path, conf)
                .map_err(|e| format!("failed to write nginx runtime config: {}", e))?;
        }
        _ => {}
    }
    Ok(())
}

fn nginx_runtime_conf_path(svc_root: &Path) -> PathBuf {
    svc_root.join("common").join("conf").join("nginx-runtime.conf")
}

fn apply_default_args(cmd: &mut Command, s: &Service, exe: &Path) {
    let bin_dir = exe.parent().unwrap_or_else(|| Path::new("."));
    let svc_root = bin_dir.parent().unwrap_or(bin_dir);
    match s.id.as_str() {
        "nginx" => {
            let conf_path = nginx_runtime_conf_path(svc_root);
            cmd.arg("-p")
                .arg(bin_dir)
                .arg("-c")
                .arg(conf_path)
                .args(["-g", "daemon off;"]);
        }
        "caddy" => {
            let caddyfile = crate::model::binary_dir().join("caddy").join("Caddyfile");
            cmd.args([
                "run",
                "--config",
                &caddyfile.display().to_string(),
                "--adapter",
                "caddyfile",
            ]);
        }
        "apache" => {
            let rt_conf = crate::model::binary_dir()
                .join("apache")
                .join("conf")
                .join("httpd-runtime.conf");
            if rt_conf.is_file() {
                cmd.args(["-f", &rt_conf.display().to_string()]);
            }
        }
        "frankenphp" => {
            let root = crate::model::app_base_dir().join("www").join("app");
            let _ = std::fs::create_dir_all(&root);
            cmd.args([
                "php-server",
                "--listen",
                &format!("127.0.0.1:{}", s.port),
                "--root",
                &root.display().to_string(),
            ]);
        }
        "clickhouse" => {
            cmd.arg("server");
        }
        "openclaw" => {
            cmd.args([
                "gateway",
                "--port",
                &s.port.to_string(),
                "--allow-unconfigured",
            ]);
        }
        "n8n" => {
            let data_dir = crate::model::service_data_dir("n8n");
            let _ = std::fs::create_dir_all(&data_dir);
            let port = if s.port != 0 { s.port } else { 5678 };
            cmd.arg("start")
                .env("N8N_HOST", "127.0.0.1")
                .env("N8N_PORT", port.to_string())
                .env("N8N_PROTOCOL", "http")
                .env("N8N_USER_FOLDER", &data_dir)
                .env("N8N_SECURE_COOKIE", "false")
                .env("N8N_DIAGNOSTICS_ENABLED", "false")
                .env("N8N_PERSONALIZATION_ENABLED", "false")
                .env("N8N_EDITOR_BASE_URL", format!("http://127.0.0.1:{}/", port));
        }
        "mysql" | "mariadb" => {
            let data_dir = crate::model::service_data_dir(&s.id);
            cmd.arg(format!("--basedir={}", svc_root.display()))
                .arg(format!("--datadir={}", data_dir.display()))
                .arg(format!("--port={}", s.port))
                .arg("--bind-address=127.0.0.1")
                .arg("--console");
        }
        "postgresql" => {
            let data_dir = crate::model::service_data_dir("postgresql");
            cmd.args([
                "-D",
                &data_dir.display().to_string(),
                "-p",
                &s.port.to_string(),
                "-h",
                "127.0.0.1",
            ]);
        }
        "mongodb" => {
            let data_dir = crate::model::service_data_dir("mongodb");
            cmd.args([
                "--dbpath",
                &data_dir.display().to_string(),
                "--port",
                &s.port.to_string(),
                "--bind_ip",
                "127.0.0.1",
            ]);
        }
        "minio" => {
            let data_dir = crate::model::service_data_dir("minio");
            cmd.arg("server")
                .arg(&data_dir)
                .args([
                    "--address",
                    &format!("127.0.0.1:{}", s.port),
                    "--console-address",
                    "127.0.0.1:9009",
                ]);
        }
        "meilisearch" => {
            let data_dir = crate::model::service_data_dir("meilisearch");
            cmd.args([
                "--db-path",
                &data_dir.display().to_string(),
                "--http-addr",
                &format!("127.0.0.1:{}", s.port),
            ]);
        }
        "typesense" => {
            let data_dir = crate::model::service_data_dir("typesense");
            cmd.args([
                "--data-dir",
                &data_dir.display().to_string(),
                "--api-address",
                "127.0.0.1",
                "--api-port",
                &s.port.to_string(),
                "--api-key",
                "rustenv-local-key",
            ]);
        }
        "zincsearch" => {
            let data_dir = crate::model::service_data_dir("zincsearch");
            cmd.env("ZINC_DATA_PATH", &data_dir)
                .env("ZINC_SERVER_PORT", s.port.to_string());
        }
        "consul" => {
            let data_dir = crate::model::service_data_dir("consul");
            cmd.args([
                "agent",
                "-dev",
                "-data-dir",
                &data_dir.display().to_string(),
                "-client",
                "127.0.0.1",
                "-http-port",
                &s.port.to_string(),
            ]);
        }
        "php" => {
            if cfg!(windows) && s.port != 0 {
                cmd.env("PHP_FCGI_MAX_REQUESTS", "0");
                cmd.args(["-b", &format!("127.0.0.1:{}", s.port)]);
            }
        }
        "ollama" => {
            let ollama_models = crate::model::models_dir("ollama");
            let _ = std::fs::create_dir_all(&ollama_models);
            cmd.env("OLLAMA_MODELS", ollama_models).arg("serve");
        }
        "redis" => {
            let data_dir = crate::model::service_data_dir("redis");
            if Path::new(&s.cfg_path).is_file() {
                cmd.arg(&s.cfg_path);
            } else if s.port != 0 {
                cmd.args([
                    "--port",
                    &s.port.to_string(),
                    "--bind",
                    "127.0.0.1",
                    "--dir",
                    &data_dir.display().to_string(),
                ]);
            }
        }
        "elasticsearch" => {
            let conf_dir = svc_root.join("config");
            let data_dir = crate::model::service_data_dir("elasticsearch");
            let logs_dir = svc_root.join("logs");
            let _ = std::fs::create_dir_all(&conf_dir);
            let _ = std::fs::create_dir_all(&data_dir);
            let _ = std::fs::create_dir_all(&logs_dir);
            let yml = conf_dir.join("elasticsearch.yml");
            if !yml.is_file() {
                let _ = std::fs::write(
                    &yml,
                    format!(
                        "cluster.name: rustenv-local\n\
                         node.name: node-1\n\
                         network.host: 127.0.0.1\n\
                         http.port: {}\n\
                         path.data: {}\n\
                         path.logs: {}\n\
                         discovery.type: single-node\n\
                         xpack.security.enabled: false\n",
                        if s.port != 0 { s.port } else { 9200 },
                        data_dir.display().to_string().replace('\\', "/"),
                        logs_dir.display().to_string().replace('\\', "/"),
                    ),
                );
            }
            let jvm_opts = conf_dir.join("jvm.options");
            if !jvm_opts.is_file() {
                let _ = std::fs::write(&jvm_opts, "-Xms256m\n-Xmx512m\n");
            }
            cmd.env("ES_PATH_CONF", &conf_dir);
            // If bundled ES jdk/ is missing, point ES_JAVA_HOME to RustEnv's Java JDK
            // (Elasticsearch ignores JAVA_HOME and requires ES_JAVA_HOME).
            if !svc_root.join("jdk").join("bin").join("java.exe").is_file() {
                let rustenv_jdk = crate::model::binary_dir().join("java");
                if rustenv_jdk.join("bin").join("java.exe").is_file() {
                    ensure_java_security_conf(&rustenv_jdk);
                    cmd.env("ES_JAVA_HOME", &rustenv_jdk);
                } else if let Ok(jh) = std::env::var("JAVA_HOME") {
                    if !jh.trim().is_empty() {
                        ensure_java_security_conf(Path::new(jh.trim()));
                        cmd.env("ES_JAVA_HOME", jh.trim());
                    }
                }
            } else {
                ensure_java_security_conf(&svc_root.join("jdk"));
            }
        }
        "memcached" if s.port != 0 => {
            cmd.args(["-l", "127.0.0.1", "-p", &s.port.to_string()]);
        }
        "rabbitmq" => {
            let data_dir = crate::model::service_data_dir("rabbitmq");
            let _ = std::fs::create_dir_all(&data_dir);
            cmd.env("RABBITMQ_BASE", &data_dir);
            cmd.env("RABBITMQ_NODENAME", "rabbit@localhost");
            if let Some(erl_home) = find_erlang_home() {
                cmd.env("ERLANG_HOME", &erl_home);
                let extra = vec![erl_home.join("bin"), bin_dir.to_path_buf()];
                cmd.env("PATH", crate::infra::env_path::enriched_windows_path(&extra));
            }
        }
        "llamacpp" if s.port != 0 => {
            let conf_model = std::fs::read_to_string(&s.cfg_path)
                .ok()
                .and_then(|c| {
                    c.lines().find_map(|line| {
                        let t = line.trim();
                        if let Some(rest) = t.strip_prefix("-m ") {
                            let p = PathBuf::from(rest.trim().trim_matches('"'));
                            if p.is_file() {
                                return Some(p);
                            }
                        }
                        None
                    })
                });
            if let Some(model_path) = conf_model.or_else(find_llamacpp_gguf) {
                cmd.arg("-m").arg(model_path);
            }
            cmd.args([
                "--host",
                "127.0.0.1",
                "--port",
                &s.port.to_string(),
                "-c",
                "2048",
                "--threads",
                "4",
            ]);
        }
        _ => {}
    }
}

/// Locate an Erlang/OTP installation root containing `bin/erl.exe` (or `bin/erl`).
pub fn find_erlang_home() -> Option<PathBuf> {
    let exe_name = if cfg!(windows) { "erl.exe" } else { "erl" };
    let mut candidates: Vec<PathBuf> = vec![crate::model::binary_dir().join("erlang")];
    if let Ok(env_home) = std::env::var("ERLANG_HOME") {
        let t = env_home.trim();
        if !t.is_empty() {
            candidates.push(PathBuf::from(t));
        }
    }
    #[cfg(windows)]
    {
        candidates.push(PathBuf::from(r"C:\Program Files\Erlang OTP"));
        if let Ok(entries) = std::fs::read_dir(r"C:\Program Files") {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                        let low = name.to_ascii_lowercase();
                        if low.starts_with("erl") {
                            candidates.push(p);
                        }
                    }
                }
            }
        }
    }
    candidates
        .into_iter()
        .find(|dir| dir.join("bin").join(exe_name).is_file())
}

fn copy_tree_missing(src: &Path, dst: &Path) {
    let _ = std::fs::create_dir_all(dst);
    let Ok(entries) = std::fs::read_dir(src) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let target = dst.join(entry.file_name());
        if p.is_dir() {
            copy_tree_missing(&p, &target);
        } else if !target.exists() {
            let _ = std::fs::copy(&p, &target);
        }
    }
}

/// Repair missing `ruby_builtin_dlls/` SxS manifest folder next to `ruby.exe`
/// (prevents Windows `os error 14001: side-by-side configuration is incorrect`).
fn ensure_ruby_sxs_runtime(exe: &Path) {
    #[cfg(windows)]
    {
        let Some(bin_dir) = exe.parent() else { return };
        if bin_dir.join("ruby_builtin_dlls").is_dir() {
            return;
        }
        // Detect matching Ruby version from DLL or fall back to standard RubyInstaller dirs
        let mut roots: Vec<PathBuf> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(r"C:\") {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                        if name.to_ascii_lowercase().starts_with("ruby") {
                            roots.push(p);
                        }
                    }
                }
            }
        }
        // Prefer Ruby33 if x64-ucrt-ruby330.dll is present
        let has_33 = bin_dir.join("x64-ucrt-ruby330.dll").is_file();
        roots.sort_by_key(|p| {
            let n = p.to_string_lossy().to_ascii_lowercase();
            if has_33 && n.contains("33") { 0 } else { 1 }
        });
        for root in roots {
            let src_sxs = root.join("bin").join("ruby_builtin_dlls");
            if src_sxs.is_dir() {
                copy_tree_missing(&src_sxs, &bin_dir.join("ruby_builtin_dlls"));
                let src_lib = root.join("lib");
                if let Some(svc_root) = bin_dir.parent() {
                    if src_lib.is_dir() && !svc_root.join("lib").is_dir() {
                        copy_tree_missing(&src_lib, &svc_root.join("lib"));
                    }
                }
                break;
            }
        }
    }
    #[cfg(not(windows))]
    let _ = exe;
}

/// Ensure `host/fxr` exists next to `dotnet.exe` (copying lightweight `host/` from
/// `C:\Program Files\dotnet` if needed) and return the `DOTNET_ROOT` containing `sdk/`.
fn ensure_dotnet_host_runtime(exe: &Path) -> Option<PathBuf> {
    let bin_dir = exe.parent()?;
    if bin_dir.join("host").join("fxr").is_dir() && bin_dir.join("sdk").is_dir() {
        return Some(bin_dir.to_path_buf());
    }
    #[cfg(windows)]
    {
        let sys_dotnet = PathBuf::from(r"C:\Program Files\dotnet");
        if sys_dotnet.join("host").join("fxr").is_dir() {
            if !bin_dir.join("host").join("fxr").is_dir() {
                copy_tree_missing(&sys_dotnet.join("host"), &bin_dir.join("host"));
            }
            return Some(sys_dotnet);
        }
    }
    None
}

/// Ensure `<jdk_root>/conf/security/java.security` exists so JDK tools like
/// Elasticsearch never crash with `InternalError: Error loading java.security file`.
fn ensure_java_security_conf(jdk_root: &Path) {
    let sec_file = jdk_root.join("conf").join("security").join("java.security");
    if sec_file.is_file() {
        return;
    }
    if let Some(parent) = sec_file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let minimal_sec = "\
security.provider.1=SUN\n\
security.provider.2=SunRsaSign\n\
security.provider.3=SunEC\n\
security.provider.4=SunJSSE\n\
security.provider.5=SunJCE\n\
security.provider.6=SunJGSS\n\
security.provider.7=SunSASL\n\
security.provider.8=XMLDSig\n\
security.provider.9=SunPCSC\n\
security.provider.10=JdkLDAP\n\
security.provider.11=JdkSASL\n\
security.provider.12=SunMSCAPI\n\
security.provider.13=SunPKCS11\n\
securerandom.source=file:/dev/random\n\
securerandom.strongAlgorithms=Windows-PRNG:SunMSCAPI,DRBG:SUN\n\
login.configuration.provider=sun.security.provider.ConfigFile\n\
policy.provider=sun.security.provider.PolicyFile\n\
policy.url.1=file:${java.home}/conf/security/java.policy\n\
policy.url.2=file:${user.home}/.java.policy\n\
policy.expandProperties=true\n\
policy.allowSystemProperty=true\n\
keystore.type=pkcs12\n\
keystore.type.compat=true\n\
networkaddress.cache.ttl=30\n\
networkaddress.cache.negative.ttl=10\n\
jdk.certpath.disabledAlgorithms=MD2, MD5, SHA1 jdkCA & usage TLSServer, RSA keySize < 1024, DSA keySize < 1024, EC keySize < 224\n\
jdk.tls.disabledAlgorithms=SSLv3, TLSv1, TLSv1.1, DTLSv1.0, RC4, DES, MD5withRSA, DH keySize < 1024, EC keySize < 224, 3DES_EDE_CBC, anon, NULL\n";
    let _ = std::fs::write(&sec_file, minimal_sec);
}

/// Validate a Flutter SDK root (must contain `.git` & `packages/`); if `binary/flutter`
/// was extracted by an older version without `.git`, fall back to `FLUTTER_ROOT` env var
/// or return an actionable reinstall message.
fn resolve_valid_flutter_exe(exe: &Path) -> Result<PathBuf, String> {
    let is_complete = |p: &Path| {
        p.parent()
            .and_then(|d| d.parent())
            .map(|r| r.join(".git").exists() && r.join("packages").is_dir())
            .unwrap_or(false)
    };
    if is_complete(exe) {
        return Ok(exe.to_path_buf());
    }
    if let Ok(fr) = std::env::var("FLUTTER_ROOT") {
        let cand = PathBuf::from(fr.trim())
            .join("bin")
            .join(if cfg!(windows) { "flutter.bat" } else { "flutter" });
        if cand.is_file() && is_complete(&cand) {
            return Ok(cand);
        }
    }
    Err("Flutter SDK di folder binary/flutter belum lengkap (tidak ada folder .git/packages). Klik Uninstall lalu Install ulang Flutter, atau arahkan Binary path ke SDK Flutter yang lengkap.".to_string())
}

/// Avoid Git for Windows `BUG (fork bomb)` when `binary/git/bin/git.exe` is the
/// ~44KB git-wrapper stub without its sibling `mingw64/bin/git.exe`.
fn resolve_valid_git_exe(exe: &Path) -> Result<PathBuf, String> {
    let is_wrapper = std::fs::metadata(exe).map(|m| m.len() < 150_000).unwrap_or(false);
    let has_mingw = exe
        .parent()
        .and_then(|d| d.parent())
        .map(|r| r.join("mingw64").join("bin").join("git.exe").is_file())
        .unwrap_or(false);
    if !is_wrapper || has_mingw {
        return Ok(exe.to_path_buf());
    }
    #[cfg(windows)]
    {
        for cand in [
            PathBuf::from(r"C:\Program Files\Git\mingw64\bin\git.exe"),
            PathBuf::from(r"C:\Program Files\Git\cmd\git.exe"),
            PathBuf::from(r"C:\Program Files (x86)\Git\cmd\git.exe"),
        ] {
            if cand.is_file() {
                return Ok(cand);
            }
        }
    }
    Err("Git wrapper di binary/git/bin/git.exe tidak memiliki folder mingw64/. Klik Uninstall lalu Install ulang Git.".to_string())
}

fn find_llamacpp_gguf() -> Option<PathBuf> {
    let models_dir = crate::model::models_dir("llamacpp");
    let _ = std::fs::create_dir_all(&models_dir);
    let preferred = models_dir.join("qwen2.5-0.5b-instruct-q4_k_m.gguf");
    if preferred.is_file() {
        return Some(preferred);
    }
    if let Ok(entries) = std::fs::read_dir(&models_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file()
                && p.extension()
                    .map(|e| e.eq_ignore_ascii_case("gguf"))
                    .unwrap_or(false)
            {
                return Some(p);
            }
        }
    }
    // Auto-migrate any .gguf model downloaded into legacy binary/llamacpp/models or data/llamacpp/models.
    for legacy in [
        crate::model::binary_dir().join("llamacpp").join("models"),
        crate::model::app_base_dir()
            .join("data")
            .join("llamacpp")
            .join("models"),
    ] {
        if let Ok(entries) = std::fs::read_dir(&legacy) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file()
                    && p.extension()
                        .map(|e| e.eq_ignore_ascii_case("gguf"))
                        .unwrap_or(false)
                {
                    if let Some(name) = p.file_name() {
                        let dst = models_dir.join(name);
                        if std::fs::rename(&p, &dst).is_ok()
                            || (std::fs::copy(&p, &dst).is_ok() && std::fs::remove_file(&p).is_ok())
                        {
                            return Some(dst);
                        }
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}

/// Wait briefly for MySQL/MariaDB to accept TCP connections, then verify that
/// `root` with password `root` can authenticate on `127.0.0.1` and `localhost`.
/// If not yet configured (e.g. first run with empty password), automatically
/// create/update `'root'@'localhost'`, `'root'@'127.0.0.1'`, and `'root'@'%'`
/// with password `root` and full privileges.
fn spawn_ensure_mysql_root(exe: PathBuf, port: u16, is_mariadb: bool, log_path: PathBuf) {
    std::thread::spawn(move || {
        // Wait up to 15 seconds for the DB port to start listening.
        let mut ready = false;
        for _ in 0..30 {
            if is_port_in_use(port) {
                ready = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        if !ready {
            return;
        }
        let bin_dir = exe.parent().unwrap_or_else(|| Path::new("."));
        let client_candidates: &[&str] = if is_mariadb {
            &["mariadb.exe", "mysql.exe"]
        } else {
            &["mysql.exe", "mariadb.exe"]
        };
        let Some(client) = client_candidates
            .iter()
            .map(|n| bin_dir.join(n))
            .find(|p| p.is_file())
        else {
            return;
        };

        let port_str = port.to_string();
        let run_sql = |pass: Option<&str>, sql: &str| -> bool {
            let mut c = Command::new(&client);
            c.args([
                "--protocol=tcp",
                "-h",
                "127.0.0.1",
                "-P",
                &port_str,
                "-u",
                "root",
            ]);
            if let Some(pw) = pass {
                c.arg(format!("-p{}", pw));
            }
            c.arg("-e").arg(sql).stdin(Stdio::null());
            #[cfg(windows)]
            c.creation_flags(CREATE_NO_WINDOW);
            c.output().map(|o| o.status.success()).unwrap_or(false)
        };

        // 1. Check if root/root already works.
        if run_sql(Some("root"), "SELECT 1;") {
            return;
        }

        // 2. Try empty password (fresh --initialize-insecure / mariadb-install-db)
        //    and provision root@localhost, root@127.0.0.1, root@% with password 'root'.
        let setup_sql = if is_mariadb {
            "CREATE USER IF NOT EXISTS 'root'@'127.0.0.1' IDENTIFIED BY 'root'; \
             CREATE USER IF NOT EXISTS 'root'@'%' IDENTIFIED BY 'root'; \
             ALTER USER IF EXISTS 'root'@'localhost' IDENTIFIED BY 'root'; \
             ALTER USER 'root'@'127.0.0.1' IDENTIFIED BY 'root'; \
             ALTER USER 'root'@'%' IDENTIFIED BY 'root'; \
             GRANT ALL PRIVILEGES ON *.* TO 'root'@'localhost' WITH GRANT OPTION; \
             GRANT ALL PRIVILEGES ON *.* TO 'root'@'127.0.0.1' WITH GRANT OPTION; \
             GRANT ALL PRIVILEGES ON *.* TO 'root'@'%' WITH GRANT OPTION; \
             FLUSH PRIVILEGES;"
        } else {
            "CREATE USER IF NOT EXISTS 'root'@'127.0.0.1' IDENTIFIED BY 'root'; \
             CREATE USER IF NOT EXISTS 'root'@'%' IDENTIFIED BY 'root'; \
             ALTER USER 'root'@'localhost' IDENTIFIED BY 'root'; \
             ALTER USER 'root'@'127.0.0.1' IDENTIFIED BY 'root'; \
             ALTER USER 'root'@'%' IDENTIFIED BY 'root'; \
             GRANT ALL PRIVILEGES ON *.* TO 'root'@'localhost' WITH GRANT OPTION; \
             GRANT ALL PRIVILEGES ON *.* TO 'root'@'127.0.0.1' WITH GRANT OPTION; \
             GRANT ALL PRIVILEGES ON *.* TO 'root'@'%' WITH GRANT OPTION; \
             FLUSH PRIVILEGES;"
        };

        let ok = run_sql(None, setup_sql);
        if ok {
            if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&log_path) {
                let _ = writeln!(
                    f,
                    "[rustenv] info  Configured root user (localhost, 127.0.0.1, %) with password 'root'"
                );
            }
        }
    });
}
