pub mod actions;
pub mod settings;
pub mod tick;

use crate::admin;
use crate::bins;
use crate::infra::cron_runner::CronRunner;
use crate::infra::installer::InstallManager;
use crate::infra::process::ProcessManager;
use crate::model::{
    default_services, default_sites, now_secs, CronJob, Group, Pal, Service, Site,
    SvcState,
};
use crate::theme;
use eframe::egui::{self, Align, Layout, RichText};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Duration;

pub use settings::{default_models_dir, default_startup_groups, settings_path};

// ---------------------------------------------------------------------------
// Pages & actions
// ---------------------------------------------------------------------------

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Console,
    Service(usize),
    Sites,
    Ports,
    Cron,
    Setup,
    AppLog,
    AiChat,
    Tools,
    RustAdmin,
}

pub enum Act {
    Go(Page),
    GoTab(usize, usize),
    Start(usize),
    Stop(usize),
    Restart(usize),
    StartAll,
    StopAll,
    Install(usize, usize),
    InstallBinary(usize),
    UninstallBinary(usize),
    SetEnv(usize),
    UnsetEnv(usize),
    Switch(usize, usize),
    ClearSvcLog(usize),
    SaveConf(usize),
    RevertConf(usize),
    DelSite(usize),
    ToggleSite(usize),
    OpenSite(usize),
    OpenSiteConfig(usize),
    AutoConfigSite(usize),
    SyncHosts,
    DelCron(usize),
    ToggleCron(usize),
    Scan,
    PullModel(usize, usize),
    DelModel(usize, usize),
    MoveModelsDir(usize, String),
    SendChat,
    ClearChat,
    ServePage,
    PrepareBins,
    OpenGui(usize),
    RevealHosts,
    RevealDataDir,
    RevealCertsDir,
    BackupConfig,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

pub struct LogLine {
    pub time: String,
    pub level: LogLevel,
    pub text: String,
}

/// A named set of services the person starts together, e.g. a web stack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartupGroup {
    pub name: String,
    pub ids: Vec<String>,
}

/// What the machine says about itself, cached with a 2s TTL (PF-04).
#[derive(Clone)]
pub struct Machine {
    pub os: String,
    pub cpu: String,
    pub cores: usize,
    pub ram_total: u64,
    pub ram_used: u64,
    pub ram_load: u32,
    pub uptime_secs: u64,
    pub host: String,
    pub user: String,
}

#[cfg(target_os = "windows")]
#[repr(C)]
struct MemStatusEx {
    len: u32,
    load: u32,
    total_phys: u64,
    avail_phys: u64,
    total_page: u64,
    avail_page: u64,
    total_virt: u64,
    avail_virt: u64,
    avail_ext: u64,
}

#[cfg(target_os = "windows")]
#[repr(C)]
struct OsVersionInfoW {
    size: u32,
    major: u32,
    minor: u32,
    build: u32,
    platform: u32,
    csd: [u16; 128],
}

#[cfg(target_os = "windows")]
#[link(name = "kernel32")]
extern "system" {
    fn GlobalMemoryStatusEx(buf: *mut MemStatusEx) -> i32;
    fn GetTickCount64() -> u64;
}

#[cfg(target_os = "windows")]
#[link(name = "ntdll")]
extern "system" {
    fn RtlGetVersion(info: *mut OsVersionInfoW) -> i32;
}

pub fn machine_facts() -> Machine {
    let mut m = Machine {
        os: format!("{} ({})", std::env::consts::OS, std::env::consts::ARCH),
        cpu: std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_| "unknown".to_string()),
        cores: std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1),
        ram_total: 0,
        ram_used: 0,
        ram_load: 0,
        uptime_secs: 0,
        host: std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "this machine".to_string()),
        user: std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .unwrap_or_else(|_| "unknown".to_string()),
    };

    #[cfg(target_os = "windows")]
    unsafe {
        let mut mem: MemStatusEx = std::mem::zeroed();
        mem.len = std::mem::size_of::<MemStatusEx>() as u32;
        if GlobalMemoryStatusEx(&mut mem) != 0 {
            m.ram_total = mem.total_phys;
            m.ram_used = mem.total_phys.saturating_sub(mem.avail_phys);
            m.ram_load = mem.load;
        }
        m.uptime_secs = GetTickCount64() / 1000;

        let mut ver: OsVersionInfoW = std::mem::zeroed();
        ver.size = std::mem::size_of::<OsVersionInfoW>() as u32;
        if RtlGetVersion(&mut ver) == 0 {
            let name = if ver.major == 10 && ver.build >= 22000 {
                "Windows 11"
            } else if ver.major == 10 {
                "Windows 10"
            } else {
                "Windows"
            };
            m.os = format!(
                "{} {}.{} build {} ({})",
                name,
                ver.major,
                ver.minor,
                ver.build,
                std::env::consts::ARCH
            );
        }
    }

    m
}

