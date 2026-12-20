// Background package installer for missing service binaries.
//
// Installs packages into the configured binaries directory (`<bins_dir>/<id>/bin/`)
// using official portable downloads, winget, or npm (respecting the HTTP proxy
// configured in Settings). Never blocks the UI thread.

use crate::model::Service;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Mutex;
use std::time::Duration;

/// Serializes `winget install` invocations so clicking "Start all" never hits
/// winget's SQLite lock error (`Failed when opening source(s)`).
static WINGET_LOCK: Mutex<()> = Mutex::new(());

pub const DEFAULT_LLAMACPP_MODEL_NAME: &str = "qwen2.5-0.5b-instruct-q4_k_m.gguf";
pub const DEFAULT_LLAMACPP_MODEL_URL: &str =
    "https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF/resolve/main/qwen2.5-0.5b-instruct-q4_k_m.gguf";
const DEFAULT_LLAMACPP_MODEL_BYTES: u64 = 491_400_032;

/// Direct HuggingFace download URLs for the preset GGUF models listed in `llama.cpp` Models tab.
pub fn gguf_download_url(filename: &str) -> Option<(&'static str, u64)> {
    match filename.to_ascii_lowercase().as_str() {
        "qwen2.5-0.5b-instruct-q4_k_m.gguf" => Some((
            "https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF/resolve/main/qwen2.5-0.5b-instruct-q4_k_m.gguf",
            491_000_000,
        )),
        "llama-3.2-3b-instruct-q4_k_m.gguf" => Some((
            "https://huggingface.co/bartowski/Llama-3.2-3B-Instruct-GGUF/resolve/main/Llama-3.2-3B-Instruct-Q4_K_M.gguf",
            2_020_000_000,
        )),
        "qwen2.5-7b-instruct-q4_k_m.gguf" => Some((
            "https://huggingface.co/Qwen/Qwen2.5-7B-Instruct-GGUF/resolve/main/qwen2.5-7b-instruct-q4_k_m.gguf",
            4_680_000_000,
        )),
        "mistral-7b-instruct-v0.3-q4_k_m.gguf" => Some((
            "https://huggingface.co/bartowski/Mistral-7B-Instruct-v0.3-GGUF/resolve/main/Mistral-7B-Instruct-v0.3-Q4_K_M.gguf",
            4_370_000_000,
        )),
        "phi-3.5-mini-instruct-q4_k_m.gguf" => Some((
            "https://huggingface.co/bartowski/Phi-3.5-mini-instruct-GGUF/resolve/main/Phi-3.5-mini-instruct-Q4_K_M.gguf",
            2_390_000_000,
        )),
        "nomic-embed-text-v1.5-q8_0.gguf" => Some((
            "https://huggingface.co/nomic-ai/nomic-embed-text-v1.5-GGUF/resolve/main/nomic-embed-text-v1.5.Q8_0.gguf",
            146_000_000,
        )),
        _ => None,
    }
}

/// Scan `models/llamacpp` for installed `.gguf` files (> 1 MB), returning `(filename, bytes)`.
pub fn scan_local_gguf_models(dir: &Path) -> Vec<(String, u64)> {
    let mut found = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_file()
                && p.extension()
                    .map(|ext| ext.eq_ignore_ascii_case("gguf"))
                    .unwrap_or(false)
            {
                let len = e.metadata().map(|m| m.len()).unwrap_or(0);
                if len > 1_000_000 {
                    if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                        found.push((name.to_string(), len));
                    }
                }
            }
        }
    }
    found.sort_by_key(|a| a.0.to_ascii_lowercase());
    found
}

/// Scan `models/ollama/manifests/registry.ollama.ai/library` for installed Ollama models (`name:tag`).
pub fn scan_local_ollama_models(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let lib = dir
        .join("manifests")
        .join("registry.ollama.ai")
        .join("library");
    if let Ok(models) = std::fs::read_dir(&lib) {
        for m in models.flatten() {
            let mp = m.path();
            if !mp.is_dir() {
                continue;
            }
            let Some(mname) = mp.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if let Ok(tags) = std::fs::read_dir(&mp) {
                for t in tags.flatten() {
                    if t.path().is_file() {
                        if let Some(tag) = t.file_name().to_str() {
                            if tag == "latest" {
                                found.push(mname.to_string());
                            }
                            found.push(format!("{}:{}", mname, tag));
                        }
                    }
                }
            }
        }
    }
    found
}

#[derive(Clone, Debug)]
pub struct ModelPullEvent {
    pub svc_id: String,
    pub model_name: String,
    pub progress: f32,
    pub done: Option<Result<String, String>>,
}

