use eframe::egui::Color32;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// ---------------------------------------------------------------------------
// Base directory (exe-relative, never CWD-dependent — DL-04)
// ---------------------------------------------------------------------------

pub fn app_base_dir() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));

    // When running from `target/debug` or `target/release` inside a Cargo
    // workspace, always resolve to the workspace root where `binary/` lives.
    let mut probe = exe_dir.as_path();
    for _ in 0..3 {
        if let Some(parent) = probe.parent() {
            if parent.join("Cargo.toml").is_file()
                && (parent.join("binary").is_dir() || parent.join("data").is_dir())
            {
                return parent.to_path_buf();
            }
            probe = parent;
        }
    }
    exe_dir
}

/// Root folder for all managed service binaries, configs, vhosts, certs, and logs (`<root>/binary`).
pub fn binary_dir() -> PathBuf {
    app_base_dir().join("binary")
}

/// Root folder for database/cache/search service data directories (`<root>/database`).
pub fn database_dir() -> PathBuf {
    app_base_dir().join("database")
}

/// Per-service database/storage data folder (`<root>/database/<svc_id>-data`, e.g. `database/mysql-data`).
pub fn service_data_dir(svc_id: &str) -> PathBuf {
    database_dir().join(format!("{}-data", svc_id))
}

/// Root folder for third-party bundled desktop apps (`<root>/apps`, e.g. `apps/rustminer/bin`).
pub fn apps_dir() -> PathBuf {
    app_base_dir().join("apps")
}

static MODELS_DIR_OVERRIDES: OnceLock<RwLock<HashMap<String, PathBuf>>> = OnceLock::new();

/// Default per-provider AI models folder (`<root>/models/<provider>`).
pub fn default_models_dir_path(provider: &str) -> PathBuf {
    app_base_dir().join("models").join(provider)
}

/// Set the active runtime AI models directory for a provider (`"ollama"` or `"llamacpp"`).
/// All services, model scanners, downloaders, and config writers immediately read this path.
pub fn set_models_dir_override(provider: &str, path: impl AsRef<Path>) {
    let trimmed = path.as_ref().to_string_lossy().trim().to_string();
    let map = MODELS_DIR_OVERRIDES.get_or_init(|| RwLock::new(HashMap::new()));
    if let Ok(mut guard) = map.write() {
        if trimmed.is_empty() {
            guard.remove(provider);
        } else {
            guard.insert(provider.to_string(), PathBuf::from(trimmed));
        }
    }
}

/// Per-provider AI models folder (`<root>/models/<provider>`, or custom user-configured path).
pub fn models_dir(provider: &str) -> PathBuf {
    if let Some(map) = MODELS_DIR_OVERRIDES.get() {
        if let Ok(guard) = map.read() {
            if let Some(custom) = guard.get(provider) {
                if !custom.as_os_str().is_empty() {
                    return custom.clone();
                }
            }
        }
    }
    default_models_dir_path(provider)
}

/// Update `models_dir` / `OLLAMA_MODELS` (and `-m` for llama.cpp) inside an AI service `.conf` text.
pub fn update_ai_conf_models_dir(svc_id: &str, current_conf: &str, new_dir: &str) -> String {
    let clean_dir = new_dir.trim();
    if svc_id == "ollama" {
        let mut lines: Vec<String> = Vec::new();
        let mut updated = false;
        for line in current_conf.lines() {
            let trimmed = line.trim();
            let low = trimmed.to_ascii_lowercase();
            if low.starts_with("ollama_models") && trimmed.contains('=') {
                lines.push(format!("OLLAMA_MODELS = {}", clean_dir));
                updated = true;
            } else {
                lines.push(line.to_string());
            }
        }
        if !updated {
            lines.push(format!("OLLAMA_MODELS = {}", clean_dir));
        }
        let mut out = lines.join("\n");
        if !out.ends_with('\n') {
            out.push('\n');
        }
        return out;
    }

    if svc_id == "llamacpp" {
        let mut lines: Vec<String> = Vec::new();
        let mut updated_dir = false;
        let mut updated_m = false;
        for line in current_conf.lines() {
            let trimmed = line.trim();
            let low = trimmed.to_ascii_lowercase();
            if low.starts_with("models_dir") && trimmed.contains('=') {
                lines.push(format!("models_dir = {}", clean_dir));
                updated_dir = true;
            } else if let Some(rest) = trimmed.strip_prefix("-m ") {
                let old_val = rest.trim().trim_matches('"');
                let fname = Path::new(old_val)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .filter(|n| !n.is_empty())
                    .unwrap_or("qwen2.5-0.5b-instruct-q4_k_m.gguf");
                let joined = PathBuf::from(clean_dir).join(fname);
                lines.push(format!("-m {}", joined.display()));
                updated_m = true;
            } else {
                lines.push(line.to_string());
            }
        }
        if !updated_dir {
            let insert_at = lines
                .iter()
                .position(|l| !l.trim().is_empty() && !l.trim().starts_with('#'))
                .unwrap_or(lines.len());
            lines.insert(insert_at, format!("models_dir = {}", clean_dir));
        }
        if !updated_m {
            let joined = PathBuf::from(clean_dir).join("qwen2.5-0.5b-instruct-q4_k_m.gguf");
            lines.push(format!("-m {}", joined.display()));
        }
        let mut out = lines.join("\n");
        if !out.ends_with('\n') {
            out.push('\n');
        }
        return out;
    }

    current_conf.to_string()
}

