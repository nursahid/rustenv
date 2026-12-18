// Background package installer for missing service binaries.
//
// Installs packages into the configured binaries directory (`<bins_dir>/<id>/bin/`)
// using official portable downloads, winget, or npm (respecting the HTTP proxy
// configured in Settings). Never blocks the UI thread.

use crate::bins;
use crate::model::Service;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

pub const DEFAULT_LLAMACPP_MODEL_NAME: &str = "qwen2.5-0.5b-instruct-q4_k_m.gguf";
pub const DEFAULT_LLAMACPP_MODEL_URL: &str =
    "https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF/resolve/main/qwen2.5-0.5b-instruct-q4_k_m.gguf";
const DEFAULT_LLAMACPP_MODEL_BYTES: u64 = 491_400_032;

/// Returns `true` if `data/llamacpp/models/` already contains a `.gguf` model.
pub fn llamacpp_has_model(svc: &Service) -> bool {
    let bin_dir = bins::folder(svc);
    let Some(models_dir) = bin_dir.parent().map(|p| p.join("models")) else {
        return false;
    };
    if models_dir.join(DEFAULT_LLAMACPP_MODEL_NAME).is_file() {
        return true;
    }
    if let Ok(entries) = std::fs::read_dir(&models_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("gguf"))
                    .unwrap_or(false)
            {
                return true;
            }
        }
    }
    false
}

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, Debug)]
pub enum InstallSource {
    /// Download a single executable directly into `<bins_dir>/<id>/bin/<exe>`.
    DirectExe { url: &'static str },
    /// Download a portable ZIP, extract it, and copy its contents into `<bins_dir>/<id>/bin/`.
    PortableZip { url: &'static str },
    /// Install via Windows Package Manager (`winget`), then locate/link into `<bins_dir>/<id>/bin/`.
    Winget { pkg_id: &'static str },
    /// Install globally via `npm install -g <pkg>`, then link into `<bins_dir>/<id>/bin/`.
    NpmGlobal { pkg: &'static str },
}

/// Official installation source for each service id.
pub fn source_for(id: &str) -> Option<InstallSource> {
    match id {
        // Direct single binaries & portable ZIPs (land directly inside `<bins_dir>/<id>/bin/`)
        "minio" => Some(InstallSource::DirectExe {
            url: "https://dl.min.io/server/minio/release/windows-amd64/minio.exe",
        }),
        "cloudflared" => Some(InstallSource::DirectExe {
            url: "https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-windows-amd64.exe",
        }),
        "meilisearch" => Some(InstallSource::DirectExe {
            url: "https://github.com/meilisearch/meilisearch/releases/latest/download/meilisearch-windows-amd64.exe",
        }),
        "caddy" => Some(InstallSource::Winget {
            pkg_id: "CaddyServer.Caddy",
        }),
        "frankenphp" => Some(InstallSource::PortableZip {
            url: "https://github.com/dunglas/frankenphp/releases/latest/download/frankenphp-windows-x86_64.zip",
        }),
        "mailpit" => Some(InstallSource::PortableZip {
            url: "https://github.com/axllent/mailpit/releases/latest/download/mailpit-windows-amd64.zip",
        }),
        "consul" => Some(InstallSource::Winget {
            pkg_id: "Hashicorp.Consul",
        }),
        "nginx" => Some(InstallSource::PortableZip {
            url: "https://nginx.org/download/nginx-1.27.3.zip",
        }),
        "apache" => Some(InstallSource::Winget {
            pkg_id: "ApacheHaus.ApacheHTTPServer",
        }),
        "php" => Some(InstallSource::Winget {
            pkg_id: "PHP.PHP.8.4",
        }),
        "node" => Some(InstallSource::Winget {
            pkg_id: "OpenJS.NodeJS.LTS",
        }),
        "python" => Some(InstallSource::Winget {
            pkg_id: "Python.Python.3.12",
        }),
        "golang" => Some(InstallSource::Winget {
            pkg_id: "GoLang.Go",
        }),
        "java" => Some(InstallSource::Winget {
            pkg_id: "EclipseAdoptium.Temurin.21.JDK",
        }),
        "rust" => Some(InstallSource::Winget {
            pkg_id: "Rustlang.Rustup",
        }),
        "ruby" => Some(InstallSource::Winget {
            pkg_id: "RubyInstallerTeam.RubyWithDevKit.3.3",
        }),
        "deno" => Some(InstallSource::Winget {
            pkg_id: "DenoLand.Deno",
        }),
        "bun" => Some(InstallSource::Winget {
            pkg_id: "Oven-sh.Bun",
        }),
        "dotnet" => Some(InstallSource::Winget {
            pkg_id: "Microsoft.DotNet.SDK.9",
        }),
        "flutter" => Some(InstallSource::Winget {
            pkg_id: "Google.Flutter",
        }),
        "gradle" => Some(InstallSource::Winget {
            pkg_id: "Gradle.Gradle",
        }),
        "mysql" => Some(InstallSource::Winget {
            pkg_id: "Oracle.MySQL",
        }),
        "mariadb" => Some(InstallSource::Winget {
            pkg_id: "MariaDB.Server",
        }),
        "postgresql" => Some(InstallSource::Winget {
            pkg_id: "PostgreSQL.PostgreSQL.17",
        }),
        "mongodb" => Some(InstallSource::Winget {
            pkg_id: "MongoDB.Server",
        }),
        "clickhouse" => Some(InstallSource::Winget {
            pkg_id: "ClickHouse.ClickHouse",
        }),
        "redis" => Some(InstallSource::Winget {
            pkg_id: "Redis.Redis",
        }),
        "memcached" => Some(InstallSource::Winget {
            pkg_id: "Memcached.Memcached",
        }),
        "rabbitmq" => Some(InstallSource::Winget {
            pkg_id: "RabbitMQ.RabbitMQ",
        }),
        "elasticsearch" => Some(InstallSource::Winget {
            pkg_id: "Elastic.Elasticsearch",
        }),
        "typesense" => Some(InstallSource::Winget {
            pkg_id: "Typesense.Typesense",
        }),
        "zincsearch" => Some(InstallSource::PortableZip {
            url: "https://github.com/zincsearch/zincsearch/releases/latest/download/zincsearch_0.4.10_windows_x86_64.zip",
        }),
        "ollama" => Some(InstallSource::Winget {
            pkg_id: "Ollama.Ollama",
        }),
        "llamacpp" => Some(InstallSource::Winget {
            pkg_id: "ggml.llamacpp",
        }),
        "podman" => Some(InstallSource::Winget {
            pkg_id: "RedHat.Podman",
        }),
        "git" => Some(InstallSource::Winget {
            pkg_id: "Git.Git",
        }),
        "n8n" => Some(InstallSource::NpmGlobal { pkg: "n8n" }),
        "claudecode" => Some(InstallSource::Winget {
            pkg_id: "Anthropic.ClaudeCode",
        }),
        "copilotcli" => Some(InstallSource::NpmGlobal {
            pkg: "@github/copilot",
        }),
        "opencode" => Some(InstallSource::NpmGlobal { pkg: "opencode-ai" }),
        "codex" => Some(InstallSource::NpmGlobal {
            pkg: "@openai/codex",
        }),
        "openclaw" => Some(InstallSource::NpmGlobal { pkg: "openclaw" }),
        _ => None,
    }
}

pub fn source_label(id: &str) -> &'static str {
    match source_for(id) {
        Some(InstallSource::DirectExe { .. }) => "direct binary download",
        Some(InstallSource::PortableZip { .. }) => "portable ZIP download",
        Some(InstallSource::Winget { .. }) => "winget package",
        Some(InstallSource::NpmGlobal { .. }) => "npm global package",
        None => "manual placement",
    }
}

pub enum InstallEvent {
    Progress {
        svc_id: String,
        msg: String,
        pct: Option<f32>,
    },
    Finished {
        svc_id: String,
        result: Result<PathBuf, String>,
    },
}

pub struct InstallManager {
    tx: Sender<InstallEvent>,
    rx: Receiver<InstallEvent>,
}

impl Default for InstallManager {
    fn default() -> Self {
        Self::new()
    }
}

impl InstallManager {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx }
    }

    pub fn install(&self, svc: &Service, target_bin_dir: PathBuf, proxy: Option<String>) {
        let svc_id = svc.id.clone();
        let svc_name = svc.name.clone();
        let exe_name = svc.exe.clone();
        let Some(source) = source_for(&svc_id) else {
            let _ = self.tx.send(InstallEvent::Finished {
                svc_id,
                result: Err(format!(
                    "No automatic package source is configured for {}. Place {} manually in {}.",
                    svc_name,
                    exe_name,
                    target_bin_dir.display()
                )),
            });
            return;
        };

        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _ = std::fs::create_dir_all(&target_bin_dir);
                let _ = tx.send(InstallEvent::Progress {
                    svc_id: svc_id.clone(),
                    msg: format!("Installing {} ({})…", svc_name, source_label(&svc_id)),
                    pct: Some(0.15),
                });
                run_install(&svc_id, &exe_name, source, &target_bin_dir, proxy.as_deref(), &tx)
            }));
            let result = match outcome {
                Ok(r) => r,
                Err(_) => Err(format!("internal error while installing {}", svc_name)),
            };
            let _ = tx.send(InstallEvent::Finished { svc_id, result });
        });
    }

    /// Download the default 4GB-RAM-friendly GGUF model for `llama.cpp` into
    /// `<bins_dir>/llamacpp/models/qwen2.5-0.5b-instruct-q4_k_m.gguf` with live
    /// byte-accurate progress updates.
    pub fn download_llamacpp_model(
        &self,
        svc: &Service,
        target_models_dir: PathBuf,
        proxy: Option<String>,
    ) {
        let svc_id = svc.id.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _ = std::fs::create_dir_all(&target_models_dir);
                let dest = target_models_dir.join(DEFAULT_LLAMACPP_MODEL_NAME);
                if dest.is_file() {
                    return Ok(dest);
                }
                let part = target_models_dir.join(format!("{}.part", DEFAULT_LLAMACPP_MODEL_NAME));
                let _ = tx.send(InstallEvent::Progress {
                    svc_id: svc_id.clone(),
                    msg: format!("Downloading {}…", DEFAULT_LLAMACPP_MODEL_NAME),
                    pct: Some(0.02),
                });

                let curl = if Path::new(r"C:\Windows\System32\curl.exe").is_file() {
                    r"C:\Windows\System32\curl.exe"
                } else {
                    "curl"
                };
                let mut cmd = Command::new(curl);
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
                if let Some(ref p) = proxy {
                    cmd.args(["-x", p]);
                }
                cmd.arg(DEFAULT_LLAMACPP_MODEL_URL)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::piped());
                #[cfg(windows)]
                cmd.creation_flags(CREATE_NO_WINDOW);

                let mut child = cmd
                    .spawn()
                    .map_err(|e| format!("failed to launch curl for GGUF download: {}", e))?;

                loop {
                    match child.try_wait() {
                        Ok(Some(status)) => {
                            if !status.success() {
                                let mut err_txt = String::new();
                                if let Some(mut se) = child.stderr.take() {
                                    let _ = std::io::Read::read_to_string(&mut se, &mut err_txt);
                                }
                                return Err(format!(
                                    "GGUF model download failed: {}",
                                    err_txt.trim()
                                ));
                            }
                            break;
                        }
                        Ok(None) => {
                            if let Ok(meta) = std::fs::metadata(&part) {
                                let got = meta.len();
                                let pct = (got as f32 / DEFAULT_LLAMACPP_MODEL_BYTES as f32)
                                    .clamp(0.02, 0.99);
                                let got_mb = got as f64 / (1024.0 * 1024.0);
                                let tot_mb = DEFAULT_LLAMACPP_MODEL_BYTES as f64 / (1024.0 * 1024.0);
                                let _ = tx.send(InstallEvent::Progress {
                                    svc_id: svc_id.clone(),
                                    msg: format!(
                                        "Downloading {} ({:.1} / {:.1} MB — {:.0}%)",
                                        DEFAULT_LLAMACPP_MODEL_NAME,
                                        got_mb,
                                        tot_mb,
                                        pct * 100.0
                                    ),
                                    pct: Some(pct),
                                });
                            }
                            std::thread::sleep(Duration::from_millis(350));
                        }
                        Err(e) => {
                            return Err(format!("error waiting for GGUF download: {}", e));
                        }
                    }
                }

                std::fs::rename(&part, &dest)
                    .map_err(|e| format!("failed finalizing GGUF model: {}", e))?;
                Ok(dest)
            }));
            let result = match outcome {
                Ok(r) => r,
                Err(_) => Err("internal error while downloading GGUF model".to_string()),
            };
            let _ = tx.send(InstallEvent::Finished { svc_id, result });
        });
    }

    pub fn poll(&self) -> Vec<InstallEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }
}