/// Download a specific `llama.cpp` GGUF model or pull an `ollama` model into the
/// configured `models/` directory on a background thread, streaming progress events.
pub fn spawn_model_download(
    svc_id: String,
    model_name: String,
    target_dir: PathBuf,
    ollama_exe: Option<PathBuf>,
    proxy: Option<String>,
    tx: Sender<ModelPullEvent>,
) {
    std::thread::spawn(move || {
        let _ = std::fs::create_dir_all(&target_dir);
        if svc_id == "llamacpp" {
            let dest = target_dir.join(&model_name);
            if dest.is_file()
                && std::fs::metadata(&dest)
                    .map(|m| m.len() > 1_000_000)
                    .unwrap_or(false)
            {
                let _ = tx.send(ModelPullEvent {
                    svc_id,
                    model_name: model_name.clone(),
                    progress: 1.0,
                    done: Some(Ok(format!(
                        "Model {} sudah tersedia di {}",
                        model_name,
                        target_dir.display()
                    ))),
                });
                return;
            }
            let Some((url, expected_bytes)) = gguf_download_url(&model_name) else {
                let _ = tx.send(ModelPullEvent {
                    svc_id,
                    model_name: model_name.clone(),
                    progress: 0.0,
                    done: Some(Err(format!(
                        "URL unduhan otomatis belum tersedia untuk {}. Letakkan file di {}",
                        model_name,
                        target_dir.display()
                    ))),
                });
                return;
            };
            let part = target_dir.join(format!("{}.part", model_name));
            let _ = std::fs::remove_file(&part);
            let curl = if Path::new(r"C:\Windows\System32\curl.exe").is_file() {
                r"C:\Windows\System32\curl.exe"
            } else {
                "curl"
            };
            let mut cmd = Command::new(curl);
            cmd.args(["-L", "--fail", "--silent", "--show-error", "-o"])
                .arg(&part);
            if let Some(ref p) = proxy {
                cmd.args(["-x", p]);
            }
            cmd.arg(url)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped());
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);

            match cmd.spawn() {
                Ok(mut child) => loop {
                    match child.try_wait() {
                        Ok(Some(status)) => {
                            if status.success() && part.is_file() {
                                let _ = std::fs::rename(&part, &dest);
                                let _ = tx.send(ModelPullEvent {
                                    svc_id,
                                    model_name: model_name.clone(),
                                    progress: 1.0,
                                    done: Some(Ok(format!(
                                        "Model {} berhasil diunduh ke {}",
                                        model_name,
                                        target_dir.display()
                                    ))),
                                });
                            } else {
                                let _ = std::fs::remove_file(&part);
                                let _ = tx.send(ModelPullEvent {
                                    svc_id,
                                    model_name: model_name.clone(),
                                    progress: 0.0,
                                    done: Some(Err(format!("Gagal mengunduh {}", model_name))),
                                });
                            }
                            return;
                        }
                        Ok(None) => {
                            let cur = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                            let pct = (cur as f32 / expected_bytes.max(1) as f32).clamp(0.02, 0.98);
                            let _ = tx.send(ModelPullEvent {
                                svc_id: svc_id.clone(),
                                model_name: model_name.clone(),
                                progress: pct,
                                done: None,
                            });
                            std::thread::sleep(std::time::Duration::from_millis(450));
                        }
                        Err(e) => {
                            let _ = std::fs::remove_file(&part);
                            let _ = tx.send(ModelPullEvent {
                                svc_id,
                                model_name,
                                progress: 0.0,
                                done: Some(Err(e.to_string())),
                            });
                            return;
                        }
                    }
                },
                Err(e) => {
                    let _ = tx.send(ModelPullEvent {
                        svc_id,
                        model_name,
                        progress: 0.0,
                        done: Some(Err(format!("gagal menjalankan curl: {}", e))),
                    });
                }
            }
        } else if svc_id == "ollama" {
            let Some(exe) = ollama_exe.filter(|p| p.is_file()) else {
                let _ = tx.send(ModelPullEvent {
                    svc_id,
                    model_name,
                    progress: 0.0,
                    done: Some(Err(
                        "Binary Ollama tidak ditemukan. Install & Start Ollama dulu.".to_string(),
                    )),
                });
                return;
            };
            let mut cmd = Command::new(&exe);
            cmd.args(["pull", &model_name])
                .env("OLLAMA_MODELS", &target_dir)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped());
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
            let _ = tx.send(ModelPullEvent {
                svc_id: svc_id.clone(),
                model_name: model_name.clone(),
                progress: 0.25,
                done: None,
            });
            match cmd.output() {
                Ok(out) if out.status.success() => {
                    let _ = tx.send(ModelPullEvent {
                        svc_id,
                        model_name: model_name.clone(),
                        progress: 1.0,
                        done: Some(Ok(format!("Model Ollama {} berhasil diunduh", model_name))),
                    });
                }
                Ok(out) => {
                    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    let _ = tx.send(ModelPullEvent {
                        svc_id,
                        model_name,
                        progress: 0.0,
                        done: Some(Err(if err.is_empty() {
                            "ollama pull gagal — pastikan layanan Ollama sedang Running".to_string()
                        } else {
                            err
                        })),
                    });
                }
                Err(e) => {
                    let _ = tx.send(ModelPullEvent {
                        svc_id,
                        model_name,
                        progress: 0.0,
                        done: Some(Err(e.to_string())),
                    });
                }
            }
        }
    });
}