/// Extract `models_dir` / `OLLAMA_MODELS` from an AI service `.conf` text if present.
pub fn parse_ai_conf_models_dir(svc_id: &str, conf: &str) -> Option<String> {
    for line in conf.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().trim_matches('"').trim_matches('\'').trim();
            if val.is_empty() {
                continue;
            }
            if svc_id == "ollama" && (key == "ollama_models" || key == "models_dir") {
                return Some(val.to_string());
            }
            if svc_id == "llamacpp" && key == "models_dir" {
                return Some(val.to_string());
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Palette
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct Pal {
    pub bg: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub card2: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub danger: Color32,
}

impl Pal {
    /// Tailwind CSS Slate + Indigo + Emerald + Amber + Rose dark palette.
    pub const fn dark() -> Self {
        Self {
            bg: Color32::from_rgb(0x02, 0x06, 0x17),          // slate-950
            panel: Color32::from_rgb(0x0f, 0x17, 0x2a),       // slate-900
            card: Color32::from_rgb(0x1e, 0x29, 0x3b),        // slate-800
            card2: Color32::from_rgb(0x28, 0x35, 0x48),       // slate-750
            border: Color32::from_rgb(0x33, 0x41, 0x55),      // slate-700
            text: Color32::from_rgb(0xf8, 0xfa, 0xfc),        // slate-50
            muted: Color32::from_rgb(0x94, 0xa3, 0xb8),       // slate-400
            accent: Color32::from_rgb(0x63, 0x66, 0xf1),      // indigo-500
            accent_soft: Color32::from_rgb(0x1e, 0x1b, 0x4b), // indigo-950
            ok: Color32::from_rgb(0x10, 0xb9, 0x81),          // emerald-500
            warn: Color32::from_rgb(0xf5, 0x9e, 0x0b),        // amber-500
            danger: Color32::from_rgb(0xf4, 0x3f, 0x5e),      // rose-500
        }
    }

    /// Tailwind CSS Slate + Indigo light palette.
    pub const fn light() -> Self {
        Self {
            bg: Color32::from_rgb(0xf8, 0xfa, 0xfc),          // slate-50
            panel: Color32::from_rgb(0xff, 0xff, 0xff),       // white
            card: Color32::from_rgb(0xff, 0xff, 0xff),        // white
            card2: Color32::from_rgb(0xf1, 0xf5, 0xf9),       // slate-100
            border: Color32::from_rgb(0xe2, 0xe8, 0xf0),      // slate-200
            text: Color32::from_rgb(0x0f, 0x17, 0x2a),        // slate-900
            muted: Color32::from_rgb(0x64, 0x74, 0x8b),       // slate-500
            accent: Color32::from_rgb(0x4f, 0x46, 0xe5),      // indigo-600
            accent_soft: Color32::from_rgb(0xe0, 0xe7, 0xff), // indigo-100
            ok: Color32::from_rgb(0x05, 0x96, 0x69),          // emerald-600
            warn: Color32::from_rgb(0xd9, 0x77, 0x06),        // amber-600
            danger: Color32::from_rgb(0xe1, 0x1d, 0x48),      // rose-600
        }
    }
}

// ---------------------------------------------------------------------------
// Service groups (the sidebar categories)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Web,
    Db,
    Lang,
    Cache,
    Search,
    Dns,
    Ftp,
    Mail,
    Storage,
    Tunnel,
    Governance,
    Container,
    AiCode,
    Ai,
    Other,
}

impl Group {
    pub const ALL: [Group; 15] = [
        Group::Web,
        Group::Db,
        Group::Lang,
        Group::Cache,
        Group::Search,
        Group::Dns,
        Group::Ftp,
        Group::Mail,
        Group::Storage,
        Group::Tunnel,
        Group::Governance,
        Group::Container,
        Group::AiCode,
        Group::Ai,
        Group::Other,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Group::Web => "Web Server",
            Group::Db => "Database Server",
            Group::Lang => "Language & Runtime",
            Group::Cache => "Cache & Message Queue",
            Group::Search => "Search Engine",
            Group::Dns => "DNS Server",
            Group::Ftp => "FTP Server",
            Group::Mail => "Email Server",
            Group::Storage => "Object Storage",
            Group::Tunnel => "Network Tunnel",
            Group::Governance => "Service Governance",
            Group::Container => "Container Runtime",
            Group::AiCode => "AI Coding",
            Group::Ai => "AI",
            Group::Other => "Other",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Group::Web => 0,
            Group::Db => 1,
            Group::Lang => 2,
            Group::Cache => 3,
            Group::Search => 4,
            Group::Dns => 5,
            Group::Ftp => 6,
            Group::Mail => 7,
            Group::Storage => 8,
            Group::Tunnel => 9,
            Group::Governance => 10,
            Group::Container => 11,
            Group::AiCode => 12,
            Group::Ai => 13,
            Group::Other => 14,
        }
    }
}

// ---------------------------------------------------------------------------
// Services
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SvcState {
    Stopped,
    Starting,
    Running,
    Stopping,
}

impl SvcState {
    pub fn label(self) -> &'static str {
        match self {
            SvcState::Stopped => "Stopped",
            SvcState::Starting => "Starting",
            SvcState::Running => "Running",
            SvcState::Stopping => "Stopping",
        }
    }
    pub fn busy(self) -> bool {
        matches!(self, SvcState::Starting | SvcState::Stopping)
    }
}

#[derive(Clone)]
pub struct Version {
    pub label: String,
    pub installed: bool,
}

#[derive(Clone)]
pub struct Service {
    pub id: String,
    pub name: String,
    pub group: Group,
    #[allow(dead_code)]
    pub glyph: String,
    pub accent: Color32,
    pub port: u16,
    /// Actual executable file name for this service on the current OS (BL-03).
    pub exe: String,
    pub versions: Vec<Version>,
    pub current: usize,
    pub state: SvcState,
    /// True when the user asked to restart this service; once it reaches
    /// Stopped, tick() will automatically start it again (BL-09).
    pub restart_pending: bool,
    pub since: f64,
    pub pid: u32,
    pub log: Vec<String>,
    pub config: String,
    pub cfg_path: String,
    pub log_path: String,
    pub bin_path: String,
    pub desc: String,
    pub models: Vec<Model>,
    pub link: SvcLink,
}

/// A model entry for an AI service.
#[derive(Clone)]
pub struct Model {
    pub name: String,
    pub size: String,
    pub quant: String,
    pub note: String,
    pub installed: bool,
    pub progress: f32,
    pub pulling: bool,
}

/// Some rows in the "Other" group are pages of the panel, not processes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SvcLink {
    Detail,
    Chat,
}

impl Model {
    pub fn pct(&self) -> u32 {
        (self.progress.clamp(0.0, 1.0) * 100.0).round() as u32
    }
}

fn mdl(name: &str, size: &str, quant: &str, note: &str) -> Model {
    Model {
        name: name.to_string(),
        size: size.to_string(),
        quant: quant.to_string(),
        note: note.to_string(),
        installed: false,
        progress: 0.0,
        pulling: false,
    }
}