pub fn gb(bytes: u64) -> String {
    if bytes == 0 {
        return "—".to_string();
    }
    let v = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    let v = (v * 2.0).round() / 2.0;
    format!("{:.1} GB", v)
}

pub fn uptime_text(secs: u64) -> String {
    if secs == 0 {
        return "—".to_string();
    }
    let d = secs / 86_400;
    let h = (secs % 86_400) / 3600;
    let m = (secs % 3600) / 60;
    if d > 0 {
        format!("{}d {}h", d, h)
    } else if h > 0 {
        format!("{}h", h)
    } else {
        format!("{}m", m)
    }
}

pub struct SiteDraft {
    pub domain: String,
    pub root: String,
    pub port: String,
    pub server: usize,
    pub ssl: bool,
    pub framework: usize,
}

pub struct CronDraft {
    pub name: String,
    pub expr: String,
    pub command: String,
}

/// Separate console state per MySQL/MariaDB dialect (BL-12).
pub struct DbConsoleState {
    pub tab: usize,
    pub cmd: String,
    pub history: VecDeque<String>,
    pub hist_at: usize,
    pub log: VecDeque<String>,
    pub sel: Option<usize>,
    pub result: Option<admin::Query>,
    pub page: usize,
    pub ms: f64,
}

impl DbConsoleState {
    pub fn new(port: u16, user: &str) -> Self {
        let mut log = VecDeque::new();
        log.push_back(format!("sample schema ready for 127.0.0.1:{} as {}", port, user));
        log.push_back("show * — list the tables and views".to_string());
        log.push_back("show users — the columns of one table".to_string());
        log.push_back("select * from users — run a SELECT".to_string());
        log.push_back("snapshot · add · rollback 1 · remove 1".to_string());
        Self {
            tab: 0,
            cmd: String::new(),
            history: VecDeque::new(),
            hist_at: 0,
            log,
            sel: Some(0),
            result: None,
            page: 0,
            ms: 0.0,
        }
    }

    pub fn push_log(&mut self, line: String) {
        self.log.push_back(line);
        while self.log.len() > 500 {
            self.log.pop_front();
        }
    }

    pub fn push_history(&mut self, cmd: String) {
        self.history.push_back(cmd);
        while self.history.len() > 200 {
            self.history.pop_front();
        }
        self.hist_at = self.history.len();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Info,
    Warning,
    Error,
}

#[derive(Clone)]
pub struct ToastItem {
    pub kind: ToastKind,
    pub title: String,
    pub text: String,
    pub created_at: f64,
}

// ---------------------------------------------------------------------------
// App state
// ---------------------------------------------------------------------------

pub struct App {
    pub pal: Pal,
    pub light: bool,
    pub page: Page,
    pub svc_tab: usize,
    pub nav_open: [bool; 15],
    pub services: Vec<Service>,
    pub filter: String,
    pub now: f64,

    pub procs: ProcessManager,
    pub cron_runner: CronRunner,
    pub installer: InstallManager,
    pub rustminer: crate::infra::rustminer::RustminerManager,
    pub rust_automator: crate::infra::rust_automator::RustAutomatorManager,
    pub updater: crate::infra::updater::UpdateManager,
    pub tray: Option<crate::infra::tray::TrayController>,
    pub tray_exit_requested: bool,
    pub hidden_to_tray: bool,
    pub scaffold_rx: Option<Receiver<Result<String, String>>>,
    pub browse_rx: Option<Receiver<Option<String>>>,
    pub svc_bin_draft: String,
    pub svc_bin_for: Option<String>,
    pub svc_bin_browse_rx: Option<Receiver<(String, Option<String>)>>,
    pub flyenv_modal: bool,
    pub flyenv_scan: Option<crate::infra::flyenv::FlyEnvScan>,
    pub flyenv_imp_sites: bool,
    pub flyenv_imp_db: bool,
    pub flyenv_imp_ollama: bool,
    pub flyenv_move_folders: bool,
    pub flyenv_busy: bool,
    pub flyenv_rx: Option<Receiver<Result<String, String>>>,
    pub flyenv_prompted: bool,
    pub installing: HashSet<String>,
    pub auto_start_after_install: HashSet<String>,
    pub install_status: HashMap<String, (String, Option<f32>)>,