/// Returns `true` if `models/llamacpp/` already contains a `.gguf` model
/// (also auto-migrates any `.gguf` found in legacy `binary/llamacpp/models/`).
pub fn llamacpp_has_model(_svc: &Service) -> bool {
    let models_dir = crate::model::models_dir("llamacpp");
    let _ = std::fs::create_dir_all(&models_dir);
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
                        .and_then(|e| e.to_str())
                        .map(|e| e.eq_ignore_ascii_case("gguf"))
                        .unwrap_or(false)
                {
                    if let Some(name) = p.file_name() {
                        let dst = models_dir.join(name);
                        let _ = std::fs::rename(&p, &dst)
                            .or_else(|_| std::fs::copy(&p, &dst).map(|_| ()));
                        return dst.is_file() || p.is_file();
                    }
                }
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
    /// Resolve the latest GitHub Release portable ZIP matching `asset_contains`, then extract it.
    GitHubZip {
        repo: &'static str,
        asset_contains: &'static str,
    },
    /// Install via Windows Package Manager (`winget`), then locate/link into `<bins_dir>/<id>/bin/`.
    Winget { pkg_id: &'static str },
    /// Install globally via `npm install -g <pkg>` (auto-installs portable Node.js if needed).
    NpmGlobal { pkg: &'static str },
    /// Install a Python package via pip / official Windows PowerShell installer.
    PipOrScript {
        pkg: &'static str,
        ps1_url: &'static str,
    },
    /// Download official `rustup-init.exe` and run it silently (`-y --no-modify-path`).
    RustupInit,
    /// Create a Docker/Podman launcher shim for Linux-only servers (e.g. Typesense).
    DockerShim {
        image: &'static str,
        container_args: &'static str,
    },
    /// Register locally installed Antigravity CLI as `agy.cmd`.
    AntigravityShim,
}

/// Official installation source for each service id.
pub fn source_for(id: &str) -> Option<InstallSource> {
    match id {
        // Direct single binaries & portable ZIPs (land directly inside `<bins_dir>/<id>/bin/`)
        "minio" => Some(InstallSource::GitHubZip {
            repo: "rustfs/rustfs",
            asset_contains: "windows-x86_64",
        }),
        "dns" => Some(InstallSource::GitHubZip {
            repo: "AdguardTeam/AdGuardHome",
            asset_contains: "windows_amd64.zip",
        }),
        "ftpsrv" => Some(InstallSource::GitHubZip {
            repo: "drakkan/sftpgo",
            asset_contains: "windows_portable.zip",
        }),
        "cloudflared" => Some(InstallSource::DirectExe {
            url: "https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-windows-amd64.exe",
        }),
        "meilisearch" => Some(InstallSource::DirectExe {
            url: "https://github.com/meilisearch/meilisearch/releases/latest/download/meilisearch-windows-amd64.exe",
        }),
        "caddy" => Some(InstallSource::GitHubZip {
            repo: "caddyserver/caddy",
            asset_contains: "windows_amd64.zip",
        }),
        "frankenphp" => Some(InstallSource::GitHubZip {
            repo: "php/frankenphp",
            asset_contains: "windows-x86_64.zip",
        }),
        "mailpit" => Some(InstallSource::PortableZip {
            url: "https://github.com/axllent/mailpit/releases/latest/download/mailpit-windows-amd64.zip",
        }),
        "consul" => Some(InstallSource::PortableZip {
            url: "https://releases.hashicorp.com/consul/1.20.2/consul_1.20.2_windows_amd64.zip",
        }),
        "nginx" => Some(InstallSource::PortableZip {
            url: "https://nginx.org/download/nginx-1.27.3.zip",
        }),
        "apache" => Some(InstallSource::PortableZip {
            url: "https://www.apachelounge.com/download/VS17/binaries/httpd-2.4.66-251206-win64-VS17.zip",
        }),
        "php" => Some(InstallSource::PortableZip {
            url: "https://windows.php.net/downloads/releases/archives/php-8.4.4-nts-Win32-vs17-x64.zip",
        }),
        "node" => Some(InstallSource::PortableZip {
            url: "https://nodejs.org/dist/v22.14.0/node-v22.14.0-win-x64.zip",
        }),
        "python" => Some(InstallSource::PortableZip {
            url: "https://www.python.org/ftp/python/3.12.8/python-3.12.8-embed-amd64.zip",
        }),
        "golang" => Some(InstallSource::PortableZip {
            url: "https://go.dev/dl/go1.23.6.windows-amd64.zip",
        }),
        "java" => Some(InstallSource::PortableZip {
            url: "https://api.adoptium.net/v3/binary/latest/21/ga/windows/x64/jdk/hotspot/normal/eclipse?project=jdk",
        }),
        "rust" => Some(InstallSource::RustupInit),
        "ruby" => Some(InstallSource::Winget {
            pkg_id: "RubyInstallerTeam.RubyWithDevKit.3.3",
        }),
        "deno" => Some(InstallSource::PortableZip {
            url: "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip",
        }),
        "bun" => Some(InstallSource::PortableZip {
            url: "https://github.com/oven-sh/bun/releases/latest/download/bun-windows-x64.zip",
        }),
        "dotnet" => Some(InstallSource::Winget {
            pkg_id: "Microsoft.DotNet.SDK.9",
        }),
        "flutter" => Some(InstallSource::PortableZip {
            url: "https://storage.googleapis.com/flutter_infra_release/releases/stable/windows/flutter_windows_3.27.4-stable.zip",
        }),
        "gradle" => Some(InstallSource::PortableZip {
            url: "https://services.gradle.org/distributions/gradle-8.12-bin.zip",
        }),
        "mysql" => Some(InstallSource::PortableZip {
            url: "https://dev.mysql.com/get/Downloads/MySQL-8.4/mysql-8.4.3-winx64.zip",
        }),
        "mariadb" => Some(InstallSource::PortableZip {
            url: "https://archive.mariadb.org/mariadb-11.4.4/winx64-packages/mariadb-11.4.4-winx64.zip",
        }),
        "postgresql" => Some(InstallSource::PortableZip {
            url: "https://get.enterprisedb.com/postgresql/postgresql-17.2-1-windows-x64-binaries.zip",
        }),
        "mongodb" => Some(InstallSource::PortableZip {
            url: "https://fastdl.mongodb.org/windows/mongodb-windows-x86_64-8.0.4.zip",
        }),
        "clickhouse" => Some(InstallSource::DirectExe {
            url: "https://builds.clickhouse.com/master/windows/clickhouse.exe",
        }),
        "redis" => Some(InstallSource::GitHubZip {
            repo: "redis-windows/redis-windows",
            asset_contains: "Windows-x64-msys2.zip",
        }),
        "memcached" => Some(InstallSource::PortableZip {
            url: "https://github.com/ServBay/Memcached-Windows-Portable/releases/download/memcached-1.6.45-win-x64/memcached-1.6.45-win64-mingw.zip",
        }),
        "rabbitmq" => Some(InstallSource::GitHubZip {
            repo: "rabbitmq/rabbitmq-server",
            asset_contains: "windows",
        }),
        "elasticsearch" => Some(InstallSource::PortableZip {
            url: "https://artifacts.elastic.co/downloads/elasticsearch/elasticsearch-8.17.1-windows-x86_64.zip",
        }),
        "typesense" => Some(InstallSource::DockerShim {
            image: "typesense/typesense:27.1",
            container_args: "--data-dir /data --api-key=rustenv-dev-key --enable-cors",
        }),
        "zincsearch" => Some(InstallSource::GitHubZip {
            repo: "zincsearch/zincsearch",
            asset_contains: "windows_x86_64.tar.gz",
        }),
        "ollama" => Some(InstallSource::PortableZip {
            url: "https://github.com/ollama/ollama/releases/latest/download/ollama-windows-amd64.zip",
        }),
        "llamacpp" => Some(InstallSource::PortableZip {
            url: "https://github.com/ggml-org/llama.cpp/releases/download/b13435/llama-b13435-bin-win-cpu-x64.zip",
        }),
        "podman" => Some(InstallSource::Winget {
            pkg_id: "RedHat.Podman",
        }),
        "git" => Some(InstallSource::GitHubZip {
            repo: "git-for-windows/git",
            asset_contains: "64-bit.zip",
        }),
        "n8n" => Some(InstallSource::NpmGlobal { pkg: "n8n" }),
        "claudecode" => Some(InstallSource::Winget {
            pkg_id: "Anthropic.ClaudeCode",
        }),
        "copilotcli" => Some(InstallSource::NpmGlobal {
            pkg: "@github/copilot",
        }),
        "antigravity" => Some(InstallSource::AntigravityShim),
        "opencode" => Some(InstallSource::NpmGlobal { pkg: "opencode-ai" }),
        "codex" => Some(InstallSource::NpmGlobal {
            pkg: "@openai/codex",
        }),
        "openclaw" => Some(InstallSource::NpmGlobal { pkg: "openclaw" }),
        "hermes" => Some(InstallSource::PipOrScript {
            pkg: "hermes-agent",
            ps1_url: "https://hermes-agent.nousresearch.com/install.ps1",
        }),
        _ => None,
    }
}

/// Remove a service's installed binary and dependency directories inside
/// `data/<svc_id>/` while strictly preserving default system config files,
/// vhosts, logs, and database data directories.
pub fn uninstall_service(svc: &Service) -> Result<String, String> {
    let svc_dir = crate::model::binary_dir().join(&svc.id);
    let mut removed_items = 0usize;

    // 1. Remove `data/<svc_id>/bin` (keep any config files if user stored them under `common/conf` or `conf`).
    let bin_dir = svc_dir.join("bin");
    if bin_dir.is_dir() {
        if let Err(e) = std::fs::remove_dir_all(&bin_dir) {
            return Err(format!(
                "Failed removing {} (make sure the service is stopped): {}",
                bin_dir.display(),
                e
            ));
        }
        removed_items += 1;
    }

    // 2. Remove extracted runtime dependency directories directly under `data/<svc_id>/`,
    //    never touching `common`, `conf`, `config`, `vhost`, `logs`, `data`, or `models`.
    let dep_dirs = [
        "lib", "libexec", "share", "include", "ext", "modules", "licenses", "docs", "doc",
        "scripts", "temp", "sbin",
    ];
    for sub in dep_dirs {
        let p = svc_dir.join(sub);
        if p.is_dir() && std::fs::remove_dir_all(&p).is_ok() {
            removed_items += 1;
        }
    }

    // 3. Clear any custom binary override for this service if it pointed inside the removed tree.
    if let Some(custom) = crate::bins::custom_path(&svc.id) {
        if !custom.exists() || custom.starts_with(&svc_dir) {
            crate::bins::set_custom_path(&svc.id, None);
        }
    }

    if removed_items == 0 {
        return Err(format!(
            "No installed binary files found under {}",
            svc_dir.display()
        ));
    }

    Ok(format!(
        "Uninstalled {} binaries & dependencies ({} folder(s) removed; system config preserved)",
        svc.name, removed_items
    ))
}

pub fn source_label(id: &str) -> &'static str {
    match source_for(id) {
        Some(InstallSource::DirectExe { .. }) => "direct binary download",
        Some(InstallSource::PortableZip { .. }) => "official portable ZIP",
        Some(InstallSource::GitHubZip { .. }) => "official GitHub portable ZIP",
        Some(InstallSource::Winget { .. }) => "winget package",
        Some(InstallSource::NpmGlobal { .. }) => "npm package (auto Node.js)",
        Some(InstallSource::PipOrScript { .. }) => "pip / official installer",
        Some(InstallSource::RustupInit) => "official rustup installer (silent)",
        Some(InstallSource::DockerShim { .. }) => "Docker / Podman launcher shim",
        Some(InstallSource::AntigravityShim) => "Antigravity CLI shim",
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
            install_portable_zip(svc_id, exe_name, url, target_bin_dir, proxy, tx)
        }
        InstallSource::GitHubZip {
            repo,
            asset_contains,
        } => {
            let _ = tx.send(InstallEvent::Progress {
                svc_id: svc_id.to_string(),
                msg: format!("Resolving latest {} portable ZIP…", svc_id),
                pct: Some(0.15),
            });
            let url = resolve_github_zip_url(repo, asset_contains, proxy)?;
            let installed = install_portable_zip(svc_id, exe_name, &url, target_bin_dir, proxy, tx)?;
            if svc_id == "rabbitmq" && crate::infra::process::find_erlang_home().is_none() {
                let _ = tx.send(InstallEvent::Progress {
                    svc_id: svc_id.to_string(),
                    msg: "Erlang/OTP not found — installing portable Erlang/OTP…".to_string(),
                    pct: Some(0.76),
                });
                let erl_bin = crate::model::binary_dir().join("erlang").join("bin");
                let _ = std::fs::create_dir_all(&erl_bin);
                let erl_url = resolve_github_zip_url("erlang/otp", "otp_win64_", proxy)?;
                install_portable_zip("erlang", "erl.exe", &erl_url, &erl_bin, proxy, tx)?;
            }
            Ok(installed)
        }
        InstallSource::RustupInit => {
            let _ = tx.send(InstallEvent::Progress {
                svc_id: svc_id.to_string(),
                msg: "Downloading rustup-init.exe…".to_string(),
                pct: Some(0.20),
            });
            let tmp_exe = std::env::temp_dir().join("rustup-init.exe");
            download_file_curl("https://win.rustup.rs/x86_64", &tmp_exe, proxy)?;

            let _ = tx.send(InstallEvent::Progress {
                svc_id: svc_id.to_string(),
                msg: "Installing Rust toolchain silently (minimal profile)…".to_string(),
                pct: Some(0.55),
            });
            let mut cmd = Command::new(&tmp_exe);
            cmd.args([
                "-y",
                "--no-modify-path",
                "--profile",
                "minimal",
                "--default-toolchain",
                "stable",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
            if let Some(p) = proxy {
                cmd.env("HTTP_PROXY", p).env("HTTPS_PROXY", p);
            }
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);

            let out = cmd
                .output()
                .map_err(|e| format!("failed to run rustup-init.exe: {}", e))?;
            let _ = std::fs::remove_file(&tmp_exe);
            if !out.status.success() {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                return Err(format!(
                    "rustup-init failed: {}",
                    err.lines().last().unwrap_or("non-zero exit")
                ));
            }
            let _ = tx.send(InstallEvent::Progress {
                svc_id: svc_id.to_string(),
                msg: "Registering rust binaries…".to_string(),
                pct: Some(0.85),
            });
            if let Some(found) = locate_installed_exe(exe_name) {
                link_into_bin_dir(&found, target_bin_dir, exe_name)?;
                if let Some(src_dir) = found.parent() {
                    for extra in ["rustc.exe", "rustup.exe"] {
                        let s = src_dir.join(extra);
                        let d = target_bin_dir.join(extra);
                        if s.is_file() && !d.exists() {
                            let _ = std::fs::copy(&s, &d);
                        }
                    }
                }
                Ok(dest_exe)
            } else {
                Err(format!(
                    "rustup installed, but {} was not found in %USERPROFILE%\\.cargo\\bin",
                    exe_name
                ))
            }
        }
        InstallSource::Winget { pkg_id } => {
            let _ = tx.send(InstallEvent::Progress {
                svc_id: svc_id.to_string(),
                msg: format!("Waiting for winget queue ({})…", pkg_id),
                pct: Some(0.18),
            });
            let _guard = WINGET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let _ = tx.send(InstallEvent::Progress {
                svc_id: svc_id.to_string(),
                msg: format!("Installing {} via winget…", pkg_id),
                pct: Some(0.35),
            });
            let winget = find_winget().ok_or_else(|| {
                "winget.exe was not found on this machine. Install App Installer from Microsoft Store or place the binary manually.".to_string()
            })?;
            let run_winget = || -> Result<std::process::Output, String> {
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
                cmd.output()
                    .map_err(|e| format!("failed to launch winget: {}", e))
            };

            let mut out = run_winget()?;
            if !out.status.success() {
                let combined = format!(
                    "{}\n{}",
                    String::from_utf8_lossy(&out.stdout),
                    String::from_utf8_lossy(&out.stderr)
                );
                if combined.to_ascii_lowercase().contains("opening source") {
                    let mut upd = Command::new(&winget);
                    upd.args(["source", "update"]);
                    #[cfg(windows)]
                    upd.creation_flags(CREATE_NO_WINDOW);
                    let _ = upd.output();
                    out = run_winget()?;
                }
            }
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
                } else if svc_id == "ruby" {
                    copy_ruby_extras(&found, target_bin_dir);
                } else if svc_id == "dotnet" {
                    copy_dotnet_extras(&found, target_bin_dir);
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
            // 1. Prefer RustEnv's own portable Node.js, then system PATH; auto-install portable Node.js if missing.
            let local_node_dir = crate::model::binary_dir().join("node").join("bin");
            let local_npm = local_node_dir.join("npm.cmd");
            let npm = if local_npm.is_file() {
                local_npm
            } else if let Some(sys_npm) = find_on_path("npm.cmd").or_else(|| find_on_path("npm")) {
                sys_npm
            } else {
                let _ = tx.send(InstallEvent::Progress {
                    svc_id: svc_id.to_string(),
                    msg: "Node.js not found — installing portable Node.js first…".to_string(),
                    pct: Some(0.18),
                });
                let _ = std::fs::create_dir_all(&local_node_dir);
                install_portable_zip(
                    "node",
                    "node.exe",
                    "https://nodejs.org/dist/v22.14.0/node-v22.14.0-win-x64.zip",
                    &local_node_dir,
                    proxy,
                    tx,
                )?;
                local_node_dir.join("npm.cmd")
            };

            let _ = tx.send(InstallEvent::Progress {
                svc_id: svc_id.to_string(),
                msg: format!("Installing {} via npm…", pkg),
                pct: Some(0.52),
            });
            let npm_dir = npm.parent().unwrap_or(target_bin_dir);
            let cur_path = std::env::var("PATH").unwrap_or_default();
            let merged_path = format!("{};{}", npm_dir.display(), cur_path);

            let mut cmd = if cfg!(windows) {
                let mut c = Command::new("cmd.exe");
                c.arg("/C").arg(&npm);
                c
            } else {
                Command::new(&npm)
            };
            cmd.args([
                "install",
                "-g",
                "--prefix",
                &target_bin_dir.display().to_string(),
                pkg,
            ])
            .env("PATH", &merged_path);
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
            if dest_exe.is_file() {
                // Prepend the Node.js bin folder into the generated .cmd shim so it runs even when Node is not on System PATH.
                if cfg!(windows) && exe_name.ends_with(".cmd") {
                    if let Ok(orig) = std::fs::read_to_string(&dest_exe) {
                        let wrapped = format!(
                            "@SET \"PATH={};%PATH%\"\r\n{}",
                            npm_dir.display(),
                            orig
                        );
                        let _ = std::fs::write(&dest_exe, wrapped);
                    }
                }
                Ok(dest_exe)
            } else if let Some(found) = locate_installed_exe(exe_name) {
                link_into_bin_dir(&found, target_bin_dir, exe_name)?;
                Ok(dest_exe)
            } else {
                Err(format!(
                    "npm installed {} into {} but {} was not created",
                    pkg,
                    target_bin_dir.display(),
                    exe_name
                ))
            }
        }
        InstallSource::PipOrScript { pkg, ps1_url } => {
            let _ = tx.send(InstallEvent::Progress {
                svc_id: svc_id.to_string(),
                msg: format!("Installing {} via pip…", pkg),
                pct: Some(0.35),
            });
            // Collect Python interpreters (preferring system Python with pip over embeddable Python).
            let mut py_candidates: Vec<PathBuf> = Vec::new();
            if let Some(p) = find_on_path("python.exe").or_else(|| find_on_path("python")) {
                py_candidates.push(p);
            }
            #[cfg(windows)]
            if let Ok(local) = std::env::var("LOCALAPPDATA") {
                let py_base = PathBuf::from(&local).join("Programs").join("Python");
                if let Ok(entries) = std::fs::read_dir(&py_base) {
                    for e in entries.flatten() {
                        let cand = e.path().join("python.exe");
                        if cand.is_file() && !py_candidates.contains(&cand) {
                            py_candidates.push(cand);
                        }
                    }
                }
            }
            let local_py = crate::model::binary_dir()
                .join("python")
                .join("bin")
                .join("python.exe");
            if local_py.is_file() && !py_candidates.contains(&local_py) {
                py_candidates.push(local_py);
            }

            let mut installed_ok = false;
            let mut pip_err = String::new();
            for py in &py_candidates {
                let mut check_pip = Command::new(py);
                check_pip.args(["-m", "pip", "--version"]).stdin(Stdio::null());
                #[cfg(windows)]
                check_pip.creation_flags(CREATE_NO_WINDOW);
                if !check_pip.output().map(|o| o.status.success()).unwrap_or(false) {
                    continue;
                }
                let mut cmd = Command::new(py);
                cmd.args(["-m", "pip", "install", "--upgrade", pkg])
                    .stdin(Stdio::null());
                if let Some(p) = proxy {
                    cmd.env("HTTP_PROXY", p).env("HTTPS_PROXY", p);
                }
                #[cfg(windows)]
                cmd.creation_flags(CREATE_NO_WINDOW);
                match cmd.output() {
                    Ok(o) if o.status.success() => {
                        installed_ok = true;
                        break;
                    }
                    Ok(o) => {
                        pip_err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                    }
                    Err(e) => {
                        pip_err = e.to_string();
                    }
                }
            }
            if !installed_ok && cfg!(windows) {
                let _ = tx.send(InstallEvent::Progress {
                    svc_id: svc_id.to_string(),
                    msg: format!("Running official {} Windows installer…", svc_id),
                    pct: Some(0.55),
                });
                let ps = format!(
                    "$ProgressPreference='SilentlyContinue'; iex (irm '{}')",
                    ps1_url.replace('\'', "''")
                );
                let _ = run_ps(&ps);
            }
            if let Some(found) = locate_installed_exe(exe_name)
                .or_else(|| locate_installed_exe("hermes.cmd"))
                .or_else(|| locate_installed_exe("hermes-agent.exe"))
            {
                link_into_bin_dir(&found, target_bin_dir, exe_name)?;
                Ok(dest_exe)
            } else if !pip_err.is_empty() {
                Err(format!(
                    "pip install {} failed: {}",
                    pkg,
                    pip_err.lines().last().unwrap_or(&pip_err)
                ))
            } else {
                Err(format!(
                    "Could not install {} automatically. Ensure Python 3.11+ & pip are installed, then run `pip install {}`.",
                    svc_id, pkg
                ))
            }
        }
        InstallSource::DockerShim {
            image,
            container_args,
        } => {
            let _ = tx.send(InstallEvent::Progress {
                svc_id: svc_id.to_string(),
                msg: format!("Creating {} container launcher shim…", svc_id),
                pct: Some(0.60),
            });
            let data_dir = crate::model::service_data_dir(svc_id);
            let _ = std::fs::create_dir_all(&data_dir);
            let script = format!(
                "@echo off\r\n\
                 setlocal\r\n\
                 set \"DATA_DIR={data}\"\r\n\
                 where docker >nul 2>&1 && (\r\n\
                   docker run --rm -p 8108:8108 -v \"%DATA_DIR%:/data\" {image} {args}\r\n\
                   exit /b %ERRORLEVEL%\r\n\
                 )\r\n\
                 where podman >nul 2>&1 && (\r\n\
                   podman run --rm -p 8108:8108 -v \"%DATA_DIR%:/data\" {image} {args}\r\n\
                   exit /b %ERRORLEVEL%\r\n\
                 )\r\n\
                 echo Typesense on Windows requires Docker or Podman. Install Docker or Podman in RustEnv first.\r\n\
                 exit /b 1\r\n",
                data = data_dir.display(),
                image = image,
                args = container_args,
            );
            std::fs::write(&dest_exe, script)
                .map_err(|e| format!("failed to write {}: {}", dest_exe.display(), e))?;
            Ok(dest_exe)
        }
        InstallSource::AntigravityShim => {
            let _ = tx.send(InstallEvent::Progress {
                svc_id: svc_id.to_string(),
                msg: "Locating Antigravity CLI installation…".to_string(),
                pct: Some(0.45),
            });
            let mut agy_target: Option<PathBuf> = None;
            if let Ok(local) = std::env::var("LOCALAPPDATA") {
                for rel in [
                    PathBuf::from(&local)
                        .join("Programs")
                        .join("Antigravity")
                        .join("bin")
                        .join("antigravity.cmd"),
                    PathBuf::from(&local)
                        .join("Programs")
                        .join("Antigravity")
                        .join("Antigravity.exe"),
                ] {
                    if rel.is_file() {
                        agy_target = Some(rel);
                        break;
                    }
                }
            }
            if agy_target.is_none() {
                agy_target = find_on_path("agy.exe")
                    .or_else(|| find_on_path("antigravity.cmd"))
                    .or_else(|| find_on_path("Antigravity.exe"));
            }
            let Some(target) = agy_target else {
                return Err(
                    "Antigravity is not installed on this computer. Install Google Antigravity first."
                        .to_string(),
                );
            };
            let shim = format!(
                "@echo off\r\n\
                 if \"%~1\"==\"--version\" (\r\n\
                   echo Antigravity CLI ({})\r\n\
                   exit /b 0\r\n\
                 )\r\n\
                 \"{}\" %*\r\n",
                target.display(),
                target.display()
            );
            std::fs::write(&dest_exe, shim)
                .map_err(|e| format!("failed to write {}: {}", dest_exe.display(), e))?;
            Ok(dest_exe)
        }
    }
}

fn install_portable_zip(
    svc_id: &str,
    exe_name: &str,
    url: &str,
    target_bin_dir: &Path,
    proxy: Option<&str>,
    tx: &Sender<InstallEvent>,
) -> Result<PathBuf, String> {
    let dest_exe = target_bin_dir.join(exe_name);
    let _ = tx.send(InstallEvent::Progress {
        svc_id: svc_id.to_string(),
        msg: format!("Downloading {} portable ZIP…", svc_id),
        pct: Some(0.28),
    });
    let is_tgz = url.to_ascii_lowercase().ends_with(".tar.gz")
        || url.to_ascii_lowercase().ends_with(".tgz");
    let tmp_zip = std::env::temp_dir().join(if is_tgz {
        format!("rustenv-{}.tar.gz", svc_id)
    } else {
        format!("rustenv-{}.zip", svc_id)
    });
    let tmp_dir = std::env::temp_dir().join(format!("rustenv-{}-extract", svc_id));
    let _ = std::fs::remove_file(&tmp_zip);
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let _ = std::fs::create_dir_all(&tmp_dir);

    download_file_curl(url, &tmp_zip, proxy)?;

    let _ = tx.send(InstallEvent::Progress {
        svc_id: svc_id.to_string(),
        msg: format!("Extracting {} archive…", svc_id),
        pct: Some(0.68),
    });
    let svc_root = target_bin_dir.parent().unwrap_or(target_bin_dir);
    let extract_stmt = if is_tgz {
        format!(
            "& 'C:\\Windows\\System32\\tar.exe' -xzf '{tmp_zip}' -C '{tmp_dir}'",
            tmp_zip = tmp_zip.display().to_string().replace('\'', "''"),
            tmp_dir = tmp_dir.display().to_string().replace('\'', "''"),
        )
    } else {
        format!(
            "Expand-Archive -Path '{tmp_zip}' -DestinationPath '{tmp_dir}' -Force",
            tmp_zip = tmp_zip.display().to_string().replace('\'', "''"),
            tmp_dir = tmp_dir.display().to_string().replace('\'', "''"),
        )
    };
    let ps = format!(
        "$ProgressPreference='SilentlyContinue'; \
         Unblock-File -Path '{tmp_zip}' -ErrorAction SilentlyContinue; \
         {extract_stmt}; \
         $found = Get-ChildItem -Path '{tmp_dir}' -Recurse -Filter '{exe}' -File | Select-Object -First 1; \
         if (-not $found) {{ $found = Get-ChildItem -Path '{tmp_dir}' -Recurse -Filter '*.exe' -File | Select-Object -First 1 }}; \
         if (-not $found) {{ throw 'Executable {exe} not found inside archive' }}; \
         Copy-Item -Path (Join-Path $found.DirectoryName '*') -Destination '{dst}' -Recurse -Force; \
         if (-not (Test-Path (Join-Path '{dst}' '{exe}')) -and (Test-Path (Join-Path '{dst}' $found.Name))) {{ Copy-Item -Path (Join-Path '{dst}' $found.Name) -Destination (Join-Path '{dst}' '{exe}') -Force }}; \
         foreach ($sub in @('share','lib','pkg','src','conf','config','jdk','modules','htdocs','icons','error','cgi-bin','misc','releases','etc','plugins','escript','packages','dev','.git','mingw64','cmd','usr')) {{ \
             $pSub = Join-Path (Split-Path $found.DirectoryName -Parent) $sub; \
             if (Test-Path $pSub) {{ Copy-Item -Path $pSub -Destination '{root}' -Recurse -Force }}; \
         }}; \
         Get-ChildItem -Path (Split-Path $found.DirectoryName -Parent) -Filter 'erts-*' -Directory -ErrorAction SilentlyContinue | ForEach-Object {{ \
             Copy-Item -Path $_.FullName -Destination '{root}' -Recurse -Force \
         }}; \
         foreach ($rf in @('VERSION','version','go.env')) {{ \
             $pFile = Join-Path (Split-Path $found.DirectoryName -Parent) $rf; \
             if (Test-Path $pFile) {{ Copy-Item -Path $pFile -Destination '{root}' -Force }}; \
         }}; \
         Get-ChildItem -Path '{dst}' -Recurse -File -ErrorAction SilentlyContinue | Unblock-File -ErrorAction SilentlyContinue; \
         Remove-Item -Force '{tmp_zip}' -ErrorAction SilentlyContinue; \
         Remove-Item -Recurse -Force '{tmp_dir}' -ErrorAction SilentlyContinue",
        tmp_zip = tmp_zip.display().to_string().replace('\'', "''"),
        tmp_dir = tmp_dir.display().to_string().replace('\'', "''"),
        extract_stmt = extract_stmt,
        exe = exe_name.replace('\'', "''"),
        dst = target_bin_dir.display().to_string().replace('\'', "''"),
        root = svc_root.display().to_string().replace('\'', "''"),
    );
    run_ps(&ps)?;
    if dest_exe.is_file() {
        Ok(dest_exe)
    } else {
        Err(format!("archive extracted but {} was not found", dest_exe.display()))
    }
}

fn resolve_github_zip_url(
    repo: &str,
    asset_contains: &str,
    proxy: Option<&str>,
) -> Result<String, String> {
    let api_url = format!("https://api.github.com/repos/{}/releases/latest", repo);
    let curl = if Path::new(r"C:\Windows\System32\curl.exe").is_file() {
        r"C:\Windows\System32\curl.exe"
    } else {
        "curl"
    };
    let mut cmd = Command::new(curl);
    cmd.args([
        "-sL",
        "--fail",
        "--connect-timeout",
        "15",
        "-H",
        "User-Agent: RustEnv",
    ]);
    if let Some(p) = proxy {
        cmd.args(["-x", p]);
    }
    cmd.arg(&api_url).stdin(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd
        .output()
        .map_err(|e| format!("failed to query GitHub releases for {}: {}", repo, e))?;
    if !out.status.success() {
        return Err(format!("GitHub API query failed for {}", repo));
    }
    let body = String::from_utf8_lossy(&out.stdout);
    let needle = asset_contains.to_ascii_lowercase();
    let mut search_from = 0usize;
    while let Some(pos) = body[search_from..].find("\"browser_download_url\"") {
        let start = search_from + pos + "\"browser_download_url\"".len();
        let rest = body[start..].trim_start();
        if let Some(after_colon) = rest.strip_prefix(':') {
            let rest2 = after_colon.trim_start();
            if let Some(after_quote) = rest2.strip_prefix('"') {
                if let Some(end_quote) = after_quote.find('"') {
                    let candidate = &after_quote[..end_quote];
                    let lower = candidate.to_ascii_lowercase();
                    let is_archive = lower.ends_with(".zip")
                        || lower.ends_with(".tar.gz")
                        || lower.ends_with(".tgz");
                    if is_archive
                        && lower.contains(&needle)
                        && !lower.contains("busybox")
                    {
                        return Ok(candidate.to_string());
                    }
                }
            }
        }
        search_from = start;
    }
    Err(format!(
        "no portable ZIP asset matching '{}' found in latest {} release",
        asset_contains, repo
    ))
}

fn download_file_curl(url: &str, dest: &Path, proxy: Option<&str>) -> Result<(), String> {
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
        "-A",
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64)",
        "--connect-timeout",
        "20",
        "-o",
    ])
    .arg(dest);
    if let Some(p) = proxy {
        cmd.args(["-x", p]);
    }
    cmd.arg(url).stdin(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd
        .output()
        .map_err(|e| format!("failed to launch curl: {}", e))?;
    if out.status.success() && dest.is_file() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            format!("download failed for {}", url)
        } else {
            format!("download failed: {}", err)
        })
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
    if let Ok(profile) = std::env::var("USERPROFILE") {
        roots.push(PathBuf::from(&profile).join(".cargo").join("bin"));
        roots.push(PathBuf::from(&profile).join(".local").join("bin"));
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        roots.push(PathBuf::from(&appdata).join("npm"));
        let py_roam = PathBuf::from(&appdata).join("Python");
        if let Ok(entries) = std::fs::read_dir(&py_roam) {
            for e in entries.flatten() {
                roots.push(e.path().join("Scripts"));
            }
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        // Check WinGet\Packages before WinGet\Links so we find the real package
        // directory (including sibling DLLs) instead of a WinGet symlink stub.
        roots.push(PathBuf::from(&local).join("Microsoft").join("WinGet").join("Packages"));
        roots.push(PathBuf::from(&local).join("Microsoft").join("WinGet").join("Links"));
        roots.push(PathBuf::from(&local).join("Programs"));
        let py_local = PathBuf::from(&local).join("Programs").join("Python");
        if let Ok(entries) = std::fs::read_dir(&py_local) {
            for e in entries.flatten() {
                roots.push(e.path().join("Scripts"));
            }
        }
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
                // Also inspect one nested level (e.g. Program Files\RedHat\Podman\podman.exe
                // or Program Files\MySQL\MySQL Server 8.4\bin\mysqld.exe)
                if let Ok(sub_entries) = std::fs::read_dir(&p) {
                    for se in sub_entries.flatten() {
                        let sp = se.path();
                        if sp.is_dir() {
                            let direct_sp = sp.join(exe_name);
                            if direct_sp.is_file() {
                                return Some(direct_sp);
                            }
                            let cand = sp.join("bin").join(exe_name);
                            if cand.is_file() {
                                return Some(cand);
                            }
                        }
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
                let is_runtime = p
                    .extension()
                    .map(|e| e.eq_ignore_ascii_case("dll") || e.eq_ignore_ascii_case("manifest"))
                    .unwrap_or(false);
                if is_runtime {
                    if let Some(fname) = p.file_name() {
                        let dst_dll = target_bin_dir.join(fname);
                        if !dst_dll.exists() {
                            let _ = std::fs::copy(&p, &dst_dll);
                        }
                    }
                }
            }
        }
        let sxs_dir = src_dir.join("ruby_builtin_dlls");
        if sxs_dir.is_dir() {
            let _ = copy_dir_recursive(&sxs_dir, &target_bin_dir.join("ruby_builtin_dlls"));
        }
    }
    Ok(())
}