fn models_for(id: &str) -> Vec<Model> {
    match id {
        "ollama" => vec![
            mdl("llama3.2:3b", "2.0 GB", "Q4_K_M", "small general model, quick on a laptop"),
            mdl("qwen2.5:7b", "4.7 GB", "Q4_K_M", "solid multilingual chat"),
            mdl("mistral:7b", "4.1 GB", "Q4_0", "fast, good for short answers"),
            mdl("gemma2:9b", "5.4 GB", "Q4_0", "larger, slower, better at reasoning"),
            mdl("deepseek-r1:7b", "4.7 GB", "Q4_K_M", "shows its reasoning steps"),
            mdl("nomic-embed-text", "274 MB", "F16", "embeddings for search and retrieval"),
        ],
        "llamacpp" => vec![
            mdl("qwen2.5-0.5b-instruct-q4_k_m.gguf", "468 MB", "Q4_K_M", "0.5B multilingual (ID/EN), runs smoothly in 4 GB RAM"),
            mdl("Llama-3.2-3B-Instruct-Q4_K_M.gguf", "2.0 GB", "Q4_K_M", "3B instruct, fits in 8 GB of RAM"),
            mdl("Qwen2.5-7B-Instruct-Q4_K_M.gguf", "4.7 GB", "Q4_K_M", "7B instruct, strong multilingual"),
            mdl("Mistral-7B-Instruct-v0.3-Q4_K_M.gguf", "4.4 GB", "Q4_K_M", "7B instruct, steady quality"),
            mdl("Phi-3.5-mini-instruct-Q4_K_M.gguf", "2.4 GB", "Q4_K_M", "3.8B, very fast on CPU"),
            mdl("nomic-embed-text-v1.5-Q8_0.gguf", "146 MB", "Q8_0", "embeddings only"),
        ],
        _ => Vec::new(),
    }
}

fn link_for(id: &str) -> SvcLink {
    match id {
        "aichat" => SvcLink::Chat,
        _ => SvcLink::Detail,
    }
}

impl Service {
    pub fn version(&self) -> &str {
        self.versions
            .get(self.current)
            .map(|v| v.label.as_str())
            .unwrap_or("-")
    }
    pub fn port_label(&self) -> String {
        if self.port == 0 {
            "no port".to_string()
        } else {
            self.port.to_string()
        }
    }

    pub fn gui_url(&self) -> Option<String> {
        let path = match self.id.as_str() {
            "n8n" | "openclaw" | "llamacpp" => "/",
            _ => return None,
        };
        if self.port == 0 {
            return None;
        }
        Some(format!("http://127.0.0.1:{}{}", self.port, path))
    }
}

fn vlist(list: &[&str]) -> Vec<Version> {
    list.iter()
        .map(|l| Version {
            label: (*l).to_string(),
            installed: false,
        })
        .collect()
}

fn os_exe(win_name: &str, unix_name: &str) -> String {
    if cfg!(windows) {
        win_name.to_string()
    } else {
        unix_name.to_string()
    }
}

struct SvcDef<'a> {
    id: &'a str,
    name: &'a str,
    group: Group,
    glyph: &'a str,
    accent: (u8, u8, u8),
    port: u16,
    win_exe: &'a str,
    unix_exe: &'a str,
    vers: &'a [&'a str],
    current: usize,
    desc: &'a str,
}

fn svc(d: SvcDef<'_>) -> Service {
    let bin_root = binary_dir();
    let cfg_path = if d.id == "nginx" {
        bin_root
            .join("nginx")
            .join("common")
            .join("conf")
            .join("nginx.conf")
    } else {
        bin_root.join(d.id).join(format!("{}.conf", d.id))
    };
    let log_path = bin_root
        .join(d.id)
        .join("logs")
        .join(format!("{}.log", d.id));
    let exe = os_exe(d.win_exe, d.unix_exe);
    let bin_path = bin_root.join(d.id).join("bin").join(&exe);
    let mut s = Service {
        id: d.id.to_string(),
        name: d.name.to_string(),
        group: d.group,
        glyph: d.glyph.to_string(),
        accent: Color32::from_rgb(d.accent.0, d.accent.1, d.accent.2),
        port: d.port,
        exe,
        versions: vlist(d.vers),
        current: d.current,
        state: SvcState::Stopped,
        restart_pending: false,
        since: 0.0,
        pid: 0,
        log: Vec::new(),
        config: String::new(),
        cfg_path: cfg_path.display().to_string(),
        log_path: log_path.display().to_string(),
        bin_path: bin_path.display().to_string(),
        desc: d.desc.to_string(),
        models: models_for(d.id),
        link: link_for(d.id),
    };
    s.config = if matches!(d.id, "ollama" | "llamacpp") {
        std::fs::read_to_string(&s.cfg_path)
            .ok()
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| default_config(&s))
    } else {
        default_config(&s)
    };
    s
}