fn powershell_exe() -> &'static str {
    if Path::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe").is_file() {
        r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
    } else {
        "powershell.exe"
    }
}

fn run_install(
    svc_id: &str,
    exe_name: &str,
    source: InstallSource,
    target_bin_dir: &Path,
    proxy: Option<&str>,
    tx: &Sender<InstallEvent>,
) -> Result<PathBuf, String> {
    let dest_exe = target_bin_dir.join(exe_name);
    match source {
        InstallSource::DirectExe { url } => {
            let _ = tx.send(InstallEvent::Progress {
                svc_id: svc_id.to_string(),
                msg: format!("Downloading {}…", exe_name),
                pct: Some(0.35),
            });
            let proxy_flag = proxy
                .map(|p| format!(" -Proxy '{}'", p.replace('\'', "''")))
                .unwrap_or_default();
            let ps = format!(
                "$ProgressPreference='SilentlyContinue'; Invoke-WebRequest -UseBasicParsing -Uri '{}' -OutFile '{}'{}",
                url.replace('\'', "''"),
                dest_exe.display().to_string().replace('\'', "''"),
                proxy_flag
            );
            run_ps(&ps)?;
            if dest_exe.is_file() {
                Ok(dest_exe)
            } else {
                Err(format!("download finished but {} was not created", dest_exe.display()))
            }
        }
        InstallSource::PortableZip { url } => {
            let _ = tx.send(InstallEvent::Progress {
                svc_id: svc_id.to_string(),
                msg: format!("Downloading & extracting {} archive…", svc_id),
                pct: Some(0.35),
            });
            let tmp_zip = std::env::temp_dir().join(format!("rustenv-{}.zip", svc_id));
            let tmp_dir = std::env::temp_dir().join(format!("rustenv-{}-extract", svc_id));
            let proxy_flag = proxy
                .map(|p| format!(" -Proxy '{}'", p.replace('\'', "''")))
                .unwrap_or_default();
            let ps = format!(
                "$ProgressPreference='SilentlyContinue'; \
                 if (Test-Path '{tmp_dir}') {{ Remove-Item -Recurse -Force '{tmp_dir}' }}; \
                 Invoke-WebRequest -UseBasicParsing -Uri '{url}' -OutFile '{tmp_zip}'{proxy}; \
                 Expand-Archive -Path '{tmp_zip}' -DestinationPath '{tmp_dir}' -Force; \
                 $found = Get-ChildItem -Path '{tmp_dir}' -Recurse -Filter '{exe}' -File | Select-Object -First 1; \
                 if (-not $found) {{ throw 'Executable {exe} not found inside archive' }}; \
                 Copy-Item -Path (Join-Path $found.DirectoryName '*') -Destination '{dst}' -Recurse -Force; \
                 Remove-Item -Force '{tmp_zip}' -ErrorAction SilentlyContinue; \
                 Remove-Item -Recurse -Force '{tmp_dir}' -ErrorAction SilentlyContinue",
                url = url.replace('\'', "''"),
                tmp_zip = tmp_zip.display().to_string().replace('\'', "''"),
                tmp_dir = tmp_dir.display().to_string().replace('\'', "''"),
                exe = exe_name.replace('\'', "''"),
                dst = target_bin_dir.display().to_string().replace('\'', "''"),
                proxy = proxy_flag
            );
            run_ps(&ps)?;
            if dest_exe.is_file() {
                Ok(dest_exe)
            } else {
                Err(format!("archive extracted but {} was not found", dest_exe.display()))
            }
        }
        InstallSource::Winget { pkg_id } => {
            let _ = tx.send(InstallEvent::Progress {
                svc_id: svc_id.to_string(),
                msg: format!("Installing {} via winget…", pkg_id),
                pct: Some(0.30),
            });
            let winget = find_winget().ok_or_else(|| {
                "winget.exe was not found on this machine. Install App Installer from Microsoft Store or place the binary manually.".to_string()
            })?;
            let mut cmd = Command::new(&winget);
            cmd.args([
                "install",
                "--id",
                pkg_id,
                "--exact",
                "--accept-package-agreements",
                "--accept-source-agreements",
                "--silent",
            ]);
            if let Some(p) = proxy {
                cmd.env("HTTP_PROXY", p).env("HTTPS_PROXY", p);
            }
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);

            let out = cmd
                .output()
                .map_err(|e| format!("failed to launch winget: {}", e))?;
            if !out.status.success() {
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let detail = if !stderr.is_empty() { stderr } else { stdout };
                // winget returns -1978335189 (0x8A15002B) when already installed & up to date
                if !detail.to_ascii_lowercase().contains("already installed") {
                    return Err(format!(
                        "winget install {} failed: {}",
                        pkg_id,
                        detail.lines().last().unwrap_or("unknown error")
                    ));
                }
            }
            // Locate installed executable and copy/shim into target_bin_dir so it registers in RustEnv's binary list.
            let _ = tx.send(InstallEvent::Progress {
                svc_id: svc_id.to_string(),
                msg: format!("Registering {} binaries…", svc_id),
                pct: Some(0.80),
            });
            if let Some(found) = locate_installed_exe(exe_name) {
                link_into_bin_dir(&found, target_bin_dir, exe_name)?;
                if svc_id == "mariadb" {
                    copy_mariadb_extras(&found, target_bin_dir);
                }
                Ok(dest_exe)
            } else {
                Err(format!(
                    "winget installed {} — restart RustEnv or place {} into {}",
                    pkg_id,
                    exe_name,
                    target_bin_dir.display()
                ))
            }
        }
        InstallSource::NpmGlobal { pkg } => {
            let npm = find_on_path("npm.cmd")
                .or_else(|| find_on_path("npm"))
                .ok_or_else(|| "npm was not found on PATH. Install Node.js first.".to_string())?;
            let mut cmd = Command::new(&npm);
            cmd.args(["install", "-g", pkg]);
            if let Some(p) = proxy {
                cmd.env("HTTP_PROXY", p).env("HTTPS_PROXY", p);
            }
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);

            let out = cmd
                .output()
                .map_err(|e| format!("failed to run npm: {}", e))?;
            if !out.status.success() {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                return Err(format!(
                    "npm install -g {} failed: {}",
                    pkg,
                    err.lines().last().unwrap_or("unknown error")
                ));
            }
            if let Some(found) = locate_installed_exe(exe_name) {
                link_into_bin_dir(&found, target_bin_dir, exe_name)?;
                Ok(dest_exe)
            } else {
                Err(format!(
                    "npm installed {} — ensure %APPDATA%\\npm is on PATH",
                    pkg
                ))
            }
        }
    }
}