    pub sites: Vec<Site>,
    pub site_modal: bool,
    pub site_edit: Option<usize>,
    pub site_draft: SiteDraft,
    pub site_cfg_modal: bool,
    pub site_cfg_idx: Option<usize>,
    pub site_cfg_path: PathBuf,
    pub site_cfg_draft: String,
    pub auto_cfg_busy: Option<usize>,
    pub auto_cfg_rx: Option<Receiver<Result<crate::infra::autoconfig::AutoConfigResult, String>>>,
    pub flutter_info: crate::infra::flutter::FlutterInfo,
    pub flutter_scan_rx: Option<Receiver<crate::infra::flutter::FlutterInfo>>,
    pub flutter_cmd_tab: usize,
    pub flutter_cmd_busy: bool,
    pub flutter_cmd_rx: Option<Receiver<String>>,
    pub flutter_console: String,
    pub flutter_env_draft: [String; 4],
    pub flutter_env_loaded: bool,
    pub flutter_env_editing: bool,
    pub flutter_env_browse_rx: Option<Receiver<(usize, Option<String>)>>,
    pub cache_clearing: bool,
    pub cache_clear_rx: Option<Receiver<crate::infra::cache::CacheSummary>>,
    pub last_cache_summary: Option<crate::infra::cache::CacheSummary>,
    pub model_pull_tx: std::sync::mpsc::Sender<crate::infra::installer::ModelPullEvent>,
    pub model_pull_rx: Receiver<crate::infra::installer::ModelPullEvent>,

    pub cron: Vec<CronJob>,
    pub cron_modal: bool,
    pub cron_draft: CronDraft,
    pub cron_error: Option<String>,
    pub cron_next_cache: HashMap<(String, i64), String>,
    pub last_cron_check_min: i64,

    pub port_rows: Vec<(u16, bool, String)>,
    pub ports_scanned: bool,
    pub port_scan_rx: Option<Receiver<Vec<(u16, bool, String)>>>,

    pub app_log: VecDeque<LogLine>,
    pub cfg_draft: String,
    pub cfg_for: Option<usize>,

    pub toasts: Vec<ToastItem>,
    pub toast: Option<(String, f64)>,

    pub setup_root: String,
    pub setup_bins_dir: String,
    pub setup_proxy_host: String,
    pub setup_proxy_port: String,
    pub setup_autostart: bool,
    pub setup_lang: usize,

    pub setup_tab: usize,
    pub models_ollama: String,
    pub models_llamacpp: String,
    pub model_dir_draft: String,
    pub model_dir_for: Option<usize>,
    pub picker_open: bool,
    pub picker_target: usize,
    pub picker_path: String,
    pub picker_dirs_cache: (String, f64, Result<Vec<String>, String>),

    pub shot: Option<PathBuf>,
    pub frame: u64,

    pub chat: VecDeque<(bool, String, Option<String>)>,
    pub chat_input: String,
    pub chat_busy: bool,
    pub chat_streaming_started: bool,
    pub chat_started_at: f64,
    pub chat_rx: Option<Receiver<crate::chat::ChatEvent>>,
    pub chat_provider: String,
    pub chat_model: String,

    pub served: Option<String>,

    pub home_groups: Vec<StartupGroup>,
    pub group_modal: bool,
    pub group_edit: Option<usize>,
    pub group_draft_name: String,
    pub group_draft_ids: Vec<String>,
    pub title_color: usize,
    pub console_tab: usize,