pub fn default_config(s: &Service) -> String {
    match s.id.as_str() {
        "mysql" => format!(
            "[mysqld]\n# Only allow connections from localhost\nbind-address = 127.0.0.1\nsql-mode = NO_ENGINE_SUBSTITUTION\nport = {}\nsocket = mysql.sock\ndatadir = ./data-{}\n\n[client]\nport = {}\n",
            s.port,
            s.version(),
            s.port
        ),
        "mariadb" => format!(
            "[mysqld]\nbind-address = 127.0.0.1\nport = {}\ndatadir = ./data-{}\n\n[client]\nport = {}\n",
            s.port,
            s.version(),
            s.port
        ),
        "nginx" => format!(
            "worker_processes auto;\npid logs/nginx.pid;\nerror_log logs/error.log;\n\nevents {{\n    worker_connections 1024;\n}}\n\nhttp {{\n    include mime.types;\n    default_type application/octet-stream;\n    sendfile on;\n    keepalive_timeout 65;\n    include vhost/*.conf;\n    server {{\n        listen {};\n        server_name localhost;\n        root html;\n        index index.html index.php;\n    }}\n}}\n",
            s.port
        ),
        "redis" => format!(
            "bind 127.0.0.1\nprotected-mode yes\nport {}\ntimeout 0\ntcp-keepalive 300\nappendonly no\nsave 3600 1 300 100 60 10000\n",
            s.port
        ),
        "postgresql" => format!(
            "listen_addresses = '127.0.0.1'\nport = {}\nmax_connections = 100\nshared_buffers = 128MB\n",
            s.port
        ),
        "php" => format!(
            "; PHP CGI / FastCGI configuration\n; On Windows php-cgi.exe binds to 127.0.0.1:{}\nlisten = 127.0.0.1:{}\ncgi.fix_pathinfo = 1\n",
            s.port, s.port
        ),
        "mongodb" => format!(
            "storage:\n  dbPath: ./data/db\nnet:\n  bindIp: 127.0.0.1\n  port: {}\n",
            s.port
        ),
        "llamacpp" => {
            let mdir = models_dir("llamacpp");
            let model_file = mdir.join("qwen2.5-0.5b-instruct-q4_k_m.gguf");
            format!(
                "# llama-server flags, one per line\n# Models directory (managed by RustEnv)\nmodels_dir = {}\n-m {}\n--host 127.0.0.1\n--port {}\n-c 2048\n--threads 4\n-ngl 0\n",
                mdir.display(),
                model_file.display(),
                s.port
            )
        }
        "ollama" => {
            let mdir = models_dir("ollama");
            format!(
                "# Ollama configuration\n# Models directory (managed by RustEnv)\nOLLAMA_MODELS = {}\nOLLAMA_HOST = 127.0.0.1:{}\nport = {}\n",
                mdir.display(),
                s.port,
                s.port
            )
        }
        _ => format!(
            "# {} {} configuration\n# generated by RustEnv\nport = {}\n",
            s.name,
            s.version(),
            s.port
        ),
    }
}