/// Copy Ruby's `ruby_builtin_dlls` (required for Windows SxS manifest) and `../lib`.
fn copy_ruby_extras(installed_exe: &Path, target_bin_dir: &Path) {
    let Some(src_bin) = installed_exe.parent() else { return };
    let sxs = src_bin.join("ruby_builtin_dlls");
    if sxs.is_dir() {
        let _ = copy_dir_recursive(&sxs, &target_bin_dir.join("ruby_builtin_dlls"));
    }
    if let (Some(src_root), Some(dst_root)) = (src_bin.parent(), target_bin_dir.parent()) {
        let src_lib = src_root.join("lib");
        if src_lib.is_dir() {
            let _ = copy_dir_recursive(&src_lib, &dst_root.join("lib"));
        }
    }
}

/// Copy .NET's `host/` directory next to `dotnet.exe` so `host\fxr\*\hostfxr.dll` loads cleanly.
fn copy_dotnet_extras(installed_exe: &Path, target_bin_dir: &Path) {
    let Some(src_dir) = installed_exe.parent() else { return };
    for sub in ["host", "shared", "sdk"] {
        let src = src_dir.join(sub);
        if src.is_dir() {
            let _ = copy_dir_recursive(&src, &target_bin_dir.join(sub));
        }
    }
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

/// Scaffold a web framework (`1 = Laravel PHP`, `2 = Laravel Rust`, `3 = CodeIgniter 4`)
/// into `target_dir` in a background thread.
pub fn scaffold_framework(
    framework: usize,
    target_dir: &Path,
    domain: &str,
    proxy: Option<&str>,
) -> Result<String, String> {
    let _ = std::fs::create_dir_all(target_dir);
    match framework {
        1 => {
            // Laravel PHP: prefer composer if available, otherwise download official laravel/laravel starter ZIP.
            if let Some(composer) = find_on_path("composer.bat").or_else(|| find_on_path("composer")) {
                let mut cmd = Command::new(composer);
                cmd.args(["create-project", "--prefer-dist", "laravel/laravel"])
                    .arg(target_dir)
                    .stdin(Stdio::null());
                if let Some(p) = proxy {
                    cmd.env("HTTP_PROXY", p).env("HTTPS_PROXY", p);
                }
                #[cfg(windows)]
                cmd.creation_flags(CREATE_NO_WINDOW);
                if let Ok(out) = cmd.output() {
                    if out.status.success() {
                        return Ok("Laravel PHP scaffolded via Composer".to_string());
                    }
                }
            }
            download_and_extract_starter_zip(
                "laravel",
                "https://github.com/laravel/laravel/archive/refs/heads/11.x.zip",
                target_dir,
                proxy,
            )?;
            Ok("Laravel PHP starter extracted (run `composer install` to fetch vendor)".to_string())
        }
        2 => {
            // Laravel Rust (Loco/Axum-style starter using local Rust toolchain).
            let cargo = crate::model::binary_dir()
                .join("rust")
                .join("bin")
                .join("cargo.exe");
            let cargo_bin = if cargo.is_file() {
                cargo
            } else {
                find_on_path("cargo.exe")
                    .or_else(|| find_on_path("cargo"))
                    .ok_or_else(|| "cargo.exe not found — install & start Rust first".to_string())?
            };
            let pkg_name: String = domain
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
                .collect();
            let pkg = if pkg_name.is_empty() || pkg_name.starts_with(|c: char| c.is_ascii_digit()) {
                format!("app_{}", pkg_name)
            } else {
                pkg_name
            };
            let mut cmd = Command::new(&cargo_bin);
            cmd.args(["init", "--name", &pkg])
                .arg(target_dir)
                .stdin(Stdio::null());
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
            let out = cmd
                .output()
                .map_err(|e| format!("failed to run cargo init: {}", e))?;
            if !out.status.success() {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                return Err(format!("cargo init failed: {}", err));
            }
            let main_rs = format!(
                "// Laravel-inspired Rust web starter for {domain}\n\
                 use std::io::{{Read, Write}};\n\
                 use std::net::TcpListener;\n\n\
                 fn main() {{\n\
                     let addr = \"127.0.0.1:3000\";\n\
                     let listener = TcpListener::bind(addr).expect(\"failed to bind\");\n\
                     println!(\"Laravel Rust starter listening on http://{{}}\", addr);\n\
                     for stream in listener.incoming().flatten() {{\n\
                         let mut s = stream;\n\
                         let mut buf = [0u8; 512];\n\
                         let _ = s.read(&mut buf);\n\
                         let body = \"<h1>{domain} — Laravel Rust Ready</h1>\";\n\
                         let resp = format!(\"HTTP/1.1 200 OK\\r\\nContent-Type: text/html\\r\\nContent-Length: {{}}\\r\\n\\r\\n{{}}\", body.len(), body);\n\
                         let _ = s.write_all(resp.as_bytes());\n\
                     }}\n\
                 }}\n",
                domain = domain
            );
            let _ = std::fs::write(target_dir.join("src").join("main.rs"), main_rs);
            Ok("Laravel Rust starter initialized via Cargo".to_string())
        }
        3 => {
            // CodeIgniter 4: prefer composer if available, otherwise download official appstarter ZIP.
            if let Some(composer) = find_on_path("composer.bat").or_else(|| find_on_path("composer")) {
                let mut cmd = Command::new(composer);
                cmd.args(["create-project", "codeigniter4/appstarter"])
                    .arg(target_dir)
                    .stdin(Stdio::null());
                if let Some(p) = proxy {
                    cmd.env("HTTP_PROXY", p).env("HTTPS_PROXY", p);
                }
                #[cfg(windows)]
                cmd.creation_flags(CREATE_NO_WINDOW);
                if let Ok(out) = cmd.output() {
                    if out.status.success() {
                        return Ok("CodeIgniter 4 scaffolded via Composer".to_string());
                    }
                }
            }
            download_and_extract_starter_zip(
                "codeigniter4",
                "https://github.com/codeigniter4/appstarter/archive/refs/heads/develop.zip",
                target_dir,
                proxy,
            )?;
            Ok("CodeIgniter 4 starter extracted (run `composer install` to fetch vendor)".to_string())
        }
        _ => Ok("Empty site directory ready".to_string()),
    }
}

fn download_and_extract_starter_zip(
    slug: &str,
    url: &str,
    target_dir: &Path,
    proxy: Option<&str>,
) -> Result<(), String> {
    let _ = std::fs::create_dir_all(target_dir);
    let tmp_zip = std::env::temp_dir().join(format!("rustenv-fw-{}.zip", slug));
    let tmp_dir = std::env::temp_dir().join(format!("rustenv-fw-{}-ext", slug));
    let _ = std::fs::remove_file(&tmp_zip);
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let _ = std::fs::create_dir_all(&tmp_dir);
    download_file_curl(url, &tmp_zip, proxy)?;
    let ps = format!(
        "$ProgressPreference='SilentlyContinue'; \
         Unblock-File -Path '{zip}' -ErrorAction SilentlyContinue; \
         Expand-Archive -Path '{zip}' -DestinationPath '{ext}' -Force; \
         $top = Get-ChildItem -Path '{ext}' -Directory | Select-Object -First 1; \
         $srcDir = if ($top) {{ $top.FullName }} else {{ '{ext}' }}; \
         Get-ChildItem -Path $srcDir -Force | ForEach-Object {{ Copy-Item -Path $_.FullName -Destination '{dst}' -Recurse -Force }}; \
         Remove-Item -Force '{zip}' -ErrorAction SilentlyContinue; \
         Remove-Item -Recurse -Force '{ext}' -ErrorAction SilentlyContinue",
        zip = tmp_zip.display().to_string().replace('\'', "''"),
        ext = tmp_dir.display().to_string().replace('\'', "''"),
        dst = target_dir.display().to_string().replace('\'', "''"),
    );
    run_ps(&ps)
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