    pub admin_provider: usize,
    pub mysql_console: DbConsoleState,
    pub mariadb_console: DbConsoleState,
    pub mysql_store: admin::Store,
    pub mariadb_store: admin::Store,
    pub pg_store: admin::Store,
    pub pg_name: String,
    pub pg_host: String,
    pub pg_port: String,
    pub pg_user: String,
    pub pg_pass: String,
    pub pg_db: String,
    pub pg_connected: bool,
    pub pg_database: usize,
    pub pg_sql: String,
    pub pg_result: Option<admin::Query>,
    pub pg_page: usize,
    pub pg_ms: f64,
    pub pg_error: Option<String>,

    pub tools_tool: usize,
    pub tools_mode: usize,
    pub tools_input: String,
    pub tools_output: String,
    pub bin_states: Vec<bins::State>,
    pub bins_cached_at: f64,
    pub user_env_paths: Vec<String>,

    pub gui_hint: Option<usize>,
    pub pending_open: Option<usize>,

    pub machine_cache: Machine,
    pub machine_cached_at: f64,
    pub dir_status_cache: HashMap<String, (f64, String, bool)>,
    pub last_running_saved: Vec<String>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, shot: Option<PathBuf>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        let pal = Pal::dark();
        theme::apply(&cc.egui_ctx, &pal, false);

        let mut nav_open = [false; 15];
        nav_open[Group::Web.index()] = true;

        let services = default_services();
        let mysql_port = services
            .iter()
            .find(|s| s.id == "mysql")
            .map(|s| s.port)
            .unwrap_or(3306);
        let maria_port = services
            .iter()
            .find(|s| s.id == "mariadb")
            .map(|s| s.port)
            .unwrap_or(3307);
        let pg_port = services
            .iter()
            .find(|s| s.id == "postgresql")
            .map(|s| s.port)
            .unwrap_or(5432);

        let mut chat = VecDeque::new();
        chat.push_back((
            false,
            "This window talks to a local model. Start Ollama or llama.cpp, choose a model above, then ask something here.".to_string(),
            None,
        ));