pub fn default_services() -> Vec<Service> {
    vec![
        svc(SvcDef {
            id: "nginx", name: "Nginx", group: Group::Web, glyph: "N",
            accent: (0x39, 0xd3, 0x8a), port: 80, win_exe: "nginx.exe", unix_exe: "nginx",
            vers: &["1.27.3", "1.26.2", "1.25.5", "1.24.0"], current: 0,
            desc: "High performance HTTP and reverse proxy server. Sites are served from a vhost folder inside the nginx data directory.",
        }),
        svc(SvcDef {
            id: "apache", name: "Apache", group: Group::Web, glyph: "A",
            accent: (0xd9, 0x5a, 0x4a), port: 8081, win_exe: "httpd.exe", unix_exe: "httpd",
            vers: &["2.4.62", "2.4.59", "2.4.58"], current: 0,
            desc: "The Apache HTTP server. Virtual hosts are written per site, listening on port 8081 by default to avoid clashing with Nginx.",
        }),
        svc(SvcDef {
            id: "caddy", name: "Caddy", group: Group::Web, glyph: "C",
            accent: (0x4a, 0x8d, 0xd9), port: 8082, win_exe: "caddy.exe", unix_exe: "caddy",
            vers: &["2.8.4", "2.7.6"], current: 0,
            desc: "Web server with automatic HTTPS. One configuration file per site under the vhost folder.",
        }),
        svc(SvcDef {
            id: "frankenphp", name: "FrankenPHP", group: Group::Web, glyph: "F",
            accent: (0x8b, 0x6b, 0xd9), port: 8083, win_exe: "frankenphp.exe", unix_exe: "frankenphp",
            vers: &["1.2.5"], current: 0,
            desc: "PHP application server built on Caddy, runs workers next to the web server.",
        }),
        svc(SvcDef {
            id: "php", name: "PHP", group: Group::Lang, glyph: "P",
            accent: (0x77, 0x74, 0xb4), port: 9001, win_exe: "php-cgi.exe", unix_exe: "php-fpm",
            vers: &["8.4.0", "8.3.14", "8.2.27", "8.1.31", "7.4.33"], current: 0,
            desc: "PHP runtime (php-cgi on Windows, php-fpm on Unix) on port 9001 so it never clashes with MinIO on 9000.",
        }),
        svc(SvcDef {
            id: "node", name: "Node.js", group: Group::Lang, glyph: "Js",
            accent: (0x6f, 0xa8, 0x4f), port: 0, win_exe: "node.exe", unix_exe: "node",
            vers: &["22.12.0", "20.18.1", "18.20.5"], current: 0,
            desc: "JavaScript runtime, one folder per major version with its own global packages.",
        }),
        svc(SvcDef {
            id: "python", name: "Python", group: Group::Lang, glyph: "Py",
            accent: (0x4b, 0x7c, 0xc4), port: 0, win_exe: "python.exe", unix_exe: "python3",
            vers: &["3.12.8", "3.11.11", "3.10.16"], current: 0,
            desc: "Python runtime with pip, one virtual environment per version.",
        }),
        svc(SvcDef {
            id: "golang", name: "Go", group: Group::Lang, glyph: "Go",
            accent: (0x3f, 0xb6, 0xd8), port: 0, win_exe: "go.exe", unix_exe: "go",
            vers: &["1.23.4", "1.22.10"], current: 0,
            desc: "Go toolchain. Module cache and GOPATH live inside this folder.",
        }),
        svc(SvcDef {
            id: "java", name: "Java", group: Group::Lang, glyph: "Jv",
            accent: (0xe0, 0x6b, 0x3c), port: 0, win_exe: "java.exe", unix_exe: "java",
            vers: &["21.0.5", "17.0.13", "8.0.442"], current: 0,
            desc: "JDK with JAVA_HOME switching. Maven and Gradle use the version picked here.",
        }),
        svc(SvcDef {
            id: "rust", name: "Rust", group: Group::Lang, glyph: "Rs",
            accent: (0xd8, 0x6a, 0x2a), port: 0, win_exe: "cargo.exe", unix_exe: "cargo",
            vers: &["1.83.0", "1.82.0"], current: 0,
            desc: "Rust toolchain with cargo and rustup, kept per version.",
        }),
        svc(SvcDef {
            id: "ruby", name: "Ruby", group: Group::Lang, glyph: "Rb",
            accent: (0xc9, 0x3a, 0x3a), port: 0, win_exe: "ruby.exe", unix_exe: "ruby",
            vers: &["3.3.6", "3.2.6"], current: 0,
            desc: "Ruby runtime with gem, installed through the platform package manager on some systems.",
        }),
        svc(SvcDef {
            id: "deno", name: "Deno", group: Group::Lang, glyph: "De",
            accent: (0x44, 0x5a, 0x6b), port: 0, win_exe: "deno.exe", unix_exe: "deno",
            vers: &["2.1.4"], current: 0,
            desc: "Deno runtime for TypeScript and JavaScript.",
        }),
        svc(SvcDef {
            id: "bun", name: "Bun", group: Group::Lang, glyph: "Bn",
            accent: (0xe8, 0xc5, 0x8a), port: 0, win_exe: "bun.exe", unix_exe: "bun",
            vers: &["1.1.42"], current: 0,
            desc: "Fast JavaScript runtime and package manager.",
        }),
        svc(SvcDef {
            id: "dotnet", name: ".NET", group: Group::Lang, glyph: "Nt",
            accent: (0x5c, 0x2d, 0x91), port: 0, win_exe: "dotnet.exe", unix_exe: "dotnet",
            vers: &["9.0.0", "8.0.11"], current: 0,
            desc: ".NET SDK and runtime, one side by side folder per major version.",
        }),
        svc(SvcDef {
            id: "flutter", name: "Flutter", group: Group::Lang, glyph: "Fl",
            accent: (0x3d, 0x8d, 0xdd), port: 8181, win_exe: "flutter.bat", unix_exe: "flutter",
            vers: &["3.29.3", "3.27.4"], current: 0,
            desc: "Flutter SDK with the Dart toolchain. One folder per release channel, and the panel probes port 8181 where the debug service and DevTools answer.",
        }),
        svc(SvcDef {
            id: "gradle", name: "Gradle", group: Group::Lang, glyph: "Gr",
            accent: (0x35, 0xa3, 0xb5), port: 0, win_exe: "gradle.bat", unix_exe: "gradle",
            vers: &["8.12", "8.10.2"], current: 0,
            desc: "Build tool for JVM projects. It runs as a command and opens no port of its own, and it uses the Java version picked above.",
        }),
        svc(SvcDef {
            id: "mysql", name: "MySQL", group: Group::Db, glyph: "My",
            accent: (0x00, 0x75, 0x8f), port: 3306, win_exe: "mysqld.exe", unix_exe: "mysqld",
            vers: &["9.1.0", "8.4.3", "8.0.40", "5.7.44"], current: 0,
            desc: "The first start creates the data folder and sets the root password. Only local connections are allowed.",
        }),
        svc(SvcDef {
            id: "mariadb", name: "MariaDB", group: Group::Db, glyph: "Ma",
            accent: (0xb5, 0x4a, 0x5d), port: 3307, win_exe: "mariadbd.exe", unix_exe: "mariadbd",
            vers: &["11.4.4", "10.11.10"], current: 0,
            desc: "MariaDB server, configured the same way as MySQL with its own port so both can run.",
        }),
        svc(SvcDef {
            id: "postgresql", name: "PostgreSQL", group: Group::Db, glyph: "Pg",
            accent: (0x33, 0x66, 0x91), port: 5432, win_exe: "postgres.exe", unix_exe: "postgres",
            vers: &["17.2", "16.6", "15.10"], current: 0,
            desc: "PostgreSQL server with a local socket, listening on loopback only.",
        }),
        svc(SvcDef {
            id: "mongodb", name: "MongoDB", group: Group::Db, glyph: "Mg",
            accent: (0x4f, 0xaa, 0x48), port: 27017, win_exe: "mongod.exe", unix_exe: "mongod",
            vers: &["8.0.4", "7.0.16"], current: 0,
            desc: "Document database, data folder inside its own version folder.",
        }),
        svc(SvcDef {
            id: "clickhouse", name: "ClickHouse", group: Group::Db, glyph: "Ch",
            accent: (0xf2, 0xc3, 0x1a), port: 8123, win_exe: "clickhouse-server.exe", unix_exe: "clickhouse-server",
            vers: &["24.11.1"], current: 0,
            desc: "Column store for analytics, HTTP interface on port 8123.",
        }),
        svc(SvcDef {
            id: "redis", name: "Redis", group: Group::Cache, glyph: "Rd",
            accent: (0xd8, 0x3a, 0x3a), port: 6379, win_exe: "redis-server.exe", unix_exe: "redis-server",
            vers: &["7.4.1", "7.2.6", "6.2.16"], current: 0,
            desc: "In memory cache bound to loopback. Snapshots are written next to the configuration file.",
        }),
        svc(SvcDef {
            id: "memcached", name: "Memcached", group: Group::Cache, glyph: "Mc",
            accent: (0x5a, 0x8f, 0x8f), port: 11211, win_exe: "memcached.exe", unix_exe: "memcached",
            vers: &["1.6.32"], current: 0,
            desc: "Simple in memory key value store for temporary data.",
        }),
        svc(SvcDef {
            id: "rabbitmq", name: "RabbitMQ", group: Group::Cache, glyph: "Rq",
            accent: (0xf6, 0x7a, 0x1e), port: 5672, win_exe: "rabbitmq-server.bat", unix_exe: "rabbitmq-server",
            vers: &["3.13.7"], current: 0,
            desc: "Message broker with the management plugin on port 15672.",
        }),
        svc(SvcDef {
            id: "elasticsearch", name: "Elasticsearch", group: Group::Search, glyph: "Es",
            accent: (0xf2, 0xb3, 0x1a), port: 9200, win_exe: "elasticsearch.bat", unix_exe: "elasticsearch",
            vers: &["8.16.1"], current: 0,
            desc: "Search engine and analytics store. Needs a JVM and a large heap.",
        }),
        svc(SvcDef {
            id: "meilisearch", name: "MeiliSearch", group: Group::Search, glyph: "Me",
            accent: (0x5c, 0x3d, 0xd9), port: 7700, win_exe: "meilisearch.exe", unix_exe: "meilisearch",
            vers: &["1.12.0"], current: 0,
            desc: "Lightweight full text search engine with an HTTP API.",
        }),
        svc(SvcDef {
            id: "typesense", name: "Typesense", group: Group::Search, glyph: "Ty",
            accent: (0x2b, 0x8c, 0x9c), port: 8108, win_exe: "typesense-server.cmd", unix_exe: "typesense-server",
            vers: &["27.1"], current: 0,
            desc: "Typo tolerant search engine, single binary.",
        }),
        svc(SvcDef {
            id: "zincsearch", name: "ZincSearch", group: Group::Search, glyph: "Zn",
            accent: (0x4a, 0x6c, 0xd9), port: 4080, win_exe: "zincsearch.exe", unix_exe: "zincsearch",
            vers: &["0.4.10"], current: 0,
            desc: "Search engine that keeps its index in a folder.",
        }),
        svc(SvcDef {
            id: "dns", name: "DNS Server", group: Group::Dns, glyph: "Dn",
            accent: (0x8a, 0x8a, 0xd9), port: 53, win_exe: "dns.exe", unix_exe: "dns",
            vers: &["1.0.4"], current: 0,
            desc: "Local DNS answers for the sites added here, so *.test names resolve to loopback.",
        }),
        svc(SvcDef {
            id: "ftpsrv", name: "FTP Server", group: Group::Ftp, glyph: "Ft",
            accent: (0x6b, 0x8a, 0x9c), port: 21, win_exe: "ftpsrv.exe", unix_exe: "ftpsrv",
            vers: &["1.0.0"], current: 0,
            desc: "FTP server with one account per site folder.",
        }),
        svc(SvcDef {
            id: "mailpit", name: "MailPit", group: Group::Mail, glyph: "Mp",
            accent: (0x8a, 0x6b, 0xd9), port: 1025, win_exe: "mailpit.exe", unix_exe: "mailpit",
            vers: &["1.21.7"], current: 0,
            desc: "Catches outgoing mail while developing. Web interface on port 8025.",
        }),
        svc(SvcDef {
            id: "minio", name: "MinIO", group: Group::Storage, glyph: "Mo",
            accent: (0xc4, 0x3d, 0x5d), port: 9000, win_exe: "minio.exe", unix_exe: "minio",
            vers: &["2024.12.18"], current: 0,
            desc: "S3 compatible object storage with a console on port 9001.",
        }),
        svc(SvcDef {
            id: "cloudflared", name: "Cloudflared", group: Group::Tunnel, glyph: "Cf",
            accent: (0xf6, 0x8a, 0x1e), port: 0, win_exe: "cloudflared.exe", unix_exe: "cloudflared",
            vers: &["2024.12.2"], current: 0,
            desc: "Tunnel that publishes a local site on a public hostname.",
        }),
        svc(SvcDef {
            id: "consul", name: "Consul", group: Group::Governance, glyph: "Co",
            accent: (0xd9, 0x5a, 0xa0), port: 8500, win_exe: "consul.exe", unix_exe: "consul",
            vers: &["1.20.1"], current: 0,
            desc: "Service registry and health checking with a web interface on the same port.",
        }),
        svc(SvcDef {
            id: "podman", name: "Podman", group: Group::Container, glyph: "Po",
            accent: (0x8a, 0x3d, 0xd9), port: 0, win_exe: "podman.exe", unix_exe: "podman",
            vers: &["5.3.1"], current: 0,
            desc: "Rootless containers, the machine you already have.",
        }),
        svc(SvcDef {
            id: "claudecode", name: "Claude Code", group: Group::AiCode, glyph: "Cc",
            accent: (0xd9, 0x7a, 0x3d), port: 0, win_exe: "claude.exe", unix_exe: "claude",
            vers: &["0.9.2"], current: 0,
            desc: "A coding assistant command line tool managed from the same panel.",
        }),
        svc(SvcDef {
            id: "copilotcli", name: "GitHub Copilot CLI", group: Group::AiCode, glyph: "Gh",
            accent: (0x6e, 0x7b, 0xf0), port: 0, win_exe: "copilot.exe", unix_exe: "copilot",
            vers: &["0.0.21", "0.0.18"], current: 0,
            desc: "Copilot in the terminal: ask for a command, explain an error, work through a task.",
        }),
        svc(SvcDef {
            id: "antigravity", name: "Antigravity CLI", group: Group::AiCode, glyph: "Ag",
            accent: (0x8f, 0x6b, 0xe8), port: 0, win_exe: "agy.cmd", unix_exe: "agy",
            vers: &["0.4.1", "0.3.9"], current: 0,
            desc: "Agent style coding assistant driven from a terminal, with a config file per project.",
        }),
        svc(SvcDef {
            id: "opencode", name: "OpenCode", group: Group::AiCode, glyph: "Oc",
            accent: (0x2f, 0xbf, 0xa8), port: 0, win_exe: "opencode.cmd", unix_exe: "opencode",
            vers: &["0.9.4", "0.9.0"], current: 0,
            desc: "Open source coding agent that can point at a local model instead of a hosted one.",
        }),
        svc(SvcDef {
            id: "codex", name: "Codex CLI", group: Group::AiCode, glyph: "Cx",
            accent: (0x3d, 0x8b, 0xf0), port: 0, win_exe: "codex.cmd", unix_exe: "codex",
            vers: &["0.2.0", "0.1.8"], current: 0,
            desc: "Command line coding agent that reads the project, edits files and runs commands.",
        }),
        svc(SvcDef {
            id: "ollama", name: "Ollama", group: Group::Ai, glyph: "Ol",
            accent: (0x4a, 0x4a, 0x5a), port: 11434, win_exe: "ollama.exe", unix_exe: "ollama",
            vers: &["0.5.4"], current: 0,
            desc: "Runs local models and answers on port 11434.",
        }),
        svc(SvcDef {
            id: "llamacpp", name: "llama.cpp", group: Group::Ai, glyph: "Lc",
            accent: (0x4c, 0x9a, 0x8a), port: 8080, win_exe: "llama-server.exe", unix_exe: "llama-server",
            vers: &["b4572", "b4400", "b4100"], current: 0,
            desc: "Local AI inference server. llama-server loads one GGUF model file and answers on port 8080 with an OpenAI compatible API, so a site or editor can talk to it offline.",
        }),
        svc(SvcDef {
            id: "n8n", name: "n8n", group: Group::Ai, glyph: "N8",
            accent: (0xea, 0x4b, 0x71), port: 5678, win_exe: "n8n.cmd", unix_exe: "n8n",
            vers: &["1.72.1", "1.70.3"], current: 0,
            desc: "Official n8n-io/n8n workflow automation server & visual Editor GUI (https://github.com/n8n-io/n8n) running on port 5678 with data in database/n8n-data.",
        }),
        svc(SvcDef {
            id: "hermes", name: "Hermes", group: Group::Ai, glyph: "He",
            accent: (0xa8, 0x7c, 0xe0), port: 0, win_exe: "hermes.exe", unix_exe: "hermes",
            vers: &["0.4.0", "0.3.2"], current: 0,
            desc: "Assistant service managed from the same panel. It is listed without a fixed port, so the panel starts and stops it but probes nothing until a port is set here.",
        }),
        svc(SvcDef {
            id: "openclaw", name: "OpenClaw", group: Group::Ai, glyph: "Cl",
            accent: (0xcf, 0x6a, 0x4a), port: 18789, win_exe: "openclaw.cmd", unix_exe: "openclaw",
            vers: &["2026.1.5", "2026.1.2"], current: 0,
            desc: "Personal AI agent that runs on your own machine and is reached through a local gateway; the panel probes port 18789, the gateway's usual address.",
        }),
        svc(SvcDef {
            id: "git", name: "Git", group: Group::Other, glyph: "Gt",
            accent: (0xf0, 0x50, 0x32), port: 0, win_exe: "git.exe", unix_exe: "git",
            vers: &["2.47.1", "2.46.0", "2.43.0"], current: 0,
            desc: "Version control the panel itself relies on. Managed here so every project uses the same build.",
        }),
        svc(SvcDef {
            id: "aichat", name: "AI Chat", group: Group::Other, glyph: "Ai",
            accent: (0x4c, 0x9a, 0x8a), port: 0, win_exe: "", unix_exe: "",
            vers: &["1.0.0"], current: 0,
            desc: "A chat window that talks to whichever local AI service is running.",
        }),
    ]
}

