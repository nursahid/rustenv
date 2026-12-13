use eframe::egui::Color32;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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
    pub const fn dark() -> Self {
        Self {
            bg: Color32::from_rgb(0x0e, 0x0f, 0x14),
            panel: Color32::from_rgb(0x15, 0x17, 0x1e),
            card: Color32::from_rgb(0x1b, 0x1e, 0x27),
            card2: Color32::from_rgb(0x22, 0x26, 0x31),
            border: Color32::from_rgb(0x2b, 0x30, 0x3d),
            text: Color32::from_rgb(0xe9, 0xeb, 0xf1),
            muted: Color32::from_rgb(0x94, 0x9c, 0xad),
            accent: Color32::from_rgb(0x7c, 0x5c, 0xff),
            accent_soft: Color32::from_rgb(0x2b, 0x25, 0x4f),
            ok: Color32::from_rgb(0x39, 0xd3, 0x8a),
            warn: Color32::from_rgb(0xf5, 0xa5, 0x24),
            danger: Color32::from_rgb(0xf0, 0x6b, 0x6b),
        }
    }

    pub const fn light() -> Self {
        Self {
            bg: Color32::from_rgb(0xf4, 0xf5, 0xf9),
            panel: Color32::from_rgb(0xff, 0xff, 0xff),
            card: Color32::from_rgb(0xff, 0xff, 0xff),
            card2: Color32::from_rgb(0xf1, 0xf2, 0xf7),
            border: Color32::from_rgb(0xdd, 0xe0, 0xe8),
            text: Color32::from_rgb(0x1d, 0x20, 0x29),
            muted: Color32::from_rgb(0x68, 0x6f, 0x7e),
            accent: Color32::from_rgb(0x5b, 0x3d, 0xe0),
            accent_soft: Color32::from_rgb(0xe8, 0xe2, 0xff),
            ok: Color32::from_rgb(0x12, 0x9e, 0x64),
            warn: Color32::from_rgb(0xb4, 0x6f, 0x00),
            danger: Color32::from_rgb(0xcc, 0x3b, 0x3b),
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

#[derive(Clone, Copy, PartialEq, Eq)]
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
    pub glyph: String,
    pub accent: Color32,
    pub port: u16,
    pub versions: Vec<Version>,
    pub current: usize,
    pub state: SvcState,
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

/// A downloadable model file for an AI service.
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

fn mdl(name: &str, size: &str, quant: &str, note: &str, installed: bool) -> Model {
    Model {
        name: name.to_string(),
        size: size.to_string(),
        quant: quant.to_string(),
        note: note.to_string(),
        installed,
        progress: if installed { 1.0 } else { 0.0 },
        pulling: false,
    }
}

fn models_for(id: &str) -> Vec<Model> {
    match id {
        // pulled by name through the service's own registry
        "ollama" => vec![
            mdl("llama3.2:3b", "2.0 GB", "Q4_K_M", "small general model, quick on a laptop", true),
            mdl("qwen2.5:7b", "4.7 GB", "Q4_K_M", "solid multilingual chat", true),
            mdl("mistral:7b", "4.1 GB", "Q4_0", "fast, good for short answers", false),
            mdl("gemma2:9b", "5.4 GB", "Q4_0", "larger, slower, better at reasoning", false),
            mdl("deepseek-r1:7b", "4.7 GB", "Q4_K_M", "shows its reasoning steps", false),
            mdl("nomic-embed-text", "274 MB", "F16", "embeddings for search and retrieval", false),
        ],
        // loaded from a .gguf file on disk, so the row is a file name
        "llamacpp" => vec![
            mdl("Llama-3.2-3B-Instruct-Q4_K_M.gguf", "2.0 GB", "Q4_K_M", "3B instruct, fits in 8 GB of RAM", true),
            mdl("Qwen2.5-7B-Instruct-Q4_K_M.gguf", "4.7 GB", "Q4_K_M", "7B instruct, strong multilingual", false),
            mdl("Mistral-7B-Instruct-v0.3-Q4_K_M.gguf", "4.4 GB", "Q4_K_M", "7B instruct, steady quality", false),
            mdl("Phi-3.5-mini-instruct-Q4_K_M.gguf", "2.4 GB", "Q4_K_M", "3.8B, very fast on CPU", false),
            mdl("nomic-embed-text-v1.5-Q8_0.gguf", "146 MB", "Q8_0", "embeddings only", false),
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

    /// The address a running service is managed from in an ordinary browser,
    /// when it has a web page of its own. Kept here as data so the detail page
    /// can offer the button without one special case per service, and so the
    /// panel never pretends to redraw a program's own screens: n8n's editor,
    /// OpenClaw's gateway and llama.cpp's small web UI are served by those
    /// programs themselves, on the port the panel already lists for them.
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

fn vlist(list: &[(&str, bool)]) -> Vec<Version> {
    list.iter()
        .map(|(l, i)| Version {
            label: (*l).to_string(),
            installed: *i,
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn svc(
    id: &str,
    name: &str,
    group: Group,
    glyph: &str,
    accent: (u8, u8, u8),
    port: u16,
    vers: &[(&str, bool)],
    current: usize,
    desc: &str,
) -> Service {
    let base = std::env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| ".".to_string());
    let cfg_path = if id == "nginx" {
        format!("{}/data/nginx/common/conf/nginx.conf", base)
    } else {
        format!("{}/data/{}/{}.conf", base, id, id)
    };
    let log_path = format!("{}/data/{}/logs/{}.log", base, id, id);
    let bin_path = format!("{}/data/{}/bin/{}", base, id, id);
    let mut s = Service {
        id: id.to_string(),
        name: name.to_string(),
        group,
        glyph: glyph.to_string(),
        accent: Color32::from_rgb(accent.0, accent.1, accent.2),
        port,
        versions: vlist(vers),
        current,
        state: SvcState::Stopped,
        since: 0.0,
        pid: 0,
        log: Vec::new(),
        config: String::new(),
        cfg_path,
        log_path,
        bin_path,
        desc: desc.to_string(),
        models: models_for(id),
        link: link_for(id),
    };
    s.config = default_config(&s);
    s
}

fn default_config(s: &Service) -> String {
    match s.id.as_str() {
        "mysql" => format!(
            "[mysqld]\n# Only allow connections from localhost\nbind-address = 127.0.0.1\nsql-mode = NO_ENGINE_SUBSTITUTION\nport = {}\nsocket = mysql.sock\ndatadir = ./data-{}\n\n[client]\nport = {}\n",
            s.port,
            s.version(),
            s.port
        ),
        "nginx" => format!(
            "user current;\nworker_processes auto;\npid logs/nginx.pid;\nerror_log logs/error.log;\n\nevents {{\n    worker_connections 1024;\n}}\n\nhttp {{\n    include mime.types;\n    default_type application/octet-stream;\n    sendfile on;\n    keepalive_timeout 65;\n    include vhost/*.conf;\n    server {{\n        listen {};\n        server_name localhost;\n        root html;\n        index index.html index.php;\n    }}\n}}\n",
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
            "[global]\npid = run/php-fpm.pid\nerror_log = logs/php-fpm.log\n\ndaemonize = no\n\n[www]\nuser = current\ngroup = current\nlisten = 127.0.0.1:{}\npm = dynamic\npm.max_children = 10\npm.start_servers = 2\n",
            s.port
        ),
        "mongodb" => format!(
            "storage:\n  dbPath: ./data/db\nnet:\n  bindIp: 127.0.0.1\n  port: {}\n",
            s.port
        ),
        "llamacpp" => format!(
            "# llama-server flags, one per line\n# put a .gguf file in ./models and point -m at it\n-m ./models/model.gguf\n--host 127.0.0.1\n--port {}\n-c 4096\n--threads 8\n-ngl 0\n",
            s.port
        ),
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
        svc("nginx", "Nginx", Group::Web, "N", (0x39, 0xd3, 0x8a), 80,
            &[("1.27.3", true), ("1.26.2", true), ("1.25.5", true), ("1.24.0", false)], 0,
            "High performance HTTP and reverse proxy server. Sites are served from a vhost folder inside the nginx data directory."),
        svc("apache", "Apache", Group::Web, "A", (0xd9, 0x5a, 0x4a), 80,
            &[("2.4.62", true), ("2.4.59", true), ("2.4.58", false)], 0,
            "The Apache HTTP server. Virtual hosts are written per site, and the rewrite rules belong in the project file."),
        svc("caddy", "Caddy", Group::Web, "C", (0x4a, 0x8d, 0xd9), 80,
            &[("2.8.4", true), ("2.7.6", false)], 0,
            "Web server with automatic HTTPS. One configuration file per site under the vhost folder."),
        svc("frankenphp", "FrankenPHP", Group::Web, "F", (0x8b, 0x6b, 0xd9), 80,
            &[("1.2.5", false)], 0,
            "PHP application server built on Caddy, runs workers next to the web server."),
        svc("php", "PHP", Group::Lang, "P", (0x77, 0x74, 0xb4), 9000,
            &[("8.4.0", true), ("8.3.14", true), ("8.2.27", true), ("8.1.31", true), ("7.4.33", false)], 0,
            "PHP runtime with php-fpm. Nginx sites get an enable-php-<version>.conf file that points at this version."),
        svc("node", "Node.js", Group::Lang, "Js", (0x6f, 0xa8, 0x4f), 3000,
            &[("22.12.0", true), ("20.18.1", true), ("18.20.5", false)], 0,
            "JavaScript runtime, one folder per major version with its own global packages."),
        svc("python", "Python", Group::Lang, "Py", (0x4b, 0x7c, 0xc4), 8000,
            &[("3.12.8", true), ("3.11.11", true), ("3.10.16", false)], 0,
            "Python runtime with pip, one virtual environment per version."),
        svc("golang", "Go", Group::Lang, "Go", (0x3f, 0xb6, 0xd8), 8080,
            &[("1.23.4", true), ("1.22.10", false)], 0,
            "Go toolchain. Module cache and GOPATH live inside this folder."),
        svc("java", "Java", Group::Lang, "Jv", (0xe0, 0x6b, 0x3c), 8080,
            &[("21.0.5", true), ("17.0.13", true), ("8.0.442", false)], 0,
            "JDK with JAVA_HOME switching. Maven and Gradle use the version picked here."),
        svc("rust", "Rust", Group::Lang, "Rs", (0xd8, 0x6a, 0x2a), 8080,
            &[("1.83.0", true), ("1.82.0", false)], 0,
            "Rust toolchain with cargo and rustup, kept per version."),
        svc("ruby", "Ruby", Group::Lang, "Rb", (0xc9, 0x3a, 0x3a), 3000,
            &[("3.3.6", false), ("3.2.6", false)], 0,
            "Ruby runtime with gem, installed through the platform package manager on some systems."),
        svc("deno", "Deno", Group::Lang, "De", (0x44, 0x5a, 0x6b), 8000,
            &[("2.1.4", false)], 0,
            "Deno runtime for TypeScript and JavaScript."),
        svc("bun", "Bun", Group::Lang, "Bn", (0xe8, 0xc5, 0x8a), 3000,
            &[("1.1.42", false)], 0,
            "Fast JavaScript runtime and package manager."),
        svc("dotnet", ".NET", Group::Lang, "Nt", (0x5c, 0x2d, 0x91), 5000,
            &[("9.0.0", false), ("8.0.11", true)], 1,
            ".NET SDK and runtime, one side by side folder per major version."),
        svc("flutter", "Flutter", Group::Lang, "Fl", (0x3d, 0x8d, 0xdd), 8181,
            &[("3.29.3", false), ("3.27.4", false)], 0,
            "Flutter SDK with the Dart toolchain. One folder per release channel, and the panel probes port 8181 where the debug service and DevTools answer."),
        svc("gradle", "Gradle", Group::Lang, "Gr", (0x35, 0xa3, 0xb5), 0,
            &[("8.12", false), ("8.10.2", false)], 0,
            "Build tool for JVM projects. It runs as a command and opens no port of its own, and it uses the Java version picked above."),
        svc("mysql", "MySQL", Group::Db, "My", (0x00, 0x75, 0x8f), 3306,
            &[("9.1.0", true), ("8.4.3", true), ("8.0.40", true), ("5.7.44", false)], 0,
            "The first start creates the data folder and sets the root password. Only local connections are allowed."),
        svc("mariadb", "MariaDB", Group::Db, "Ma", (0xb5, 0x4a, 0x5d), 3307,
            &[("11.4.4", true), ("10.11.10", true)], 0,
            "MariaDB server, configured the same way as MySQL with its own port so both can run."),
        svc("postgresql", "PostgreSQL", Group::Db, "Pg", (0x33, 0x66, 0x91), 5432,
            &[("17.2", true), ("16.6", true), ("15.10", false)], 0,
            "PostgreSQL server with a local socket, listening on loopback only."),
        svc("mongodb", "MongoDB", Group::Db, "Mg", (0x4f, 0xaa, 0x48), 27017,
            &[("8.0.4", true), ("7.0.16", false)], 0,
            "Document database, data folder inside its own version folder."),
        svc("clickhouse", "ClickHouse", Group::Db, "Ch", (0xf2, 0xc3, 0x1a), 8123,
            &[("24.11.1", false)], 0,
            "Column store for analytics, HTTP interface on port 8123."),
        svc("redis", "Redis", Group::Cache, "Rd", (0xd8, 0x3a, 0x3a), 6379,
            &[("7.4.1", true), ("7.2.6", true), ("6.2.16", false)], 0,
            "In memory cache bound to loopback. Snapshots are written next to the configuration file."),
        svc("memcached", "Memcached", Group::Cache, "Mc", (0x5a, 0x8f, 0x8f), 11211,
            &[("1.6.32", true)], 0,
            "Simple in memory key value store for temporary data."),
        svc("rabbitmq", "RabbitMQ", Group::Cache, "Rq", (0xf6, 0x7a, 0x1e), 5672,
            &[("3.13.7", false)], 0,
            "Message broker with the management plugin on port 15672."),
        svc("elasticsearch", "Elasticsearch", Group::Search, "Es", (0xf2, 0xb3, 0x1a), 9200,
            &[("8.16.1", false)], 0,
            "Search engine and analytics store. Needs a JVM and a large heap."),
        svc("meilisearch", "MeiliSearch", Group::Search, "Me", (0x5c, 0x3d, 0xd9), 7700,
            &[("1.12.0", true)], 0,
            "Lightweight full text search engine with an HTTP API."),
        svc("typesense", "Typesense", Group::Search, "Ty", (0x2b, 0x8c, 0x9c), 8108,
            &[("27.1", false)], 0,
            "Typo tolerant search engine, single binary."),
        svc("zincsearch", "ZincSearch", Group::Search, "Zn", (0x4a, 0x6c, 0xd9), 4080,
            &[("0.4.10", false)], 0,
            "Search engine that keeps its index in a folder."),
        svc("dns", "DNS Server", Group::Dns, "Dn", (0x8a, 0x8a, 0xd9), 53,
            &[("1.0.4", true)], 0,
            "Local DNS answers for the sites added here, so *.test names resolve to loopback."),
        svc("ftpsrv", "FTP Server", Group::Ftp, "Ft", (0x6b, 0x8a, 0x9c), 21,
            &[("1.0.0", false)], 0,
            "FTP server with one account per site folder."),
        svc("mailpit", "MailPit", Group::Mail, "Mp", (0x8a, 0x6b, 0xd9), 1025,
            &[("1.21.7", true)], 0,
            "Catches outgoing mail while developing. Web interface on port 8025."),
        svc("minio", "MinIO", Group::Storage, "Mo", (0xc4, 0x3d, 0x5d), 9000,
            &[("2024.12.18", false)], 0,
            "S3 compatible object storage with a console on port 9001."),
        svc("cloudflared", "Cloudflared", Group::Tunnel, "Cf", (0xf6, 0x8a, 0x1e), 0,
            &[("2024.12.2", false)], 0,
            "Tunnel that publishes a local site on a public hostname."),
        svc("consul", "Consul", Group::Governance, "Co", (0xd9, 0x5a, 0xa0), 8500,
            &[("1.20.1", false)], 0,
            "Service registry and health checking with a web interface on the same port."),
        svc("podman", "Podman", Group::Container, "Po", (0x8a, 0x3d, 0xd9), 0,
            &[("5.3.1", false)], 0,
            "Rootless containers, the machine you already have."),
        svc("claudecode", "Claude Code", Group::AiCode, "Cc", (0xd9, 0x7a, 0x3d), 0,
            &[("0.9.2", true)], 0,
            "A coding assistant command line tool managed from the same panel."),
        svc("copilotcli", "GitHub Copilot CLI", Group::AiCode, "Gh", (0x6e, 0x7b, 0xf0), 0,
            &[("0.0.21", true), ("0.0.18", false)], 0,
            "Copilot in the terminal: ask for a command, explain an error, work through a task."),
        svc("antigravity", "Antigravity CLI", Group::AiCode, "Ag", (0x8f, 0x6b, 0xe8), 0,
            &[("0.4.1", true), ("0.3.9", false)], 0,
            "Agent style coding assistant driven from a terminal, with a config file per project."),
        svc("opencode", "OpenCode", Group::AiCode, "Oc", (0x2f, 0xbf, 0xa8), 0,
            &[("0.9.4", true), ("0.9.0", false)], 0,
            "Open source coding agent that can point at a local model instead of a hosted one."),
        svc("codex", "Codex CLI", Group::AiCode, "Cx", (0x3d, 0x8b, 0xf0), 0,
            &[("0.2.0", true), ("0.1.8", false)], 0,
            "Command line coding agent that reads the project, edits files and runs commands."),
        svc("ollama", "Ollama", Group::Ai, "Ol", (0x4a, 0x4a, 0x5a), 11434,
            &[("0.5.4", false)], 0,
            "Runs local models and answers on port 11434."),
        svc("llamacpp", "llama.cpp", Group::Ai, "Lc", (0x4c, 0x9a, 0x8a), 8080,
            &[("b4572", true), ("b4400", true), ("b4100", false)], 0,
            "Local AI inference server. llama-server loads one GGUF model file and answers on port 8080 with an OpenAI compatible API, so a site or editor can talk to it offline."),
        svc("n8n", "n8n", Group::Ai, "N8", (0xea, 0x4b, 0x71), 5678,
            &[("1.72.1", false), ("1.70.3", false)], 0,
            "Workflow automation server. The editor and the webhooks it listens for answer on port 5678, so a running workflow stays reachable from the browser and from other services."),
        svc("hermes", "Hermes", Group::Ai, "He", (0xa8, 0x7c, 0xe0), 0,
            &[("0.4.0", false), ("0.3.2", false)], 0,
            "Assistant service managed from the same panel. It is listed without a fixed port, so the panel starts and stops it but probes nothing until a port is set here."),
        svc("openclaw", "OpenClaw", Group::Ai, "Cl", (0xcf, 0x6a, 0x4a), 18789,
            &[("2026.1.5", false), ("2026.1.2", false)], 0,
            "Personal AI agent that runs on your own machine and is reached through a local gateway; the panel probes port 18789, the gateway's usual address."),
        svc("git", "Git", Group::Other, "Gt", (0xf0, 0x50, 0x32), 0,
            &[("2.47.1", true), ("2.46.0", true), ("2.43.0", false)], 0,
            "Version control the panel itself relies on. Managed here so every project uses the same build."),
        svc("aichat", "AI Chat", Group::Other, "Ai", (0x4c, 0x9a, 0x8a), 0,
            &[("1.0.0", true)], 0,
            "A chat window that talks to whichever local AI service is running."),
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
        },
        Site {
            domain: "api.test".to_string(),
            root: "./www/api".to_string(),
            port: 80,
            server: "Nginx".to_string(),
            ssl: true,
            enabled: true,
            remark: "PHP 8.3".to_string(),
        },
    ]
}

// ---------------------------------------------------------------------------
// Cron
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct CronJob {
    pub name: String,
    pub expr: String,
    pub command: String,
    pub enabled: bool,
    pub last_error: Option<String>,
}

pub struct CronSpec {
    minute: Vec<u32>,
    hour: Vec<u32>,
    dom: Vec<u32>,
    month: Vec<u32>,
    dow: Vec<u32>,
}

fn field(part: &str, lo: u32, hi: u32) -> Result<Vec<u32>, String> {
    let mut out: Vec<u32> = Vec::new();
    for item in part.split(',') {
        let item = item.trim();
        if item.is_empty() {
            return Err("empty field".to_string());
        }
        let (range_part, step) = match item.split_once('/') {
            Some((r, s)) => {
                let step: u32 = s.parse().map_err(|_| format!("bad step '{s}'"))?;
                if step == 0 {
                    return Err("step must be 1 or more".to_string());
                }
                (r, step)
            }
            None => (item, 1),
        };
        let (mut a, mut b) = if range_part == "*" {
            (lo, hi)
        } else if let Some((x, y)) = range_part.split_once('-') {
            (
                x.parse::<u32>().map_err(|_| format!("bad value '{x}'"))?,
                y.parse::<u32>().map_err(|_| format!("bad value '{y}'"))?,
            )
        } else {
            let v: u32 = range_part.parse().map_err(|_| format!("bad value '{range_part}'"))?;
            (v, v)
        };
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        if a < lo || b > hi {
            return Err(format!("value out of range {lo}-{hi}"));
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
        Ok(CronSpec {
            minute: field(parts[0], 0, 59)?,
            hour: field(parts[1], 0, 23)?,
            dom: field(parts[2], 1, 31)?,
            month: field(parts[3], 1, 12)?,
            dow: field(parts[4], 0, 6)?,
        })
    }

    pub fn matches(&self, minute: u32, hour: u32, dom: u32, month: u32, dow: u32) -> bool {
        self.minute.contains(&minute)
            && self.hour.contains(&hour)
            && self.dom.contains(&dom)
            && self.month.contains(&month)
            && self.dow.contains(&dow)
    }

    /// Next matching minute after `from` (unix minutes), searching at most one year.
    pub fn next_after(&self, from: i64) -> Option<i64> {
        let limit = 366 * 24 * 60;
        let mut t = from + 1;
        for _ in 0..limit {
            let (_, month, day, hour, minute, weekday) = split_time(t * 60);
            if self.matches(minute, hour, day, month, weekday) {
                return Some(t);
            }
            t += 1;
        }
        None
    }
}

// ---------------------------------------------------------------------------
// Time helpers (no extra crates)
// ---------------------------------------------------------------------------

pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as i64;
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
    let (_, _, _, h, mi, _) = split_time(now_secs());
    let s = now_secs().rem_euclid(60);
    format!("{:02}:{:02}:{:02}", h, mi, s)
}

pub fn stamp(minutes_epoch: i64) -> String {
    let (_, mo, d, h, mi, _) = split_time(minutes_epoch * 60);
    format!("{:02}-{:02} {:02}:{:02}", mo, d, h, mi)
}

// ---------------------------------------------------------------------------
// Port checking
// ---------------------------------------------------------------------------

pub fn port_is_open(port: u16) -> bool {
    use std::net::{SocketAddr, TcpStream};
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    TcpStream::connect_timeout(&addr, Duration::from_millis(50)).is_ok()
}