        let (model_pull_tx, model_pull_rx) = std::sync::mpsc::channel();
        let mut app = App {
            pal,
            light: false,
            page: Page::Home,
            svc_tab: 0,
            nav_open,
            services,
            filter: String::new(),
            now: 0.0,
            procs: ProcessManager::new(),
            cron_runner: CronRunner::new(),
            installer: InstallManager::new(),
            rustminer: crate::infra::rustminer::RustminerManager::new(),
            rust_automator: crate::infra::rust_automator::RustAutomatorManager::new(),
            updater: crate::infra::updater::UpdateManager::new(),
            tray: None,
            tray_exit_requested: false,
            hidden_to_tray: false,
            scaffold_rx: None,
            browse_rx: None,
            svc_bin_draft: String::new(),
            svc_bin_for: None,
            svc_bin_browse_rx: None,
            flyenv_modal: false,
            flyenv_scan: None,
            flyenv_imp_sites: true,
            flyenv_imp_db: true,
            flyenv_imp_ollama: true,
            flyenv_move_folders: false,
            flyenv_busy: false,
            flyenv_rx: None,
            flyenv_prompted: false,
            installing: HashSet::new(),
            auto_start_after_install: HashSet::new(),
            install_status: HashMap::new(),
            sites: default_sites(),
            site_modal: false,
            site_edit: None,
            site_draft: SiteDraft {
                domain: String::new(),
                root: "./www/".to_string(),
                port: "80".to_string(),
                server: 0,
                ssl: false,
                framework: 0,
            },
            site_cfg_modal: false,
            site_cfg_idx: None,
            site_cfg_path: PathBuf::new(),
            site_cfg_draft: String::new(),
            auto_cfg_busy: None,
            auto_cfg_rx: None,
            flutter_info: crate::infra::flutter::FlutterInfo::default(),
            flutter_scan_rx: None,
            flutter_cmd_tab: 0,
            flutter_cmd_busy: false,
            flutter_cmd_rx: None,
            flutter_console: String::new(),
            flutter_env_draft: [String::new(), String::new(), String::new(), String::new()],
            flutter_env_loaded: false,
            flutter_env_editing: false,
            flutter_env_browse_rx: None,
            cache_clearing: false,
            cache_clear_rx: None,
            last_cache_summary: None,
            model_pull_tx,
            model_pull_rx,
            cron: Vec::new(),
            cron_modal: false,
            cron_draft: CronDraft {
                name: String::new(),
                expr: "*/5 * * * *".to_string(),
                command: String::new(),
            },
            cron_error: None,
            cron_next_cache: HashMap::new(),
            last_cron_check_min: now_secs() / 60,
            port_rows: Vec::new(),
            ports_scanned: false,
            port_scan_rx: None,
            app_log: VecDeque::new(),
            cfg_draft: String::new(),
            cfg_for: None,
            toasts: Vec::new(),
            toast: None,
            setup_root: "./www".to_string(),
            setup_bins_dir: crate::model::binary_dir().display().to_string(),
            setup_proxy_host: String::new(),
            setup_proxy_port: "7890".to_string(),
            setup_autostart: false,
            setup_lang: 0,
            setup_tab: 0,
            models_ollama: default_models_dir(0),
            models_llamacpp: default_models_dir(1),
            model_dir_draft: String::new(),
            model_dir_for: None,
            picker_open: false,
            picker_target: 0,
            picker_path: String::new(),
            picker_dirs_cache: (String::new(), -10.0, Ok(Vec::new())),
            shot,
            frame: 0,
            chat,
            chat_input: String::new(),
            chat_busy: false,
            chat_streaming_started: false,
            chat_started_at: 0.0,
            chat_rx: None,
            chat_provider: "llamacpp".to_string(),
            chat_model: "qwen2.5-0.5b-instruct-q4_k_m.gguf".to_string(),
            served: None,
            home_groups: default_startup_groups(),
            group_modal: false,
            group_edit: None,
            group_draft_name: String::new(),
            group_draft_ids: Vec::new(),
            title_color: 0,
            console_tab: 0,
            admin_provider: 0,
            mysql_console: DbConsoleState::new(mysql_port, "root"),
            mariadb_console: DbConsoleState::new(maria_port, "root"),
            mysql_store: admin::Store::new(admin::Dialect::MySql),
            mariadb_store: admin::Store::new(admin::Dialect::MariaDb),
            pg_store: admin::Store::new(admin::Dialect::Postgres),
            pg_name: "local-rustenv".to_string(),
            pg_host: "127.0.0.1".to_string(),
            pg_port: pg_port.to_string(),
            pg_user: "postgres".to_string(),
            pg_pass: String::new(),
            pg_db: "rustenv".to_string(),
            pg_connected: false,
            pg_database: 0,
            pg_sql: "select * from accounts".to_string(),
            pg_result: None,
            pg_page: 0,
            pg_ms: 0.0,
            pg_error: None,
            tools_tool: 0,
            tools_mode: 0,
            tools_input: String::new(),
            tools_output: String::new(),
            bin_states: Vec::new(),
            bins_cached_at: -10.0,
            user_env_paths: crate::infra::env_path::list_user_path(),
            gui_hint: None,
            pending_open: None,
            machine_cache: machine_facts(),
            machine_cached_at: 0.0,
            dir_status_cache: HashMap::new(),
            last_running_saved: Vec::new(),
        };

        app.add_app_log(LogLevel::Info, "RustEnv started, reading the service catalogue");
        app.load_settings(&cc.egui_ctx);
        app.apply_bins_dir();
        // Ensure vhosts for all enabled sites are written so Nginx can serve them immediately.
        for site in &app.sites {
            if site.enabled {
                let _ = crate::app::actions::write_vhost(site);
            }
        }
        // Honestly detect all GGUF & Ollama models present in the configured models/ folders.
        app.sync_models_from_disk();
        app.site_draft.root = format!("{}/", app.setup_root.trim_end_matches(['/', '\\']));

        // Scan existing bin states without cluttering CWD (DL-04, DOC-02).
        // Launchers are created lazily on first start or via "Prepare every bin folder".
        app.bin_states = bins::scan(&app.services);
        app.bins_cached_at = 0.0;
        let (ready, launcher_only, missing, _) = bins::tally(&app.bin_states);
        app.add_app_log(
            LogLevel::Info,
            &format!(
                "Service binaries: {} ready, {} launcher only, {} missing",
                ready, launcher_only, missing
            ),
        );