// ---------------------------------------------------------------------------
// Sites
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct Site {
    pub domain: String,
    pub root: String,
    pub port: u16,
    pub server: String,
    pub ssl: bool,
    pub enabled: bool,
    pub remark: String,
    pub proxy_pass: String,
}

pub fn default_sites() -> Vec<Site> {
    vec![
        Site {
            domain: "app.test".to_string(),
            root: "./www/app".to_string(),
            port: 80,
            server: "Nginx".to_string(),
            ssl: false,
            enabled: true,
            remark: "main app".to_string(),
            proxy_pass: String::new(),
        },
        Site {
            domain: "api.test".to_string(),
            root: "./www/api".to_string(),
            port: 443,
            server: "Nginx".to_string(),
            ssl: true,
            enabled: true,
            remark: "PHP 8.4".to_string(),
            proxy_pass: String::new(),
        },
    ]
}

// ---------------------------------------------------------------------------
// Cron (BL-08: standard OR dom/dow, 5/10 step, dow 7, names, local timezone)
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct CronJob {
    pub name: String,
    pub expr: String,
    pub command: String,
    pub enabled: bool,
    pub last_run_min: i64,
    pub last_error: Option<String>,
}

pub struct CronSpec {
    minute: Vec<u32>,
    hour: Vec<u32>,
    dom: Vec<u32>,
    month: Vec<u32>,
    dow: Vec<u32>,
    dom_wild: bool,
    dow_wild: bool,
}