fn run_ps(script: &str) -> Result<(), String> {
    let mut cmd = Command::new(powershell_exe());
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd
        .output()
        .map_err(|e| format!("failed to start PowerShell: {}", e))?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(stderr
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("PowerShell install script failed")
            .to_string())
    }
}

fn find_winget() -> Option<PathBuf> {
    if let Some(p) = find_on_path("winget.exe") {
        return Some(p);
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let cand = PathBuf::from(local)
            .join("Microsoft")
            .join("WindowsApps")
            .join("winget.exe");
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

fn find_on_path(exe: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let cand = dir.join(exe);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

fn locate_installed_exe(exe_name: &str) -> Option<PathBuf> {
    if let Some(p) = find_on_path(exe_name) {
        return Some(p);
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        roots.push(PathBuf::from(&appdata).join("npm"));
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        // Check WinGet\Packages before WinGet\Links so we find the real package
        // directory (including sibling DLLs) instead of a WinGet symlink stub.
        roots.push(PathBuf::from(&local).join("Microsoft").join("WinGet").join("Packages"));
        roots.push(PathBuf::from(&local).join("Microsoft").join("WinGet").join("Links"));
        roots.push(PathBuf::from(&local).join("Programs"));
    }
    if let Ok(pf) = std::env::var("ProgramFiles") {
        roots.push(PathBuf::from(pf));
    }

    for root in roots {
        let direct = root.join(exe_name);
        if direct.is_file() {
            return Some(direct);
        }
        if let Ok(entries) = std::fs::read_dir(&root) {
            for e in entries.flatten() {
                let p = e.path();
                if !p.is_dir() {
                    continue;
                }
                for sub in ["", "bin", "cmd"] {
                    let cand = if sub.is_empty() {
                        p.join(exe_name)
                    } else {
                        p.join(sub).join(exe_name)
                    };
                    if cand.is_file() {
                        return Some(cand);
                    }
                }
            }
        }
    }
    None
}

/// Copy the executable and its sibling DLLs/runtime files into `target_bin_dir`
/// so portable packages (like llama.cpp with ggml*.dll / llama.dll) run cleanly
/// from RustEnv's own `data/<id>/bin/` folder.
fn link_into_bin_dir(installed: &Path, target_bin_dir: &Path, exe_name: &str) -> Result<(), String> {
    let _ = std::fs::create_dir_all(target_bin_dir);
    let dest = target_bin_dir.join(exe_name);
    if installed != dest {
        std::fs::copy(installed, &dest).map_err(|e| {
            format!(
                "failed to copy {} into {}: {}",
                exe_name,
                target_bin_dir.display(),
                e
            )
        })?;
    }
    // Copy sibling DLLs (needed by llama-server.exe, mysqld.exe, etc.)
    if let Some(src_dir) = installed.parent() {
        if let Ok(entries) = std::fs::read_dir(src_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_file() {
                    continue;
                }
                let is_dll = p
                    .extension()
                    .map(|e| e.eq_ignore_ascii_case("dll"))
                    .unwrap_or(false);
                if is_dll {
                    if let Some(fname) = p.file_name() {
                        let dst_dll = target_bin_dir.join(fname);
                        if !dst_dll.exists() {
                            let _ = std::fs::copy(&p, &dst_dll);
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

/// Copy `mariadb-install-db.exe` and `../share/` alongside `mariadbd.exe` so
/// MariaDB can initialize its datadir and load `errmsg.sys` from RustEnv's own tree.
fn copy_mariadb_extras(installed_exe: &Path, target_bin_dir: &Path) {
    let Some(src_bin) = installed_exe.parent() else { return };
    for extra in ["mariadb-install-db.exe", "mariadb.exe", "mariadb-admin.exe"] {
        let src = src_bin.join(extra);
        let dst = target_bin_dir.join(extra);
        if src.is_file() && !dst.exists() {
            let _ = std::fs::copy(&src, &dst);
        }
    }
    if let (Some(src_root), Some(dst_root)) = (src_bin.parent(), target_bin_dir.parent()) {
        let src_share = src_root.join("share");
        let dst_share = dst_root.join("share");
        if src_share.is_dir() && !dst_share.join("english").join("errmsg.sys").is_file() {
            let _ = copy_dir_recursive(&src_share, &dst_share);
        }
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir_recursive(&path, &target)?;
        } else if !target.exists() {
            let _ = std::fs::copy(&path, &target);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn major_services_have_install_sources() {
        for id in [
            "nginx", "caddy", "mysql", "mariadb", "postgresql", "redis", "minio", "mailpit",
            "meilisearch", "ollama", "llamacpp", "n8n", "cloudflared", "git",
        ] {
            assert!(source_for(id).is_some(), "expected install source for {id}");
        }
    }
}