        // BL-01: Only restore previously running services if autostart is enabled
        // AND the real binary is Ready on disk.
        if app.setup_autostart && !app.last_running_saved.is_empty() {
            let ids = app.last_running_saved.clone();
            let mut started = 0usize;
            for id in ids {
                if let Some(idx) = app.services.iter().position(|s| s.id == id) {
                    if bins::state(&app.services[idx]) == bins::State::Ready {
                        app.start_service(idx);
                        started += 1;
                    }
                }
            }
            if started > 0 {
                app.add_app_log(
                    LogLevel::Info,
                    &format!("Autostarted {} previously running service(s)", started),
                );
            }
        }

        if app.shot.is_none() {
            app.sync_tray_visibility(&cc.egui_ctx);
            let proxy = app.proxy_url();
            app.updater.check_now(proxy, false);
            if !app.flyenv_prompted {
                if let Some(root) = crate::infra::flyenv::detect_flyenv_root() {
                    let scan = crate::infra::flyenv::scan_flyenv(&root);
                    if scan.has_anything() {
                        app.flyenv_scan = Some(scan);
                        app.flyenv_modal = true;
                        app.flyenv_prompted = true;
                        app.save_settings();
                    }
                }
            }
        }
        app
    }

    /// Show the Windows System Tray icon ONLY when Auto-start is enabled.
    pub fn sync_tray_visibility(&mut self, ctx: &egui::Context) {
        if self.setup_autostart && self.shot.is_none() {
            if self.tray.is_none() {
                self.tray = crate::infra::tray::TrayController::new(ctx.clone());
            }
        } else {
            self.tray = None;
            self.hidden_to_tray = false;
        }
    }

    pub fn apply_bins_dir(&mut self) {
        let base = std::path::PathBuf::from(self.setup_bins_dir.trim());
        if base.as_os_str().is_empty() {
            return;
        }
        for s in &mut self.services {
            if !s.exe.is_empty() {
                s.bin_path = base
                    .join(&s.id)
                    .join("bin")
                    .join(&s.exe)
                    .display()
                    .to_string();
            }
        }
        self.bin_states = bins::scan(&self.services);
        self.bins_cached_at = self.now;
    }

    pub fn proxy_url(&self) -> Option<String> {
        let host = self.setup_proxy_host.trim();
        if host.is_empty() {
            return None;
        }
        let port = self.setup_proxy_port.trim();
        if port.is_empty() {
            Some(format!("http://{}", host))
        } else {
            Some(format!("http://{}:{}", host, port))
        }
    }

    pub fn toast(&mut self, text: &str) {
        let low = text.to_ascii_lowercase();
        let kind = if low.contains("fail")
            || low.contains("error")
            || low.contains("gagal")
            || low.contains("blocked")
            || low.contains("could not")
        {
            ToastKind::Error
        } else if low.contains("missing")
            || low.contains("stopped")
            || low.contains("first")
            || low.contains("already")
            || low.contains("must ")
            || low.contains("enter a valid")
            || low.contains("cannot")
            || low.contains("warning")
        {
            ToastKind::Warning
        } else if low.contains("installed")
            || low.contains("created")
            || low.contains("updated")
            || low.contains("saved")
            || low.contains("ready")
            || low.contains("added")
            || low.contains("synced")
            || low.contains("disimpan")
            || low.contains("opened")
        {
            ToastKind::Success
        } else {
            ToastKind::Info
        };
        self.toast_with(kind, text);
    }

    pub fn toast_with(&mut self, kind: ToastKind, text: &str) {
        let title = match kind {
            ToastKind::Success => "Success",
            ToastKind::Info => "Info",
            ToastKind::Warning => "Warning",
            ToastKind::Error => "Error",
        }
        .to_string();
        self.toasts.push(ToastItem {
            kind,
            title,
            text: text.to_string(),
            created_at: self.now,
        });
        while self.toasts.len() > 5 {
            self.toasts.remove(0);
        }
        self.toast = Some((text.to_string(), self.now));
    }

    pub fn set_theme(&mut self, ctx: &egui::Context) {
        self.pal = if self.light {
            Pal::light()
        } else {
            Pal::dark()
        };
        theme::apply(ctx, &self.pal, self.light);
        self.save_settings();
    }