fn parse_atom(token: &str, lo: u32, hi: u32, names: Option<&[(&str, u32)]>, allow_dow_seven: bool) -> Result<u32, String> {
    let up = token.trim().to_ascii_uppercase();
    if let Some(table) = names {
        for &(n, v) in table {
            if up == n {
                return Ok(v);
            }
        }
    }
    let mut v: u32 = up.parse().map_err(|_| format!("bad value '{token}'"))?;
    if allow_dow_seven && v == 7 {
        v = 0;
    }
    if v < lo || v > hi {
        return Err(format!("value out of range {lo}-{hi}"));
    }
    Ok(v)
}

const MONTH_NAMES: [(&str, u32); 12] = [
    ("JAN", 1), ("FEB", 2), ("MAR", 3), ("APR", 4),
    ("MAY", 5), ("JUN", 6), ("JUL", 7), ("AUG", 8),
    ("SEP", 9), ("OCT", 10), ("NOV", 11), ("DEC", 12),
];

const DOW_NAMES: [(&str, u32); 7] = [
    ("SUN", 0), ("MON", 1), ("TUE", 2), ("WED", 3),
    ("THU", 4), ("FRI", 5), ("SAT", 6),
];

fn field(
    part: &str,
    lo: u32,
    hi: u32,
    names: Option<&[(&str, u32)]>,
    allow_dow_seven: bool,
) -> Result<Vec<u32>, String> {
    let mut out: Vec<u32> = Vec::new();
    for item in part.split(',') {
        let item = item.trim();
        if item.is_empty() {
            return Err("empty field".to_string());
        }
        let (range_part, step, has_step) = match item.split_once('/') {
            Some((r, s)) => {
                let step: u32 = s.parse().map_err(|_| format!("bad step '{s}'"))?;
                if step == 0 {
                    return Err("step must be 1 or more".to_string());
                }
                (r, step, true)
            }
            None => (item, 1, false),
        };
        let (mut a, mut b) = if range_part == "*" {
            (lo, hi)
        } else if let Some((x, y)) = range_part.split_once('-') {
            (
                parse_atom(x, lo, hi, names, allow_dow_seven)?,
                parse_atom(y, lo, hi, names, allow_dow_seven)?,
            )
        } else {
            let v = parse_atom(range_part, lo, hi, names, allow_dow_seven)?;
            // Standard cron: `5/10` means `5-hi/10`, whereas `5` means `5-5`.
            if has_step {
                (v, hi)
            } else {
                (v, v)
            }
        };
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        let mut v = a;
        while v <= b {
            out.push(v);
            v += step;
        }
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

impl CronSpec {
    pub fn parse(expr: &str) -> Result<Self, String> {
        let parts: Vec<&str> = expr.split_whitespace().collect();
        if parts.len() != 5 {
            return Err("a schedule needs five fields: minute hour day month weekday".to_string());
        }
        let dom_wild = parts[2] == "*";
        let dow_wild = parts[4] == "*";
        Ok(CronSpec {
            minute: field(parts[0], 0, 59, None, false)?,
            hour: field(parts[1], 0, 23, None, false)?,
            dom: field(parts[2], 1, 31, None, false)?,
            month: field(parts[3], 1, 12, Some(&MONTH_NAMES), false)?,
            dow: field(parts[4], 0, 6, Some(&DOW_NAMES), true)?,
            dom_wild,
            dow_wild,
        })
    }

    pub fn matches(&self, minute: u32, hour: u32, dom: u32, month: u32, dow: u32) -> bool {
        if !self.minute.contains(&minute)
            || !self.hour.contains(&hour)
            || !self.month.contains(&month)
        {
            return false;
        }
        let dom_ok = self.dom.contains(&dom);
        let dow_ok = self.dow.contains(&dow);
        if !self.dom_wild && !self.dow_wild {
            dom_ok || dow_ok
        } else {
            dom_ok && dow_ok
        }
    }

    /// Next matching minute after `from` (unix minutes), searching at most one year
    /// in local time.
    pub fn next_after(&self, from: i64) -> Option<i64> {
        let limit: i64 = 366 * 24 * 60;
        let offset = local_utc_offset_secs();
        for delta in 1..=limit {
            let t = from + delta;
            let (_, month, day, hour, minute, weekday) = split_time(t * 60 + offset);
            if self.matches(minute, hour, day, month, weekday) {
                return Some(t);
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------
// Time helpers (no extra crates, local timezone on Windows)
// ---------------------------------------------------------------------------

pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(windows)]
pub fn local_utc_offset_secs() -> i64 {
    #[repr(C)]
    struct SystemTimeWin {
        w_year: u16,
        w_month: u16,
        w_day_of_week: u16,
        w_day: u16,
        w_hour: u16,
        w_minute: u16,
        w_second: u16,
        w_milliseconds: u16,
    }
    #[repr(C)]
    struct TimeZoneInfo {
        bias: i32,
        standard_name: [u16; 32],
        standard_date: SystemTimeWin,
        standard_bias: i32,
        daylight_name: [u16; 32],
        daylight_date: SystemTimeWin,
        daylight_bias: i32,
    }
    extern "system" {
        fn GetTimeZoneInformation(lp_time_zone_information: *mut TimeZoneInfo) -> u32;
    }
    let mut info: TimeZoneInfo = unsafe { std::mem::zeroed() };
    let kind = unsafe { GetTimeZoneInformation(&mut info) };
    // Windows Bias: UTC = local + bias_minutes  =>  local = UTC - bias_minutes
    let extra = match kind {
        2 => info.daylight_bias,
        1 => info.standard_bias,
        _ => 0,
    };
    -((info.bias + extra) as i64) * 60
}

#[cfg(not(windows))]
pub fn local_utc_offset_secs() -> i64 {
    0
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// (year, month, day, hour, minute, weekday 0=Sunday)
pub fn split_time(epoch: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = epoch.div_euclid(86_400);
    let secs = epoch.rem_euclid(86_400) as u32;
    let (y, m, d) = civil_from_days(days);
    let wd = ((days + 4).rem_euclid(7)) as u32;
    (y, m, d, secs / 3600, (secs % 3600) / 60, wd)
}

pub fn clock_now() -> String {
    let now = now_secs() + local_utc_offset_secs();
    let (_, _, _, h, mi, _) = split_time(now);
    let s = now.rem_euclid(60);
    format!("{:02}:{:02}:{:02}", h, mi, s)
}

pub fn stamp(minutes_epoch: i64) -> String {
    let (_, mo, d, h, mi, _) = split_time(minutes_epoch * 60 + local_utc_offset_secs());
    format!("{:02}-{:02} {:02}:{:02}", mo, d, h, mi)
}

// ---------------------------------------------------------------------------
// Port checking (single helper with configurable timeout)
// ---------------------------------------------------------------------------

pub fn port_is_open_timeout(port: u16, timeout_ms: u64) -> bool {
    use std::net::{SocketAddr, TcpStream};
    if port == 0 {
        return false;
    }
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)).is_ok()
}

pub fn port_is_open(port: u16) -> bool {
    port_is_open_timeout(port, 50)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn all_nonzero_service_ports_are_unique() {
        let mut seen: HashMap<u16, String> = HashMap::new();
        for s in default_services() {
            if s.port == 0 {
                continue;
            }
            if let Some(other) = seen.insert(s.port, s.id.clone()) {
                panic!("port {} is shared by '{}' and '{}'", s.port, other, s.id);
            }
        }
    }

    #[test]
    fn service_exe_names_match_real_programs() {
        let svcs = default_services();
        let find = |id: &str| svcs.iter().find(|s| s.id == id).unwrap().exe.clone();
        if cfg!(windows) {
            assert_eq!(find("mysql"), "mysqld.exe");
            assert_eq!(find("mariadb"), "mariadbd.exe");
            assert_eq!(find("postgresql"), "postgres.exe");
            assert_eq!(find("php"), "php-cgi.exe");
            assert_eq!(find("rust"), "cargo.exe");
            assert_eq!(find("golang"), "go.exe");
            assert_eq!(find("apache"), "httpd.exe");
            assert_eq!(find("redis"), "redis-server.exe");
            assert_eq!(find("mongodb"), "mongod.exe");
            assert_eq!(find("llamacpp"), "llama-server.exe");
        }
    }

    #[test]
    fn cron_uses_or_when_both_dom_and_dow_are_restricted() {
        let spec = CronSpec::parse("0 0 1 * 1").unwrap();
        // 1st of month on a Wednesday (dow=3) -> matches via dom
        assert!(spec.matches(0, 0, 1, 5, 3));
        // 15th of month on a Monday (dow=1) -> matches via dow
        assert!(spec.matches(0, 0, 15, 5, 1));
        // 15th on Wednesday -> does not match
        assert!(!spec.matches(0, 0, 15, 5, 3));
    }

    #[test]
    fn cron_supports_offset_step_dow_seven_and_names() {
        let step = CronSpec::parse("5/10 * * * *").unwrap();
        assert!(step.matches(5, 0, 1, 1, 0));
        assert!(step.matches(15, 0, 1, 1, 0));
        assert!(step.matches(55, 0, 1, 1, 0));
        assert!(!step.matches(0, 0, 1, 1, 0));

        let sun = CronSpec::parse("0 9 * JAN 7").unwrap();
        assert!(sun.matches(0, 9, 5, 1, 0));

        let mon = CronSpec::parse("0 9 * * MON").unwrap();
        assert!(mon.matches(0, 9, 5, 1, 1));
    }
}