    pub fn svc_running(&self, id: &str) -> bool {
        self.services
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.state == SvcState::Running)
            .unwrap_or(false)
    }

    pub fn svc_index(&self, id: &str) -> Option<usize> {
        self.services.iter().position(|s| s.id == id)
    }

    pub fn service_port(&self, id: &str) -> u16 {
        self.services
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.port)
            .unwrap_or(0)
    }

    pub fn refresh_machine_if_stale(&mut self) -> Machine {
        if self.now - self.machine_cached_at >= 2.0 {
            self.machine_cache = machine_facts();
            self.machine_cached_at = self.now;
        }
        self.machine_cache.clone()
    }

    pub fn cached_bin_state(&mut self, idx: usize) -> bins::State {
        if self.now - self.bins_cached_at >= 2.0 || self.bin_states.len() != self.services.len() {
            self.bin_states = bins::scan(&self.services);
            self.bins_cached_at = self.now;
        }
        self.bin_states.get(idx).copied().unwrap_or(bins::State::Missing)
    }

    pub fn cached_dir_status(&mut self, path: &str, ind: bool) -> (String, bool) {
        let key = format!("{}|{}", ind, path.trim());
        if let Some((at, msg, ok)) = self.dir_status_cache.get(&key) {
            if self.now - *at < 2.0 {
                return (msg.clone(), *ok);
            }
        }
        let (msg, ok) = crate::ui::widgets::dir_status(path, ind);
        self.dir_status_cache
            .insert(key, (self.now, msg.clone(), ok));
        (msg, ok)
    }

    pub fn open_group_dialog(&mut self, which: Option<usize>) {
        self.group_edit = which;
        match which {
            Some(i) if i < self.home_groups.len() => {
                self.group_draft_name = self.home_groups[i].name.clone();
                self.group_draft_ids = self.home_groups[i].ids.clone();
            }
            _ => {
                self.group_draft_name = String::new();
                self.group_draft_ids = Vec::new();
            }
        }
        self.group_modal = true;
    }

    pub fn open_picker(&mut self, target: usize) {
        let start = if target == 0 {
            self.models_ollama.clone()
        } else {
            self.models_llamacpp.clone()
        };
        let start = start.trim().to_string();
        self.picker_path = if !start.is_empty() && std::path::Path::new(&start).is_dir() {
            start
        } else {
            default_models_dir(target)
        };
        self.picker_target = target;
        self.picker_open = true;
    }
}

fn save_png(path: &std::path::Path, img: &egui::ColorImage) {
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(dir);
        }
    }
    let (w, h) = (img.size[0] as u32, img.size[1] as u32);
    let mut buf: Vec<u8> = Vec::with_capacity((w * h * 4) as usize);
    for p in &img.pixels {
        buf.extend_from_slice(&p.to_array());
    }
    if let Some(buffer) = image::RgbaImage::from_raw(w, h, buf) {
        let _ = buffer.save(path);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.now = ctx.input(|i| i.time);
        self.tick();

        // Poll native Windows System Tray icon & popup menu events.
        let tray_cmds = self
            .tray
            .as_ref()
            .map(|t| t.poll())
            .unwrap_or_default();
        for cmd in tray_cmds {
            match cmd {
                crate::infra::tray::TrayCommand::ShowMain => {
                    self.hidden_to_tray = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                crate::infra::tray::TrayCommand::StartAll => {
                    self.apply(Act::StartAll);
                }
                crate::infra::tray::TrayCommand::StopAll => {
                    self.apply(Act::StopAll);
                }
                crate::infra::tray::TrayCommand::ToggleService(id) => {
                    if let Some(idx) = self.services.iter().position(|s| s.id == id) {
                        if matches!(
                            self.services[idx].state,
                            SvcState::Running | SvcState::Starting
                        ) {
                            self.apply(Act::Stop(idx));
                        } else {
                            self.apply(Act::Start(idx));
                        }
                    }
                }
                crate::infra::tray::TrayCommand::Exit => {
                    self.tray_exit_requested = true;
                    self.tray = None;
                    self.procs.stop_all();
                    self.rustminer.stop();
                    self.rust_automator.stop();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        if let Some(tray) = &self.tray {
            let running_ids: Vec<String> = self
                .services
                .iter()
                .filter(|s| s.state == SvcState::Running)
                .map(|s| s.id.clone())
                .collect();
            tray.sync_states(&running_ids);
        }

        // When Auto-Start is enabled, closing the window minimizes to System Tray
        // so RustEnv stays accessible from the taskbar tray icon (Exit via tray menu).
        if ctx.input(|i| i.viewport().close_requested())
            && self.setup_autostart
            && self.tray.is_some()
            && !self.tray_exit_requested
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.hidden_to_tray = true;
        }

        self.top_bar(ctx);
        self.sidebar(ctx);

        egui::TopBottomPanel::bottom("status")
            .exact_height(30.0)
            .frame(
                egui::Frame::none()
                    .fill(self.pal.panel)
                    .inner_margin(egui::Margin::symmetric(12.0, 0.0)),
            )
            .show(ctx, |ui| {
                let pal = self.pal;
                let running = self
                    .services
                    .iter()
                    .filter(|s| s.state == SvcState::Running)
                    .count();
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} running · {} services · {} sites · {} jobs",
                            running,
                            self.services.len(),
                            self.sites.len(),
                            self.cron.len()
                        ))
                        .size(12.6)
                        .color(pal.muted),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new("RustEnv 0.2.23")
                                .size(12.6)
                                .color(pal.muted),
                        );
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(self.pal.bg)
                    .inner_margin(egui::Margin::symmetric(16.0, 14.0)),
            )
            .show(ctx, |ui| match self.page.clone() {
                Page::Home => self.page_home(ui),
                Page::Console => self.page_console(ui),
                Page::Service(i) => self.page_service(ui, i),
                Page::Sites => self.page_sites(ui),
                Page::RustAdmin => self.page_rustadmin(ui),
                Page::Ports => self.page_ports(ui),
                Page::Cron => self.page_cron(ui),
                Page::Setup => self.page_setup(ui),
                Page::AppLog => self.page_applog(ui),
                Page::AiChat => self.page_aichat(ui),
                Page::Tools => self.page_tools(ui),
            });

        self.site_dialog(ctx);
        self.site_config_dialog(ctx);
        self.gui_dialog(ctx);
        self.cron_dialog(ctx);
        self.group_dialog(ctx);
        self.picker_dialog(ctx);
        self.update_dialog(ctx);
        self.flyenv_dialog(ctx);
        self.toast_overlay(ctx);

        // PF-01: Repaint at full rate only when animating or awaiting async results;
        // otherwise wake up once per second to keep idle CPU usage near zero.
        let needs_fast_repaint = self.shot.is_some()
            || self.chat_busy
            || !self.installing.is_empty()
            || self.updater.checking
            || self.updater.downloading
            || self.flyenv_busy
            || self.scaffold_rx.is_some()
            || self.browse_rx.is_some()
            || self.svc_bin_browse_rx.is_some()
            || self.auto_cfg_rx.is_some()
            || self.flutter_scan_rx.is_some()
            || self.flutter_cmd_rx.is_some()
            || self.flutter_env_browse_rx.is_some()
            || self.cache_clear_rx.is_some()
            || self.services.iter().any(|s| s.models.iter().any(|m| m.pulling))
            || self.port_scan_rx.is_some()
            || !self.toasts.is_empty()
            || self.toast.is_some()
            || self.services.iter().any(|s| s.state.busy());

        if needs_fast_repaint {
            ctx.request_repaint();
        } else if self.hidden_to_tray || self.tray.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        } else {
            ctx.request_repaint_after(Duration::from_secs(1));
        }

        if let Some(path) = self.shot.clone() {
            self.frame += 1;
            if self.frame == 120 {
                let used = ctx.used_rect();
                let screen = ctx.screen_rect();
                println!(
                    "layout: content {:.0}x{:.0} inside {:.0}x{:.0}",
                    used.width(),
                    used.height(),
                    screen.width(),
                    screen.height()
                );
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            }
            let mut saved = false;
            for ev in ctx.input(|i| i.events.clone()) {
                if let egui::Event::Screenshot { image, .. } = ev {
                    let img: &egui::ColorImage = &image;
                    save_png(&path, img);
                    saved = true;
                }
            }
            if saved || self.frame > 600 {
                self.shot = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}
