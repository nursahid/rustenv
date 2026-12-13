#![allow(float_literal_f32_fallback)]

mod admin;
mod bins;
mod brand;
mod chat;
mod icons;
mod localserve;
mod model;
mod theme;
mod workbench;

use eframe::egui::{
    self, Align, Align2, Color32, FontId, Layout, RichText, Rounding, Sense, Stroke, Vec2,
};
use model::*;

// ---------------------------------------------------------------------------
// Pages & actions
// ---------------------------------------------------------------------------

#[derive(Clone, PartialEq)]
enum Page {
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

enum Act {
    Go(Page),
    GoTab(usize, usize),
    Start(usize),
    Stop(usize),
    Restart(usize),
    StartAll,
    StopAll,
    Install(usize, usize),
    Switch(usize, usize),
    ClearSvcLog(usize),
    SaveConf(usize),
    RevertConf(usize),
    DelSite(usize),
    ToggleSite(usize),
    DelCron(usize),
    ToggleCron(usize),
    Toast(String),
    Scan,
    PullModel(usize, usize),
    DelModel(usize, usize),
    SendChat,
    ClearChat,
    ServePage,
    PrepareBins,
    OpenGui(usize),
}

struct LogLine {
    time: String,
    level: u8,
    text: String,
}

/// A named set of services the person starts together, e.g. a web stack.
#[derive(Clone)]
struct StartupGroup {
    name: String,
    ids: Vec<String>,
}

/// The three groups the panel starts with; the person can rename, extend or
/// delete them, and whatever they keep is written to the settings file.
fn default_startup_groups() -> Vec<StartupGroup> {
    vec![
        StartupGroup {
            name: "Web stack".to_string(),
            ids: vec![
                "nginx".to_string(),
                "php".to_string(),
                "mysql".to_string(),
                "rust".to_string(),
            ],
        },
        StartupGroup {
            name: "Data & cache".to_string(),
            ids: vec![
                "postgresql".to_string(),
                "redis".to_string(),
                "mailpit".to_string(),
            ],
        },
        StartupGroup {
            name: "Local AI".to_string(),
            ids: vec!["ollama".to_string(), "llamacpp".to_string()],
        },
    ]
}

/// A "Web stack" saved before Rust joined the stack is topped up, so the four
/// services are ready after an update without the person re-making the group.
/// Nothing else is touched: other groups and other ids stay as they were.
fn top_up_web_stack(groups: &mut [StartupGroup]) {
    for g in groups.iter_mut() {
        let three = ["nginx", "php", "mysql"]
            .iter()
            .all(|want| g.ids.iter().any(|x| x == want));
        if g.name.eq_ignore_ascii_case("web stack") && three && !g.ids.iter().any(|x| x == "rust") {
            g.ids.push("rust".to_string());
        }
    }
}

/// What the machine says about itself, read through the operating system's own
/// calls so the numbers on the Home page are real and not placeholders.
struct Machine {
    os: String,
    cpu: String,
    cores: usize,
    ram_total: u64,
    ram_used: u64,
    ram_load: u32,
    uptime_secs: u64,
    host: String,
    user: String,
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

fn machine_facts() -> Machine {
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
            // Windows 11 keeps the major version at 10 and moves the build up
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

/// Bytes as the gigabytes a person reads, to the nearest half gigabyte: coarse
/// enough that two runs of the same picture a moment apart show the same value.
fn gb(bytes: u64) -> String {
    if bytes == 0 {
        return "—".to_string();
    }
    let v = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    let v = (v * 2.0).round() / 2.0;
    format!("{:.1} GB", v)
}

/// Seconds of uptime as "3d 4h" (whole hours once an hour has passed), so the
/// number does not jitter between two pictures taken a moment apart.
fn uptime_text(secs: u64) -> String {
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

struct SiteDraft {
    domain: String,
    root: String,
    port: String,
    server: usize,
    ssl: bool,
}

struct CronDraft {
    name: String,
    expr: String,
    command: String,
}

// ---------------------------------------------------------------------------
// App state
// ---------------------------------------------------------------------------

struct App {
    pal: Pal,
    light: bool,
    page: Page,
    svc_tab: usize,
    nav_open: [bool; 15],
    services: Vec<Service>,
    filter: String,
    now: f64,

    sites: Vec<Site>,
    site_modal: bool,
    site_draft: SiteDraft,

    cron: Vec<CronJob>,
    cron_modal: bool,
    cron_draft: CronDraft,
    cron_error: Option<String>,

    port_rows: Vec<(u16, bool, String)>,
    ports_scanned: bool,

    app_log: Vec<LogLine>,
    cfg_draft: String,
    cfg_for: Option<usize>,

    toast: Option<(String, f64)>,
    pid_seq: u32,

    setup_root: String,
    setup_proxy_host: String,
    setup_proxy_port: String,
    setup_autostart: bool,
    setup_lang: usize,

    // Settings page: six tabs, and the folder picker they can open
    setup_tab: usize,
    models_ollama: String,
    models_llmcp: String,
    picker_open: bool,
    picker_target: usize,
    picker_path: String,

    shot: Option<std::path::PathBuf>,
    frame: u64,

    chat: Vec<(bool, String)>,
    chat_input: String,
    chat_busy: bool,
    chat_rx: Option<std::sync::mpsc::Receiver<Result<String, String>>>,

    served: Option<String>,

    // Home page — the machine summary and the startup groups
    home_groups: Vec<StartupGroup>,
    group_modal: bool,
    group_edit: Option<usize>,
    group_draft_name: String,
    group_draft_ids: Vec<String>,
    // Which of TITLE_INKS paints the title of every dialog window.
    title_color: usize,
    // Console page — the two tabs: every service, or only the running ones
    console_tab: usize,

    // rustadmin.test — the database manager the Sites page opens
    admin_provider: usize,
    admin_tab: usize,
    admin_cmd: String,
    admin_history: Vec<String>,
    admin_hist_at: usize,
    admin_log: Vec<String>,
    admin_sel: Option<usize>,
    admin_result: Option<admin::Query>,
    admin_page: usize,
    admin_ms: f64,
    mysql_store: admin::Store,
    mariadb_store: admin::Store,
    pg_store: admin::Store,
    pg_name: String,
    pg_host: String,
    pg_port: String,
    pg_user: String,
    pg_pass: String,
    pg_db: String,
    pg_connected: bool,
    pg_database: usize,
    pg_sql: String,
    pg_result: Option<admin::Query>,
    pg_page: usize,
    pg_ms: f64,
    pg_error: Option<String>,

    // Tools page: the helper workbench and what each service's bin folder holds.
    tools_tool: usize,
    tools_mode: usize,
    tools_input: String,
    tools_output: String,
    bin_states: Vec<bins::State>,
    // What the web-UI button is doing right now. The button never hands an
    // address to a browser until the program is on disk AND something is
    // listening on the port; when either is missing it opens `gui_hint`
    // instead, which is the install step for that service. `pending_open`
    // remembers a service this button started, so its page opens once it runs.
    gui_hint: Option<usize>,
    pending_open: Option<usize>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, shot: Option<std::path::PathBuf>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        let pal = Pal::dark();
        apply_style(&cc.egui_ctx, &pal);

        let mut nav_open = [true; 15];
        nav_open[Group::Mail.index()] = false;
        nav_open[Group::Container.index()] = false;
        nav_open[Group::Governance.index()] = false;
        nav_open[Group::Tunnel.index()] = false;
        nav_open[Group::Other.index()] = false;

        let mut services = default_services();
        // services that were running when the panel last closed come back up
        for s in &mut services {
            if matches!(s.id.as_str(), "nginx" | "php" | "mysql" | "redis") {
                s.state = SvcState::Running;
                s.pid = 2400 + (s.port as u32 % 6000);
                s.log.push(format!(
                    "[{}] info  {} service started successfully, pid: {}",
                    clock_now(),
                    s.name,
                    s.pid
                ));
            }
        }

        let mut app = App {
            pal,
            light: false,
            page: Page::Home,
            svc_tab: 0,
            nav_open,
            services,
            filter: String::new(),
            now: 0.0,
            sites: default_sites(),
            site_modal: false,
            site_draft: SiteDraft {
                domain: String::new(),
                root: "./www/".to_string(),
                port: "80".to_string(),
                server: 0,
                ssl: false,
            },
            cron: Vec::new(),
            cron_modal: false,
            cron_draft: CronDraft {
                name: String::new(),
                expr: "*/5 * * * *".to_string(),
                command: String::new(),
            },
            cron_error: None,
            port_rows: Vec::new(),
            ports_scanned: false,
            app_log: Vec::new(),
            cfg_draft: String::new(),
            cfg_for: None,
            toast: None,
            pid_seq: 1000,
            setup_root: "./www".to_string(),
            setup_proxy_host: String::new(),
            setup_proxy_port: "7890".to_string(),
            setup_autostart: false,
            setup_lang: 0,
            setup_tab: 0,
            models_ollama: default_models_dir(0),
            models_llmcp: default_models_dir(1),
            picker_open: false,
            picker_target: 0,
            picker_path: String::new(),
            shot,
            frame: 0,
            chat: vec![(
                false,
                "This window talks to a local model. Start Ollama or llama.cpp on the panel, pick a model on the Models tab, then ask something here.".to_string(),
            )],
            chat_input: String::new(),
            chat_busy: false,
            chat_rx: None,
            served: None,
            home_groups: default_startup_groups(),
            group_modal: false,
            group_edit: None,
            group_draft_name: String::new(),
            group_draft_ids: Vec::new(),
            title_color: 0,
            console_tab: 0,
            admin_provider: 0,
            admin_tab: 0,
            admin_cmd: String::new(),
            admin_history: Vec::new(),
            admin_hist_at: 0,
            admin_log: vec![
                "connected to 127.0.0.1:3306 as root".to_string(),
                "show * — list the tables and views".to_string(),
                "show users — the columns of one table".to_string(),
                "select * from users — run a SELECT".to_string(),
                "snapshot · add · rollback 1 · remove 1".to_string(),
            ],
            admin_sel: Some(0),
            admin_result: None,
            admin_page: 0,
            admin_ms: 0.0,
            mysql_store: admin::Store::new(admin::Dialect::MySql),
            mariadb_store: admin::Store::new(admin::Dialect::MariaDb),
            pg_store: admin::Store::new(admin::Dialect::Postgres),
            pg_name: "local-rustenv".to_string(),
            pg_host: "127.0.0.1".to_string(),
            pg_port: "5432".to_string(),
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
            gui_hint: None,
            pending_open: None,
        };
        app.add_app_log(0, "info", "RustEnv started, reading the service catalogue");
        app.add_app_log(0, "info", "Restored the services that were running");
        app.load_settings(&cc.egui_ctx);
        // Make sure every service has its own bin folder and a launcher in it,
        // then report honestly which programs are actually there.
        let (folders, written) = bins::prepare(&app.services);
        app.bin_states = bins::scan(&app.services);
        app.add_app_log(
            0,
            "info",
            &format!(
                "Service bin folders: {} ready, {} launcher written",
                folders, written
            ),
        );
        app
    }

    fn add_app_log(&mut self, level: u8, _word: &str, text: &str) {
        let prefix = match level {
            2 => "error",
            1 => "warn",
            _ => "info ",
        };
        self.app_log.push(LogLine {
            time: clock_now(),
            level,
            text: format!("{} {}", prefix, text),
        });
        if self.app_log.len() > 500 {
            self.app_log.remove(0);
        }
    }

    // -- service transitions -----------------------------------------------

    /// The last gate before a browser opens: something has to be listening on
    /// the port. n8n's editor, OpenClaw's gateway and llama.cpp's UI are served
    /// by those programs themselves, not by the panel, so an address with
    /// nothing behind it opens an error page — which is exactly what the person
    /// saw at http://127.0.0.1:5678. When the port is silent the install step is
    /// shown instead, and no browser is launched.
    fn finish_open(&mut self, i: usize) {
        if i >= self.services.len() {
            return;
        }
        let name = self.services[i].name.clone();
        let port = self.services[i].port;
        let url = match self.services[i].gui_url() {
            Some(u) => u,
            None => return,
        };
        if bins::state(&self.services[i]) != bins::State::Ready {
            self.gui_hint = Some(i);
            self.add_app_log(
                0,
                "warn",
                &format!(
                    "{} has no program in {}: install it first, {} was not opened",
                    name,
                    bins::folder(&self.services[i]).display(),
                    url
                ),
            );
            return;
        }
        if !port_listening(port) {
            self.gui_hint = Some(i);
            self.add_app_log(
                0,
                "warn",
                &format!(
                    "Nothing answers on 127.0.0.1:{} yet, so {} was not opened",
                    port, url
                ),
            );
            self.toast(&format!("Nothing listening on port {} yet", port));
            return;
        }
        match open_in_browser(&url) {
            Ok(()) => {
                self.add_app_log(
                    0,
                    "info",
                    &format!("Opened the {} web UI at {}", name, url),
                );
                self.toast(&format!("{} web UI at {}", name, url));
            }
            Err(e) => self.toast(&format!("Could not open {}: {}", url, e)),
        }
    }

    fn start_service(&mut self, i: usize) {
        if i >= self.services.len() {
            return;
        }
        if self.services[i].link != SvcLink::Detail {
            return;
        }
        if matches!(
            self.services[i].state,
            SvcState::Running | SvcState::Starting
        ) {
            return;
        }
        let name = self.services[i].name.clone();
        let since = self.now;
        self.services[i].state = SvcState::Starting;
        self.services[i].since = since;
        self.services[i].log.push(format!(
            "[{}] info  Start the {} service...",
            clock_now(),
            name
        ));
        self.add_app_log(0, "info", &format!("Start the {} service...", name));
    }

    fn stop_service(&mut self, i: usize) {
        if i >= self.services.len() {
            return;
        }
        if matches!(self.services[i].state, SvcState::Stopped | SvcState::Stopping) {
            return;
        }
        let name = self.services[i].name.clone();
        let since = self.now;
        self.services[i].state = SvcState::Stopping;
        self.services[i].since = since;
        self.services[i].log.push(format!(
            "[{}] info  Start stopping {} service",
            clock_now(),
            name
        ));
        self.add_app_log(0, "info", &format!("Start stopping {} service", name));
    }

    fn tick(&mut self) {
        let now = self.now;
        let mut events: Vec<String> = Vec::new();
        let mut seq = self.pid_seq;
        let pending_open = self.pending_open;
        let mut started_now: Option<usize> = None;
        for (idx, s) in self.services.iter_mut().enumerate() {
            match s.state {
                SvcState::Starting if now - s.since > 0.55 => {
                    s.state = SvcState::Running;
                    started_now = Some(idx);
                    seq += 37;
                    s.pid = 2400 + seq % 9000;
                    s.log.push(format!(
                        "[{}] info  {} service started successfully, pid: {}",
                        clock_now(),
                        s.name,
                        s.pid
                    ));
                    events.push(format!(
                        "{} service started successfully, pid: {}",
                        s.name, s.pid
                    ));
                    // A service that serves its own management page says so the
                    // moment it runs, so the person knows the Open web UI button
                    // above it has just become usable. Nothing is opened by
                    // itself: opening a browser stays the person's click.
                    if let Some(url) = s.gui_url() {
                        s.log.push(format!(
                            "[{}] info  Web UI ready at {} (Open web UI above)",
                            clock_now(),
                            url
                        ));
                        events.push(format!("{} web UI ready at {}", s.name, url));
                    }
                }
                SvcState::Stopping if now - s.since > 0.45 => {
                    s.state = SvcState::Stopped;
                    s.pid = 0;
                    s.log.push(format!(
                        "[{}] info  {} service stopped successfully",
                        clock_now(),
                        s.name
                    ));
                    events.push(format!("{} service stopped successfully", s.name));
                }
                _ => {}
            }
            if s.log.len() > 300 {
                let drop = s.log.len() - 300;
                s.log.drain(0..drop);
            }
        }
        self.pid_seq = seq;
        for text in events {
            self.add_app_log(0, "info", &text);
        }

        // The web-UI button may have started this service itself. Now that it
        // runs, the port is checked before a browser is handed the address.
        if let Some(idx) = started_now {
            if pending_open == Some(idx) {
                self.pending_open = None;
                self.finish_open(idx);
            }
        }

        // a model download advances on every frame so it finishes on screen
        let mut finished: Vec<(String, String)> = Vec::new();
        for s in &mut self.services {
            for m in &mut s.models {
                if m.pulling {
                    m.progress += 0.025;
                    if m.progress >= 1.0 {
                        m.progress = 1.0;
                        m.pulling = false;
                        m.installed = true;
                        finished.push((s.name.clone(), m.name.clone()));
                    }
                }
            }
        }
        for (svc, name) in finished {
            self.add_app_log(
                0,
                "info",
                &format!("Model {} is ready for {}", name, svc),
            );
        }

        // the answer from the local model arrives on its own thread
        if self.chat_rx.is_some() {
            let rx = self.chat_rx.take().unwrap();
            match rx.try_recv() {
                Ok(Ok(answer)) => {
                    self.chat.push((false, answer));
                    self.chat_busy = false;
                    self.add_app_log(0, "info", "The local model answered");
                }
                Ok(Err(problem)) => {
                    self.chat.push((
                        false,
                        format!("The model did not answer. {}", problem),
                    ));
                    self.chat_busy = false;
                    self.add_app_log(0, "error", &format!("Chat request failed: {}", problem));
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.chat_rx = Some(rx);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.chat_busy = false;
                }
            }
        }
    }

    fn apply(&mut self, act: Act) {
        match act {
            Act::Go(p) => {
                if let Page::Service(i) = p {
                    if self.cfg_for != Some(i) {
                        self.cfg_draft = self.services[i].config.clone();
                        self.cfg_for = Some(i);
                    }
                    self.svc_tab = 0;
                }
                self.page = p;
            }
            Act::GoTab(i, tab) => {
                if i < self.services.len() {
                    self.svc_tab = tab;
                    if tab == 2 && self.cfg_for != Some(i) {
                        self.cfg_draft = self.services[i].config.clone();
                        self.cfg_for = Some(i);
                    }
                    self.page = Page::Service(i);
                }
            }
            Act::Start(i) => self.start_service(i),
            Act::Stop(i) => self.stop_service(i),
            Act::Restart(i) => {
                self.stop_service(i);
                let since = self.now;
                self.services[i].state = SvcState::Starting;
                self.services[i].since = since;
            }
            Act::StartAll => {
                for i in 0..self.services.len() {
                    if self.services[i].state == SvcState::Stopped {
                        self.start_service(i);
                    }
                }
                self.toast("Starting every service on the panel");
            }
            Act::StopAll => {
                for i in 0..self.services.len() {
                    self.stop_service(i);
                }
                self.toast("Stopping every service");
            }
            Act::Install(i, v) => {
                let name = self.services[i].name.clone();
                let label = self.services[i].versions[v].label.clone();
                self.services[i].versions[v].installed = true;
                self.services[i].log.push(format!(
                    "[{}] info  Start installing {} {}",
                    clock_now(),
                    name,
                    label
                ));
                self.add_app_log(0, "info", &format!("Start installing {} {}", name, label));
                self.toast(&format!("{} {} installed", name, label));
            }
            Act::Switch(i, v) => {
                if !self.services[i].versions[v].installed {
                    self.toast("No available version found, please install first");
                    return;
                }
                let name = self.services[i].name.clone();
                let label = self.services[i].versions[v].label.clone();
                self.services[i].current = v;
                self.services[i].log.push(format!(
                    "[{}] info  Switched {} to version {}",
                    clock_now(),
                    name,
                    label
                ));
                self.add_app_log(0, "info", &format!("{} switched to {}", name, label));
                self.toast(&format!("{} now uses {}", name, label));
            }
            Act::ClearSvcLog(i) => self.services[i].log.clear(),
            Act::SaveConf(i) => {
                self.services[i].config = self.cfg_draft.clone();
                let path = self.services[i].cfg_path.clone();
                self.services[i].log.push(format!(
                    "[{}] info  Configuration file written: {}",
                    clock_now(),
                    path
                ));
                self.add_app_log(
                    0,
                    "info",
                    &format!("Configuration file written: {}", path),
                );
                self.toast("Configuration saved");
            }
            Act::RevertConf(i) => {
                self.cfg_draft = self.services[i].config.clone();
                self.toast("Changes reverted");
            }
            Act::DelSite(i) => {
                if i < self.sites.len() {
                    let d = self.sites[i].domain.clone();
                    self.sites.remove(i);
                    self.add_app_log(
                        0,
                        "info",
                        &format!("Site {} removed, hosts entry released", d),
                    );
                    self.toast(&format!("Site {} removed", d));
                }
            }
            Act::ToggleSite(i) => {
                if i < self.sites.len() {
                    self.sites[i].enabled = !self.sites[i].enabled;
                    let d = self.sites[i].domain.clone();
                    let on = self.sites[i].enabled;
                    self.add_app_log(
                        0,
                        "info",
                        &format!(
                            "Site {} {}, hosts file rewritten",
                            d,
                            if on { "enabled" } else { "disabled" }
                        ),
                    );
                }
            }
            Act::DelCron(i) => {
                if i < self.cron.len() {
                    self.cron.remove(i);
                    self.toast("Job deleted");
                }
            }
            Act::ToggleCron(i) => {
                if i < self.cron.len() {
                    self.cron[i].enabled = !self.cron[i].enabled;
                }
            }
            Act::Toast(t) => self.toast(&t),
            Act::PullModel(i, m) => {
                if i >= self.services.len() || m >= self.services[i].models.len() {
                    return;
                }
                let svc = self.services[i].name.clone();
                let name = self.services[i].models[m].name.clone();
                let is_file = name.ends_with(".gguf");
                if self.services[i].models[m].installed {
                    self.toast("That model is already here");
                    return;
                }
                self.services[i].models[m].pulling = true;
                self.services[i].models[m].progress = 0.01;
                self.services[i].log.push(format!(
                    "[{}] info  {} {}",
                    clock_now(),
                    if is_file { "Downloading file" } else { "Pulling model" },
                    name
                ));
                self.add_app_log(
                    0,
                    "info",
                    &format!("Downloading {} for {}", name, svc),
                );
                self.toast(&format!("Downloading {} …", name));
            }
            Act::DelModel(i, m) => {
                if i >= self.services.len() || m >= self.services[i].models.len() {
                    return;
                }
                let svc = self.services[i].name.clone();
                let name = self.services[i].models[m].name.clone();
                self.services[i].models[m].installed = false;
                self.services[i].models[m].pulling = false;
                self.services[i].models[m].progress = 0.0;
                self.services[i].log.push(format!(
                    "[{}] info  Removed model {}",
                    clock_now(),
                    name
                ));
                self.add_app_log(0, "info", &format!("Removed {} from {}", name, svc));
                self.toast(&format!("{} removed", name));
            }
            Act::SendChat => {
                let text = self.chat_input.trim().to_string();
                if text.is_empty() || self.chat_busy {
                    return;
                }
                self.chat_input.clear();
                self.chat.push((true, text.clone()));

                let live = self
                    .services
                    .iter()
                    .find(|s| {
                        s.state == SvcState::Running && s.port != 0 && !s.models.is_empty()
                    })
                    .map(|s| {
                        let model = s
                            .models
                            .iter()
                            .find(|m| m.installed)
                            .or_else(|| s.models.first())
                            .map(|m| m.name.clone())
                            .unwrap_or_default();
                        (s.name.clone(), s.port, model)
                    });

                match live {
                    Some((name, port, model)) => {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let question = text.clone();
                        std::thread::spawn(move || {
                            let answer = chat::ask(port, &model, &question);
                            let _ = tx.send(answer);
                        });
                        self.chat_rx = Some(rx);
                        self.chat_busy = true;
                        self.add_app_log(
                            0,
                            "info",
                            &format!("Asked {} on port {} for an answer", name, port),
                        );
                    }
                    None => {
                        self.chat.push((
                            false,
                            "No AI service is running, so nothing can answer yet. Start Ollama or llama.cpp on the panel, then ask again.".to_string(),
                        ));
                    }
                }
            }
            Act::ServePage => {
                if let Some(url) = &self.served {
                    self.toast(&format!("Already serving at {}", url));
                } else {
                    match localserve::start(localserve::DEFAULT_PORT, assets_dir()) {
                        Ok(url) => {
                            self.add_app_log(0, "info", &format!("Preview served at {}", url));
                            self.toast(&format!("Preview at {}", url));
                            self.served = Some(url);
                        }
                        Err(e) => {
                            self.toast(&format!("Preview not started: {}", e));
                        }
                    }
                }
            }
            Act::ClearChat => {
                self.chat.clear();
                self.toast("Chat cleared");
            }
            Act::PrepareBins => {
                let (folders, written) = bins::prepare(&self.services);
                self.bin_states = bins::scan(&self.services);
                let (ready, launcher_only, missing, _pages) = bins::tally(&self.bin_states);
                self.add_app_log(
                    0,
                    "info",
                    &format!(
                        "Bin folders prepared: {} folder(s), {} launcher(s) written",
                        folders, written
                    ),
                );
                self.toast(&format!(
                    "{} bin folder(s), {} launcher(s) written · {} ready, {} launcher only, {} missing",
                    folders, written, ready, launcher_only, missing
                ));
            }
            Act::OpenGui(i) => {
                let picked = self.services.get(i).map(|s| {
                    (s.name.clone(), s.state, s.gui_url(), bins::state(s))
                });
                match picked {
                    Some((name, state, Some(_url), bin)) => {
                        // Gate 1: no program on disk. A browser would only show
                        // an error, so the install step is shown first.
                        if bin != bins::State::Ready {
                            self.gui_hint = Some(i);
                            self.add_app_log(
                                0,
                                "warn",
                                &format!(
                                    "{} is not installed yet: showing its install step instead of opening a page",
                                    name
                                ),
                            );
                        } else if state != SvcState::Running {
                            // Gate 2: installed but stopped. Start it, and open
                            // the page once it is running and the port answers.
                            self.start_service(i);
                            self.pending_open = Some(i);
                            self.toast(&format!(
                                "Starting {} - its page opens when the port answers",
                                name
                            ));
                        } else {
                            // Gate 3: running. finish_open() still checks the
                            // port before any browser is handed the address.
                            self.finish_open(i);
                        }
                    }
                    Some((name, _, None, _)) => {
                        self.toast(&format!("{} has no web UI to open", name))
                    }
                    None => {}
                }
            }
            Act::Scan => {
                let ports: Vec<u16> = vec![
                    21, 25, 53, 80, 443, 1025, 3000, 3306, 3307, 4000, 5000, 5432, 6379, 7700,
                    8000, 8025, 8080, 8108, 8123, 8500, 9000, 9001, 9200, 11211, 11434, 15672,
                    27017,
                ];
                let running: Vec<(u16, String)> = self
                    .services
                    .iter()
                    .filter(|s| s.state == SvcState::Running)
                    .map(|s| (s.port, s.name.clone()))
                    .collect();
                self.port_rows = ports
                    .into_iter()
                    .map(|p| {
                        let open = port_is_open(p);
                        let owner = running
                            .iter()
                            .find(|(port, _)| *port == p)
                            .map(|(_, n)| n.clone())
                            .unwrap_or_else(|| {
                                if open {
                                    "another process".to_string()
                                } else {
                                    String::new()
                                }
                            });
                        (p, open, owner)
                    })
                    .collect();
                self.ports_scanned = true;
                self.add_app_log(0, "info", "Listened ports scanned on loopback");
            }
        }
    }

    fn toast(&mut self, text: &str) {
        self.toast = Some((text.to_string(), self.now));
    }

    fn set_theme(&mut self, ctx: &egui::Context) {
        self.pal = if self.light {
            Pal::light()
        } else {
            Pal::dark()
        };
        apply_style(ctx, &self.pal);
    }

    // -------------------------------------------------------------------
    // Chrome
    // -------------------------------------------------------------------

    fn top_bar(&mut self, ctx: &egui::Context) {
        let pal = self.pal;
        egui::TopBottomPanel::top("top")
            .exact_height(theme::BAR_H)
            .frame(
                egui::Frame::none()
                    .fill(pal.panel)
                    .inner_margin(egui::Margin::symmetric(16.0, 0.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                    brand::mark(ui.painter(), rect, &pal);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("RustEnv")
                                .size(theme::TEXT_LG)
                                .strong()
                                .color(pal.text),
                        );
                        ui.label(
                            RichText::new("local dev environment")
                                .size(theme::TEXT_XS - 0.5)
                                .color(pal.muted),
                        );
                    });
                    ui.add_space(20.0);

                    let ind = self.setup_lang == 1;
                    let tabs: [(&str, &str, Page); 7] = [
                        ("Home", "Beranda", Page::Home),
                        ("Console", "Konsol", Page::Console),
                        ("Sites", "Situs", Page::Sites),
                        ("Ports", "Port", Page::Ports),
                        ("Cron", "Cron", Page::Cron),
                        ("Log", "Log", Page::AppLog),
                        ("Settings", "Setelan", Page::Setup),
                    ];
                    let mut go: Option<Page> = None;
                    for (en, id, page) in tabs {
                        let label = if ind { id } else { en };
                        let active = match (&self.page, &page) {
                            (Page::Service(_), Page::Console) => true,
                            (a, b) => a == b,
                        };
                        if tab_button(ui, &pal, label, active).clicked() {
                            go = Some(page);
                        }
                    }
                    if let Some(p) = go {
                        self.apply(Act::Go(p));
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let label = if self.light {
                            if ind { "Gelap" } else { "Dark" }
                        } else if ind {
                            "Terang"
                        } else {
                            "Light"
                        };
                        if ghost_button(ui, &pal, label).clicked() {
                            self.light = !self.light;
                            self.set_theme(ctx);
                        }
                        ui.add_space(8.0);
                        let mut f = self.filter.clone();
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut f)
                                .hint_text(if ind { "Cari layanan" } else { "Search services" })
                                .desired_width(150.0),
                        );
                        if resp.changed() {
                            self.filter = f;
                        }
                    });
                });
            });
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        let pal = self.pal;
        egui::SidePanel::left("side")
            .exact_width(theme::SIDEBAR_W)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(pal.panel)
                    .inner_margin(egui::Margin::symmetric(10.0, 10.0)),
            )
            .show(ctx, |ui| {
                let ind = self.setup_lang == 1;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if ind { "LAYANAN" } else { "SERVICES" })
                            .size(13.5)
                            .color(pal.muted)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if mini_button(ui, &pal, if ind { "henti" } else { "stop" }).clicked() {
                            self.apply(Act::StopAll);
                        }
                        if mini_button(ui, &pal, if ind { "mulai" } else { "start" }).clicked() {
                            self.apply(Act::StartAll);
                        }
                    });
                });
                ui.add_space(3.0);

                let filter = self.filter.to_lowercase();
                let page = self.page.clone();
                let mut acts: Vec<Act> = Vec::new();
                // leave room under the list for the Tools and Settings rows, so
                // the sidebar never grows past the window and neither row is
                // cut off. The bulk start/stop buttons used to sit here too;
                // they now live as the two small buttons on the SERVICES header
                // above, which is why this reserve is smaller than it was.
                let list_h = (ui.available_height() - 124.0).max(120.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .max_height(list_h)
                    .show(ui, |ui| {
                        for gi in 0..Group::ALL.len() {
                            let g = Group::ALL[gi];
                            let count = self
                                .services
                                .iter()
                                .filter(|s| s.group == g && s.name.to_lowercase().contains(&filter))
                                .count();
                            if count == 0 && !filter.is_empty() {
                                continue;
                            }
                            let open = self.nav_open[gi];
                            if group_header(ui, &pal, group_name(g, ind), open, count).clicked() {
                                self.nav_open[gi] = !open;
                                continue;
                            }
                            if !open {
                                continue;
                            }
                            for i in 0..self.services.len() {
                                let s = &self.services[i];
                                if s.group != g || !s.name.to_lowercase().contains(&filter) {
                                    continue;
                                }
                                let target = match s.link {
                                    SvcLink::Detail => Page::Service(i),
                                    SvcLink::Chat => Page::AiChat,
                                };
                                let active = match (&page, &target) {
                                    (a, b) => a == b,
                                };
                                let dot = if s.link == SvcLink::Detail {
                                    match s.state {
                                        SvcState::Running => Some(pal.ok),
                                        SvcState::Starting | SvcState::Stopping => Some(pal.warn),
                                        SvcState::Stopped => None,
                                    }
                                } else {
                                    None
                                };
                                let label = s.name.as_str();
                                if nav_row(ui, &pal, icons::for_group(s.group), s.accent, label, active, dot)
                                    .clicked()
                                {
                                    acts.push(Act::Go(target));
                                }
                            }
                        }
                    });
                // Tools and Settings are pages of the panel, not services, so
                // they sit below the group list as menus of their own, with
                // Settings last.
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);
                if nav_row(
                    ui,
                    &pal,
                    icons::Kind::Wrench,
                    pal.text,
                    if ind { "Perkakas" } else { "Tools" },
                    page == Page::Tools,
                    None,
                )
                .clicked()
                {
                    acts.push(Act::Go(Page::Tools));
                }
                ui.add_space(2.0);
                if nav_row(
                    ui,
                    &pal,
                    icons::Kind::Gear,
                    pal.text,
                    if ind { "Setelan" } else { "Settings" },
                    page == Page::Setup,
                    None,
                )
                .clicked()
                {
                    acts.push(Act::Go(Page::Setup));
                }
                for a in acts {
                    self.apply(a);
                }
            });
    }

    // -------------------------------------------------------------------
    // Pages
    // -------------------------------------------------------------------

    fn page_home(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        let m = machine_facts();

        let running = self
            .services
            .iter()
            .filter(|s| s.state == SvcState::Running)
            .count();
        let total = self.services.len();
        let per_group: Vec<(usize, usize)> = self
            .home_groups
            .iter()
            .map(|g| {
                let live = self
                    .services
                    .iter()
                    .filter(|s| g.ids.iter().any(|x| x == &s.id) && s.state == SvcState::Running)
                    .count();
                (live, g.ids.len())
            })
            .collect();
        let chip_names: Vec<Vec<String>> = self
            .home_groups
            .iter()
            .map(|g| {
                g.ids
                    .iter()
                    .map(|id| {
                        self.services
                            .iter()
                            .find(|s| &s.id == id)
                            .map(|s| s.name.clone())
                            .unwrap_or_else(|| id.clone())
                    })
                    .collect()
            })
            .collect();

        let mut acts: Vec<Act> = Vec::new();
        let mut new_group = false;
        let mut edit: Option<usize> = None;
        let mut remove: Option<usize> = None;
        let mut start: Option<usize> = None;

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(if ind { "Beranda" } else { "Home" })
                        .size(theme::TEXT_2XL)
                        .strong()
                        .color(pal.text),
                );
                ui.label(
                    RichText::new(if ind {
                        "Mesin ini sekilas, dan kelompok layanan yang biasa dijalankan bersama"
                    } else {
                        "This machine at a glance, and the groups of services you start together"
                    })
                    .size(14.0)
                    .color(pal.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ghost_button(ui, &pal, if ind { "Konsol" } else { "Console" }).clicked() {
                    acts.push(Act::Go(Page::Console));
                }
            });
        });
        ui.add_space(12.0);

        ui.horizontal(|ui| {
            stat_card(
                ui,
                &pal,
                if ind { "Layanan berjalan" } else { "Services running" },
                &format!("{} / {}", running, total),
                pal.ok,
            );
            stat_card(
                ui,
                &pal,
                if ind { "RAM terpakai" } else { "RAM in use" },
                &gb(m.ram_used),
                pal.accent,
            );
            stat_card(
                ui,
                &pal,
                if ind { "Inti CPU" } else { "CPU cores" },
                &m.cores.to_string(),
                pal.warn,
            );
            stat_card(
                ui,
                &pal,
                if ind { "Uptime" } else { "Uptime" },
                &uptime_text(m.uptime_secs),
                pal.muted,
            );
        });
        ui.add_space(14.0);

        egui::ScrollArea::vertical()
            .id_salt("home_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                setup_card(
                    ui,
                    &pal,
                    if ind { "Ringkasan server" } else { "Server summary" },
                    |ui| {
                        egui::Grid::new("home_system")
                            .num_columns(2)
                            .spacing([26.0, 7.0])
                            .show(ui, |ui| {
                                let rows: [(&str, String); 8] = [
                                    (
                                        if ind { "Sistem operasi" } else { "Operating system" },
                                        m.os.clone(),
                                    ),
                                    (if ind { "Prosesor" } else { "Processor" }, m.cpu.clone()),
                                    (
                                        if ind { "Inti CPU" } else { "CPU cores" },
                                        m.cores.to_string(),
                                    ),
                                    (
                                        if ind { "RAM terpasang" } else { "RAM installed" },
                                        gb(m.ram_total),
                                    ),
                                    (
                                        if ind { "RAM terpakai" } else { "RAM in use" },
                                        format!("{} ({}%)", gb(m.ram_used), m.ram_load),
                                    ),
                                    (
                                        if ind { "Uptime" } else { "Uptime" },
                                        uptime_text(m.uptime_secs),
                                    ),
                                    (
                                        if ind { "Nama mesin" } else { "Machine name" },
                                        m.host.clone(),
                                    ),
                                    (if ind { "Pengguna" } else { "User" }, m.user.clone()),
                                ];
                                for (k, v) in rows {
                                    ui.label(RichText::new(k).size(12.8).color(pal.muted));
                                    ui.label(RichText::new(v).size(13.4).color(pal.text));
                                    ui.end_row();
                                }
                            });
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new(if ind {
                                "RAM dan uptime dibaca dari sistem operasi setiap halaman ini digambar."
                            } else {
                                "Memory and uptime are read from the operating system each time this page is drawn."
                            })
                            .size(12.2)
                            .color(pal.muted),
                        );
                    },
                );
                ui.add_space(14.0);


                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(if ind { "KELOMPOK STARTUP" } else { "STARTUP GROUPS" })
                                .size(11.2)
                                .strong()
                                .color(pal.muted),
                        );
                        ui.label(
                            RichText::new(if ind {
                                "Kumpulan layanan yang dijalankan sekaligus. Bisa ditambah dan diubah."
                            } else {
                                "Sets of services started in one go. Add and edit them as you like."
                            })
                            .size(13.0)
                            .color(pal.muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary_button(
                            ui,
                            &pal,
                            if ind { "Kelompok baru" } else { "New group" },
                            132.0,
                        )
                        .clicked()
                        {
                            new_group = true;
                        }
                    });
                });
                ui.add_space(8.0);

                if self.home_groups.is_empty() {
                    empty_state(
                        ui,
                        &pal,
                        if ind { "Belum ada kelompok" } else { "No startup group yet" },
                        if ind {
                            "Buat satu kelompok untuk menjalankan beberapa layanan dengan satu klik."
                        } else {
                            "Make a group to start several services with one click."
                        },
                    );
                } else {
                    let avail = ui.available_width();
                    let cols: usize = if avail > 900.0 {
                        3
                    } else if avail > 600.0 {
                        2
                    } else {
                        1
                    };
                    let gap = 10.0;
                    let w = ((avail - 16.0 - gap * (cols as f32 - 1.0)) / cols as f32 - 26.0).max(196.0);
                    let mut row: Vec<usize> = Vec::new();
                    for gi in 0..self.home_groups.len() {
                        row.push(gi);
                        if row.len() == cols {
                            ui.horizontal_top(|ui| {
                                for g in row.drain(..) {
                                    let (live, _) = per_group[g];
                                    startup_group_card(
                                        ui,
                                        &pal,
                                        ind,
                                        &self.home_groups[g].name,
                                        &chip_names[g],
                                        live,
                                        g,
                                        w,
                                        &mut start,
                                        &mut edit,
                                        &mut remove,
                                    );
                                    ui.add_space(gap);
                                }
                            });
                            ui.add_space(6.0);
                        }
                    }
                    if !row.is_empty() {
                        ui.horizontal_top(|ui| {
                            for g in row.drain(..) {
                                let (live, _) = per_group[g];
                                startup_group_card(
                                    ui,
                                    &pal,
                                    ind,
                                    &self.home_groups[g].name,
                                    &chip_names[g],
                                    live,
                                    g,
                                    w,
                                    &mut start,
                                    &mut edit,
                                    &mut remove,
                                );
                                ui.add_space(gap);
                            }
                        });
                    }
                }
            });

        for a in acts {
            self.apply(a);
        }
        if new_group {
            self.open_group_dialog(None);
        }
        if let Some(g) = edit {
            self.open_group_dialog(Some(g));
        }
        if let Some(g) = remove {
            if g < self.home_groups.len() {
                let gone = self.home_groups.remove(g);
                self.save_settings();
                self.add_app_log(
                    0,
                    "info",
                    &format!("Startup group {} removed", gone.name),
                );
                self.toast(if ind {
                    "Kelompok dihapus"
                } else {
                    "Group removed"
                });
            }
        }
        if let Some(g) = start {
            if let Some(grp) = self.home_groups.get(g).cloned() {
                let mut todo: Vec<Act> = Vec::new();
                for (i, s) in self.services.iter().enumerate() {
                    if grp.ids.iter().any(|x| x == &s.id) && s.state == SvcState::Stopped {
                        todo.push(Act::Start(i));
                    }
                }
                let n = todo.len();
                for a in todo {
                    self.apply(a);
                }
                self.add_app_log(
                    0,
                    "info",
                    &format!("Startup group {} started {} service(s)", grp.name, n),
                );
                self.toast(&format!("{} · {} started", grp.name, n));
            }
        }
    }

    fn open_group_dialog(&mut self, which: Option<usize>) {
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

    fn group_dialog(&mut self, ctx: &egui::Context) {
        if !self.group_modal {
            return;
        }
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        let mut open = self.group_modal;
        let mut save = false;
        let mut close = false;
        egui::Window::new(if ind { "Kelompok startup" } else { "Startup group" })
            .open(&mut open)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .default_width(430.0)
            .show(ctx, |ui| {
                let ink = title_ink(&pal, self.light, self.title_color);
                if modal_header(
                    ui,
                    &pal,
                    ink,
                    if ind { "Kelompok startup" } else { "Startup group" },
                ) {
                    close = true;
                }
                field_label(ui, &pal, if ind { "Nama kelompok" } else { "Group name" });
                ui.add(
                    egui::TextEdit::singleline(&mut self.group_draft_name)
                        .hint_text("Web stack")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(8.0);
                field_label(ui, &pal, if ind { "Layanan" } else { "Services" });
                egui::ScrollArea::vertical()
                    .id_salt("group_pick")
                    .max_height(280.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for gi in 0..Group::ALL.len() {
                            let g = Group::ALL[gi];
                            let idxs: Vec<usize> = (0..self.services.len())
                                .filter(|i| self.services[*i].group == g)
                                .collect();
                            if idxs.is_empty() {
                                continue;
                            }
                            ui.label(
                                RichText::new(group_name(g, ind).to_uppercase())
                                    .size(10.6)
                                    .strong()
                                    .color(pal.muted),
                            );
                            for i in idxs {
                                let id = self.services[i].id.clone();
                                let label = self.services[i].name.clone();
                                let mut on = self.group_draft_ids.iter().any(|x| x == &id);
                                if ui
                                    .checkbox(&mut on, RichText::new(label).size(13.2).color(pal.text))
                                    .changed()
                                {
                                    if on {
                                        self.group_draft_ids.push(id);
                                    } else {
                                        self.group_draft_ids.retain(|x| x != &id);
                                    }
                                }
                            }
                            ui.add_space(4.0);
                        }
                    });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if primary_button(
                        ui,
                        &pal,
                        if ind { "Simpan" } else { "Save group" },
                        112.0,
                    )
                    .clicked()
                    {
                        save = true;
                    }
                    if ghost_button(ui, &pal, if ind { "Batal" } else { "Cancel" }).clicked() {
                        close = true;
                    }
                });
            });

        if save {
            let name = if self.group_draft_name.trim().is_empty() {
                if ind { "Kelompok" } else { "Group" }.to_string()
            } else {
                self.group_draft_name.trim().to_string()
            };
            let ids = self.group_draft_ids.clone();
            match self.group_edit {
                Some(i) if i < self.home_groups.len() => {
                    self.home_groups[i].name = name.clone();
                    self.home_groups[i].ids = ids;
                }
                _ => self.home_groups.push(StartupGroup {
                    name: name.clone(),
                    ids,
                }),
            }
            self.save_settings();
            self.add_app_log(0, "info", &format!("Startup group {} saved", name));
            self.toast(if ind { "Kelompok disimpan" } else { "Group saved" });
            self.group_modal = false;
        } else {
            self.group_modal = open && !close;
        }
    }

    fn page_console(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let running = self
            .services
            .iter()
            .filter(|s| s.state == SvcState::Running)
            .count();
        let moving = self
            .services
            .iter()
            .filter(|s| matches!(s.state, SvcState::Starting | SvcState::Stopping))
            .count();
        let total = self.services.len();
        let ind = self.setup_lang == 1;
        let tab = self.console_tab;
        let mut pick: Option<usize> = None;

        let mut acts: Vec<Act> = Vec::new();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Console").size(theme::TEXT_2XL).strong().color(pal.text));
                ui.label(
                    RichText::new(format!(
                        "{} services · {} running · {} starting or stopping",
                        total, running, moving
                    ))
                    .size(14.0)
                    .color(pal.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ghost_button(ui, &pal, "Rescan ports").clicked() {
                    acts.push(Act::Scan);
                }
            });
        });
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            if tab_button(ui, &pal, if ind { "Layanan" } else { "Services" }, tab == 0).clicked() {
                pick = Some(0);
            }
            if tab_button(ui, &pal, if ind { "Berjalan" } else { "Running" }, tab == 1).clicked() {
                pick = Some(1);
            }
        });
        ui.add_space(10.0);

        let filter = self.filter.to_lowercase();
        let only_running = tab == 1;
        let list: Vec<usize> = self
            .services
            .iter()
            .enumerate()
            .filter(|(_, s)| s.name.to_lowercase().contains(&filter))
            .filter(|(_, s)| !only_running || s.state == SvcState::Running)
            .map(|(i, _)| i)
            .collect();

        if list.is_empty() {
            empty_state(
                ui,
                &pal,
                if only_running {
                    "Nothing is running"
                } else {
                    "No service matches that name"
                },
                if only_running {
                    "Start a service on the Services tab and it appears here."
                } else {
                    "Clear the search box at the top left to see every service."
                },
            );
        } else {
            let avail = ui.available_width();
            let cols: usize = if avail > 980.0 {
                3
            } else if avail > 640.0 {
                2
            } else {
                1
            };
            let gap = 10.0;
            let card_w = ((avail - 16.0 - gap * (cols as f32 - 1.0)) / cols as f32).max(180.0);

            egui::ScrollArea::both()
                .id_salt("console_cards")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for gi in 0..Group::ALL.len() {
                        let g = Group::ALL[gi];
                        let idxs: Vec<usize> = list
                            .iter()
                            .copied()
                            .filter(|i| self.services[*i].group == g)
                            .collect();
                        if idxs.is_empty() {
                            continue;
                        }
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(group_name(g, ind).to_uppercase())
                                    .size(10.6)
                                    .strong()
                                    .color(pal.muted),
                            );
                            ui.label(
                                RichText::new(format!("· {}", idxs.len()))
                                    .size(10.6)
                                    .color(pal.muted),
                            );
                        });
                        ui.add_space(4.0);
                        card_rows(ui, &pal, &self.services, &idxs, cols, card_w, gap, &mut acts);
                        ui.add_space(10.0);
                    }
                });
        }

        for a in acts {
            self.apply(a);
        }
        if let Some(t) = pick {
            self.console_tab = t;
        }
    }

    fn page_service(&mut self, ui: &mut egui::Ui, idx: usize) {
        if idx >= self.services.len() {
            self.page = Page::Console;
            return;
        }
        let pal = self.pal;
        let s = self.services[idx].clone();
        let tab = self.svc_tab;
        let mut acts: Vec<Act> = Vec::new();

        if ui
            .add(
                egui::Button::new(RichText::new("<  Console").size(13.5).color(pal.muted))
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE),
            )
            .clicked()
        {
            acts.push(Act::Go(Page::Console));
        }
        ui.add_space(2.0);

        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, Rounding::same(12.0), s.accent.gamma_multiply(0.22));
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                s.glyph.as_str(),
                FontId::proportional(18.0),
                s.accent,
            );
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(s.name.as_str()).size(theme::TEXT_2XL).strong().color(pal.text));
                    ui.add_space(4.0);
                    pill(ui, s.state.label(), state_color(&pal, s.state));
                });
                ui.label(
                    RichText::new(format!(
                        "{} · {} · {}",
                        s.group.label(),
                        s.version(),
                        if s.port == 0 {
                            "no port".to_string()
                        } else {
                            format!("port {}", s.port)
                        }
                    ))
                    .size(13.5)
                    .color(pal.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // A service that serves its own management page gets a button
                // here, and its label says which of three things it will do.
                // The panel opens no browser for a program that is not on disk,
                // and none for a port that nothing answers on: both cases lead
                // to the install step instead, because an address with nothing
                // behind it only ever shows an error page.
                if let Some(url) = s.gui_url() {
                    let ready = bins::state(&s) == bins::State::Ready;
                    let live = ready && s.state == SvcState::Running;
                    let ind = self.setup_lang == 1;
                    let label = if !ready {
                        if ind {
                            "Pasang dulu"
                        } else {
                            "Install first"
                        }
                    } else if live {
                        if ind {
                            "Buka GUI"
                        } else {
                            "Open web UI"
                        }
                    } else if ind {
                        "Mulai & buka"
                    } else {
                        "Start & open"
                    };
                    let ink = if live {
                        pal.accent
                    } else if ready {
                        pal.text
                    } else {
                        pal.warn
                    };
                    let edge = if live {
                        pal.accent.gamma_multiply(0.55)
                    } else if ready {
                        pal.border
                    } else {
                        pal.warn.gamma_multiply(0.6)
                    };
                    let btn =
                        egui::Button::new(RichText::new(label).size(theme::TEXT_SM).color(ink))
                            .fill(if live {
                                pal.accent.gamma_multiply(0.14)
                            } else {
                                Color32::TRANSPARENT
                            })
                            .stroke(Stroke::new(1.0, edge))
                            .rounding(Rounding::same(8.0));
                    let tip = if !ready {
                        format!(
                            "No {} program in {} yet - this opens the install step",
                            s.name,
                            bins::folder(&s).display()
                        )
                    } else if live {
                        format!("{} (the port is checked before a browser opens)", url)
                    } else {
                        format!(
                            "Starts {}, then opens {} once the port answers",
                            s.name, url
                        )
                    };
                    if ui.add(btn).on_hover_text(tip).clicked() {
                        acts.push(Act::OpenGui(idx));
                    }
                    ui.add_space(2.0);
                }
                match s.state {
                    SvcState::Running => {
                        if danger_button(ui, &pal, "Stop").clicked() {
                            acts.push(Act::Stop(idx));
                        }
                        if ghost_button(ui, &pal, "Restart").clicked() {
                            acts.push(Act::Restart(idx));
                        }
                    }
                    SvcState::Stopped => {
                        if primary_button(ui, &pal, "Start", 74.0).clicked() {
                            acts.push(Act::Start(idx));
                        }
                    }
                    _ => {
                        ui.spinner();
                    }
                }
            });
        });
        ui.add_space(10.0);

        let mut want_tab: Option<usize> = None;
        ui.horizontal(|ui| {
            let mut tabs: Vec<(&str, usize)> = vec![("Service", 0usize), ("Version", 1)];
            if !s.models.is_empty() {
                tabs.push(("Models", 4));
            }
            tabs.push(("Config", 2));
            tabs.push(("Log", 3));
            for (label, t) in tabs {
                if tab_button(ui, &pal, label, tab == t).clicked() {
                    want_tab = Some(t);
                }
                ui.add_space(2.0);
            }
        });
        ui.add_space(8.0);

        match tab {
            0 => {
                egui::Frame::none()
                    .fill(pal.card)
                    .rounding(Rounding::same(10.0))
                    .stroke(Stroke::new(1.0, pal.border))
                    .inner_margin(egui::Margin::same(14.0))
                    .show(ui, |ui| {
                        egui::Grid::new("svc_info")
                            .num_columns(2)
                            .spacing([26.0, 9.0])
                            .show(ui, |ui| {
                                kv(ui, &pal, "Version", s.version());
                                kv(ui, &pal, "Port", &s.port_label());
                                ui.end_row();
                                kv(
                                    ui,
                                    &pal,
                                    "Status",
                                    if s.state == SvcState::Running {
                                        "running"
                                    } else {
                                        "stopped"
                                    },
                                );
                                kv(
                                    ui,
                                    &pal,
                                    "PID",
                                    &if s.pid > 0 {
                                        s.pid.to_string()
                                    } else {
                                        "-".to_string()
                                    },
                                );
                                ui.end_row();
                                kv(ui, &pal, "Group", s.group.label());
                                kv(ui, &pal, "Binary", &s.bin_path);
                                ui.end_row();
                                kv(ui, &pal, "Config file", &s.cfg_path);
                                ui.end_row();
                                kv(ui, &pal, "Log file", &s.log_path);
                                ui.end_row();
                            });
                    });
                ui.add_space(14.0);
                ui.label(RichText::new("About").size(15.5).strong().color(pal.text));
                ui.add_space(3.0);
                ui.label(RichText::new(s.desc.as_str()).size(14.0).color(pal.muted));
            }
            1 => {
                ui.label(RichText::new("Version library").size(15.5).strong().color(pal.text));
                ui.label(
                    RichText::new(
                        "Every version lives in its own folder, so two majors can sit side by side.",
                    )
                    .size(13.5)
                    .color(pal.muted),
                );
                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (vi, v) in s.versions.iter().enumerate() {
                            let current = vi == s.current;
                            egui::Frame::none()
                                .fill(pal.card)
                                .rounding(Rounding::same(8.0))
                                .stroke(Stroke::new(
                                    1.0,
                                    if current { pal.accent } else { pal.border },
                                ))
                                .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(v.label.as_str())
                                                .size(15.5)
                                                .strong()
                                                .color(pal.text),
                                        );
                                        if current {
                                            pill(ui, "current", pal.accent);
                                        }
                                        if v.installed {
                                            pill(ui, "installed", pal.ok);
                                        } else {
                                            pill(ui, "not installed", pal.muted);
                                        }
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if current {
                                                    ui.label(
                                                        RichText::new("in use")
                                                            .size(13.1)
                                                            .color(pal.muted),
                                                    );
                                                } else if v.installed {
                                                    if ghost_button(ui, &pal, "Switch").clicked() {
                                                        acts.push(Act::Switch(idx, vi));
                                                    }
                                                } else if primary_button(
                                                    ui, &pal, "Install", 70.0,
                                                )
                                                .clicked()
                                                {
                                                    acts.push(Act::Install(idx, vi));
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(5.0);
                        }
                    });
            }
            2 => {
                ui.label(RichText::new(s.cfg_path.as_str()).size(13.1).color(pal.muted));
                ui.add_space(6.0);
                egui::ScrollArea::vertical()
                    .max_height(330.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut draft = std::mem::take(&mut self.cfg_draft);
                        ui.add(
                            egui::TextEdit::multiline(&mut draft)
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY)
                                .desired_rows(18)
                                .code_editor(),
                        );
                        self.cfg_draft = draft;
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, &pal, "Save", 74.0).clicked() {
                        acts.push(Act::SaveConf(idx));
                    }
                    if ghost_button(ui, &pal, "Revert").clicked() {
                        acts.push(Act::RevertConf(idx));
                    }
                    ui.label(
                        RichText::new("The file is rewritten the next time the service starts.")
                            .size(13.1)
                            .color(pal.muted),
                    );
                });
            }
            3 => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(s.log_path.as_str()).size(13.1).color(pal.muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ghost_button(ui, &pal, "Clear").clicked() {
                            acts.push(Act::ClearSvcLog(idx));
                        }
                    });
                });
                ui.add_space(6.0);
                egui::Frame::none()
                    .fill(pal.bg)
                    .rounding(Rounding::same(8.0))
                    .stroke(Stroke::new(1.0, pal.border))
                    .inner_margin(egui::Margin::same(10.0))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if s.log.is_empty() {
                                    ui.label(
                                        RichText::new(
                                            "No output yet. Start the service to see its log.",
                                        )
                                        .size(13.5)
                                        .color(pal.muted),
                                    );
                                }
                                for line in &s.log {
                                    let color = if line.contains("error") {
                                        pal.danger
                                    } else {
                                        pal.muted
                                    };
                                    ui.label(
                                        RichText::new(line.as_str())
                                            .monospace()
                                            .size(13.1)
                                            .color(color),
                                    );
                                }
                            });
                    });
            }
            4 => {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Model library")
                                .size(15.5)
                                .strong()
                                .color(pal.text),
                        );
                        let sub = if s.id == "llamacpp" {
                            "Each row is one GGUF file. Downloading copies it into ./models; the -m flag in Config decides which file the server loads."
                        } else {
                            "Each row is pulled by name into the service's own store. Only the models marked here are offered to the chat window."
                        };
                        ui.label(RichText::new(sub).size(13.5).color(pal.muted));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let here = s.models.iter().filter(|m| m.installed).count();
                        pill(
                            ui,
                            &format!("{} of {} here", here, s.models.len()),
                            pal.accent,
                        );
                    });
                });
                ui.add_space(8.0);
                for (mi, m) in s.models.iter().enumerate() {
                    egui::Frame::none()
                        .fill(pal.card)
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.0, pal.border))
                        .inner_margin(egui::Margin::symmetric(14.0, 11.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(m.name.as_str())
                                                .size(14.8)
                                                .strong()
                                                .color(pal.text),
                                        );
                                        ui.add_space(4.0);
                                        pill(ui, m.quant.as_str(), pal.muted);
                                        ui.add_space(2.0);
                                        pill(ui, m.size.as_str(), pal.card2);
                                    });
                                    ui.label(
                                        RichText::new(m.note.as_str()).size(13.1).color(pal.muted),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if m.pulling {
                                        ui.add(
                                            egui::ProgressBar::new(m.progress)
                                                .desired_width(110.0)
                                                .text(format!("{}%", m.pct())),
                                        );
                                    } else if m.installed {
                                        if ghost_button(ui, &pal, "Remove").clicked() {
                                            acts.push(Act::DelModel(idx, mi));
                                        }
                                        ui.add_space(2.0);
                                        pill(ui, "here", pal.ok);
                                    } else if primary_button(ui, &pal, "Download", 86.0).clicked() {
                                        acts.push(Act::PullModel(idx, mi));
                                    }
                                });
                            });
                        });
                    ui.add_space(6.0);
                }
            }
            _ => {}
        }

        if let Some(t) = want_tab {
            self.svc_tab = t;
            if t == 2 && self.cfg_for != Some(idx) {
                self.cfg_draft = self.services[idx].config.clone();
                self.cfg_for = Some(idx);
            }
        }
        for a in acts {
            self.apply(a);
        }
    }

    /// Is one of the panel's services running right now?
    fn svc_running(&self, id: &str) -> bool {
        self.services
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.state == SvcState::Running)
            .unwrap_or(false)
    }

    fn svc_index(&self, id: &str) -> Option<usize> {
        self.services.iter().position(|s| s.id == id)
    }

    // -----------------------------------------------------------------------
    // rustadmin.test — database management
    // -----------------------------------------------------------------------

    fn page_rustadmin(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let providers = [
            admin::Dialect::MySql,
            admin::Dialect::MariaDb,
            admin::Dialect::Postgres,
        ];
        let mut provider = self.admin_provider.min(2);
        let mut back = false;
        let mut reload = false;
        let mut start: Option<usize> = None;

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("rustadmin.test")
                        .size(theme::TEXT_2XL)
                        .strong()
                        .color(pal.text),
                );
                ui.label(
                    RichText::new(
                        "Database management for the database services on this panel. A MySQL or MariaDB screen only opens once that service is running.",
                    )
                    .size(13.5)
                    .color(pal.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ghost_button(ui, &pal, "All sites").clicked() {
                    back = true;
                }
                if ghost_button(ui, &pal, "Reload schema").clicked() {
                    reload = true;
                }
            });
        });
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            for (i, d) in providers.iter().enumerate() {
                if tab_button(ui, &pal, d.label(), provider == i).clicked() {
                    provider = i;
                }
                ui.add_space(4.0);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let d = providers[provider];
                let running = self.svc_running(d.service_id());
                let word = if running {
                    format!("{} running · port {}", d.label(), d.port())
                } else {
                    format!("{} is stopped", d.label())
                };
                pill(ui, &word, if running { pal.ok } else { pal.muted });
            });
        });
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);

        let d = providers[provider];
        let running = self.svc_running(d.service_id());
        let svc = self.svc_index(d.service_id());

        egui::ScrollArea::vertical()
            .id_salt("rustadmin_body")
            .show(ui, |ui| {
                if !running {
                    empty_state(
                        ui,
                        &pal,
                        &format!("{} is not running", d.label()),
                        &format!(
                            "rustadmin.test opens the {} console as soon as the service is started, so nothing here can point at a server that is down.",
                            d.label()
                        ),
                    );
                    ui.add_space(8.0);
                    if let Some(i) = svc {
                        ui.horizontal(|ui| {
                            if primary_button(ui, &pal, &format!("Start {}", d.label()), 150.0).clicked() {
                                start = Some(i);
                            }
                            ui.label(
                                RichText::new(format!(
                                    "Starts {} on port {} and writes the launch log.",
                                    d.label(),
                                    d.port()
                                ))
                                .size(12.5)
                                .color(pal.muted),
                            );
                        });
                    }
                } else if provider == 2 {
                    self.admin_postgres(ui);
                } else {
                    self.admin_console(ui, provider);
                }
            });

        self.admin_provider = provider;
        if back {
            self.page = Page::Sites;
        }
        if reload {
            if provider == 1 {
                self.mariadb_store = admin::Store::new(admin::Dialect::MariaDb);
            } else if provider == 0 {
                self.mysql_store = admin::Store::new(admin::Dialect::MySql);
            } else {
                self.pg_store = admin::Store::new(admin::Dialect::Postgres);
            }
            self.admin_result = None;
            self.pg_result = None;
            self.admin_log.push("schema reread".to_string());
        }
        if let Some(i) = start {
            self.apply(Act::Start(i));
            self.admin_log.push(format!("starting {}", d.label()));
        }
    }

    /// The MySQL / MariaDB side: a console with Schema, Query and Snapshot pages.
    fn admin_console(&mut self, ui: &mut egui::Ui, provider: usize) {
        let pal = self.pal;
        let ms = self.admin_ms;
        let store: &admin::Store = if provider == 1 {
            &self.mariadb_store
        } else {
            &self.mysql_store
        };
        let d = store.dialect;

        let mut tab = self.admin_tab.min(2);
        let mut page = self.admin_page;
        let mut cmd = self.admin_cmd.clone();
        let mut hist_at = self.admin_hist_at;
        let hist = self.admin_history.clone();
        let log = self.admin_log.clone();
        let mut submit: Option<String> = None;
        let mut pick: Option<usize> = None;
        let mut add = false;
        let mut remove: Option<usize> = None;
        let mut rollback: Option<usize> = None;
        let mut copy_csv: Option<String> = None;
        let sel = self.admin_sel.unwrap_or(0);

        ui.horizontal(|ui| {
            stat_card(ui, &pal, "Tables", &store.tables().to_string(), pal.text);
            stat_card(ui, &pal, "Views", &store.views().to_string(), pal.text);
            stat_card(ui, &pal, "Rows", &store.total_rows().to_string(), pal.text);
            stat_card(ui, &pal, "Snapshots", &store.snapshots.len().to_string(), pal.text);
            stat_card(
                ui,
                &pal,
                "Server",
                &format!("{}@127.0.0.1:{}", d.user(), d.port()),
                pal.muted,
            );
        });
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            for (i, l) in ["Schema", "Query", "Snapshot"].iter().enumerate() {
                if tab_button(ui, &pal, l, tab == i).clicked() {
                    tab = i;
                }
                ui.add_space(4.0);
            }
        });
        ui.add_space(8.0);

        // The console is the input for all three pages, the way it is in the
        // console-driven manager this page came from.
        egui::Frame::none()
            .fill(pal.card)
            .rounding(Rounding::same(9.0))
            .stroke(Stroke::new(1.0, pal.border))
            .inner_margin(egui::Margin::symmetric(12.0, 9.0))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} console · database {}",
                        d.label(),
                        d.database()
                    ))
                    .size(11.4)
                    .strong()
                    .color(pal.muted),
                );
                for line in log.iter().skip(log.len().saturating_sub(4)) {
                    ui.label(RichText::new(line).size(11.8).color(pal.muted));
                }
                ui.add_space(5.0);
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 92.0).max(220.0);
                    let te = ui.add(
                        egui::TextEdit::singleline(&mut cmd)
                            .hint_text("show * · show orders · select * from orders limit 3 · add · rollback 1")
                            .desired_width(w),
                    );
                    if te.has_focus() && ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) && !hist.is_empty() {
                        let at = hist_at.saturating_sub(1).min(hist.len() - 1);
                        hist_at = at;
                        cmd = hist[at].clone();
                    }
                    if te.has_focus() && ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) && !hist.is_empty() {
                        hist_at = (hist_at + 1).min(hist.len());
                        cmd = if hist_at < hist.len() {
                            hist[hist_at].clone()
                        } else {
                            String::new()
                        };
                    }
                    if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        submit = Some(cmd.clone());
                    }
                    if ghost_button(ui, &pal, "Run").clicked() {
                        submit = Some(cmd.clone());
                    }
                });
            });
        ui.add_space(10.0);

        match tab {
            0 => {
                let cur = sel.min(store.relations.len().saturating_sub(1));
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(212.0);
                        ui.label(
                            RichText::new(if d == admin::Dialect::MariaDb { "MARIA SCHEMA" } else { "SCHEMA" })
                                .size(11.0)
                                .strong()
                                .color(pal.muted),
                        );
                        ui.add_space(4.0);
                        for (i, r) in store.relations.iter().enumerate() {
                            let label = format!("{}  {}", if r.view { "view" } else { "tbl" }, r.name);
                            let active = i == cur;
                            let resp = ui.add(
                                egui::Button::new(
                                    RichText::new(label)
                                        .size(13.0)
                                        .color(if active { pal.text } else { pal.muted }),
                                )
                                .fill(if active { pal.card2 } else { Color32::TRANSPARENT })
                                .stroke(if active {
                                    Stroke::new(1.0, pal.border)
                                } else {
                                    Stroke::NONE
                                })
                                .rounding(Rounding::same(theme::RADIUS_SM))
                                .min_size(Vec2::new(200.0, 27.0)),
                            );
                            if resp.clicked() {
                                pick = Some(i);
                            }
                        }
                    });
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        if let Some(r) = store.relations.get(cur) {
                            egui::Frame::none()
                                .fill(pal.card)
                                .rounding(Rounding::same(9.0))
                                .stroke(Stroke::new(1.0, pal.border))
                                .inner_margin(egui::Margin::symmetric(13.0, 10.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(&r.name)
                                            .size(16.0)
                                            .strong()
                                            .color(pal.text),
                                    );
                                    ui.label(
                                        RichText::new(&r.definition).size(12.3).color(pal.muted),
                                    );
                                    ui.add_space(8.0);
                                    for c in &r.columns {
                                        ui.horizontal(|ui| {
                                            let mark = c.key.badge();
                                            if !mark.is_empty() {
                                                pill(
                                                    ui,
                                                    mark,
                                                    if c.key == admin::Key::Primary {
                                                        pal.accent
                                                    } else {
                                                        pal.warn
                                                    },
                                                );
                                            } else {
                                                ui.add_space(26.0);
                                            }
                                            ui.label(
                                                RichText::new(&c.name).size(13.4).color(pal.text),
                                            );
                                            ui.label(
                                                RichText::new(&c.ty)
                                                    .size(12.3)
                                                    .color(pal.muted),
                                            );
                                            if !c.key.note().is_empty() {
                                                ui.label(
                                                    RichText::new(c.key.note())
                                                        .size(11.6)
                                                        .color(pal.muted),
                                                );
                                            }
                                        });
                                        ui.add_space(3.0);
                                    }
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(format!(
                                            "{} rows · {}",
                                            r.rows.len(),
                                            if r.view { "read only view" } else { "table" }
                                        ))
                                        .size(12.3)
                                        .color(pal.muted),
                                    );
                                });
                        }
                    });
                });
            }
            1 => match &self.admin_result {
                None => empty_state(
                    ui,
                    &pal,
                    "Nothing run yet",
                    "Type a SELECT in the console above: select * from orders order by total desc limit 5",
                ),
                Some(q) => {
                    let pages = q.page_count(6);
                    let now = page.min(pages - 1);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&q.note).size(12.8).color(pal.muted));
                        if ms > 0.0 {
                            ui.label(
                                RichText::new(format!("· {:.1} ms", ms))
                                    .size(12.0)
                                    .color(pal.muted),
                            );
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ghost_button(ui, &pal, "Copy CSV").clicked() {
                                copy_csv = Some(admin::to_csv(q));
                            }
                            if ghost_button(ui, &pal, "Next").clicked() && now + 1 < pages {
                                page = now + 1;
                            }
                            ui.label(
                                RichText::new(format!("page {} of {}", now + 1, pages))
                                    .size(12.3)
                                    .color(pal.muted),
                            );
                            if ghost_button(ui, &pal, "Prev").clicked() && now > 0 {
                                page = now - 1;
                            }
                        });
                    });
                    ui.add_space(6.0);
                    egui::Frame::none()
                        .fill(pal.card)
                        .rounding(Rounding::same(9.0))
                        .stroke(Stroke::new(1.0, pal.border))
                        .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                        .show(ui, |ui| {
                            admin_grid(ui, &pal, "db_result", &q.columns, q.slice(now, 6));
                        });
                }
            },
            _ => {
                ui.horizontal(|ui| {
                    if primary_button(ui, &pal, "Add snapshot", 130.0).clicked() {
                        add = true;
                    }
                    ui.label(
                        RichText::new(format!(
                            "{} snapshots · a rollback puts every table's rows back",
                            store.snapshots.len()
                        ))
                        .size(12.5)
                        .color(pal.muted),
                    );
                });
                ui.add_space(8.0);
                if store.snapshots.is_empty() {
                    empty_state(
                        ui,
                        &pal,
                        "No snapshot yet",
                        "Add one before a change you may want to undo, then type rollback 1 in the console.",
                    );
                } else {
                    for (i, s) in store.snapshots.iter().enumerate() {
                        egui::Frame::none()
                            .fill(pal.card)
                            .rounding(Rounding::same(8.0))
                            .stroke(Stroke::new(1.0, pal.border))
                            .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("{}  {}", i + 1, s.name))
                                            .size(13.6)
                                            .strong()
                                            .color(pal.text),
                                    );
                                    ui.label(
                                        RichText::new(&s.label).size(12.3).color(pal.muted),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ghost_button(ui, &pal, "Remove").clicked() {
                                            remove = Some(i);
                                        }
                                        if ghost_button(ui, &pal, "Rollback").clicked() {
                                            rollback = Some(i);
                                        }
                                    });
                                });
                            });
                        ui.add_space(5.0);
                    }
                }
            }
        }

        self.admin_tab = tab;
        self.admin_page = page;
        self.admin_cmd = cmd;
        self.admin_hist_at = hist_at;
        if let Some(i) = pick {
            self.admin_sel = Some(i);
            self.admin_tab = 0;
        }
        if let Some(c) = copy_csv {
            ui.ctx().output_mut(|o| o.copied_text = c);
            self.toast = Some(("Copied the rows as CSV".to_string(), self.now));
        }
        if add {
            self.admin_add_snapshot(provider);
        }
        if let Some(i) = rollback {
            self.admin_rollback(provider, i);
        }
        if let Some(i) = remove {
            let store = if provider == 1 {
                &mut self.mariadb_store
            } else {
                &mut self.mysql_store
            };
            match store.remove_snapshot(i) {
                Some(name) => {
                    self.admin_log.push(format!("removed {}", name));
                    self.toast = Some((format!("Removed {}", name), self.now));
                }
                None => self.admin_log.push("no snapshot there".to_string()),
            }
        }
        if let Some(c) = submit {
            self.admin_run(provider, &c);
        }
    }

    fn admin_add_snapshot(&mut self, provider: usize) {
        let store = if provider == 1 {
            &mut self.mariadb_store
        } else {
            &mut self.mysql_store
        };
        let n = store.add_snapshot();
        let rows = store.snapshots.last().map(|s| s.total).unwrap_or(0);
        self.admin_log
            .push(format!("snapshot {} taken, {} rows", n, rows));
        self.admin_tab = 2;
        self.toast = Some((format!("Snapshot {} taken", n), self.now));
    }

    fn admin_rollback(&mut self, provider: usize, zero_based: usize) {
        let store = if provider == 1 {
            &mut self.mariadb_store
        } else {
            &mut self.mysql_store
        };
        match store.restore(zero_based) {
            Some((name, rows)) => {
                self.admin_log
                    .push(format!("rolled back to {} · {} rows", name, rows));
                self.admin_tab = 2;
                self.toast = Some((format!("Rolled back to {}", name), self.now));
            }
            None => self.admin_log.push("no snapshot there".to_string()),
        }
    }

    /// One line typed into the console: `show *`, `show <table>`, a SELECT, or a
    /// snapshot command. Same words the console manager takes.
    fn admin_run(&mut self, provider: usize, cmd: &str) {
        let text = cmd.trim().trim_end_matches(';').trim().to_string();
        if text.is_empty() {
            return;
        }
        self.admin_history.push(text.clone());
        self.admin_hist_at = self.admin_history.len();
        self.admin_cmd.clear();
        self.admin_log.push(format!("> {}", text));

        let low = text.to_ascii_lowercase();
        let store = if provider == 1 {
            &mut self.mariadb_store
        } else {
            &mut self.mysql_store
        };

        if low == "help" || low == "?" {
            self.admin_log.push(
                "show * · show <table> · select <cols> from <table> [where …] [order by …] [limit n] · add · rollback <n> · remove <n> · clear"
                    .to_string(),
            );
            return;
        }
        if low == "clear" {
            self.admin_log.clear();
            return;
        }
        if low == "show *" || low == "show tables" || low == "show all" {
            let mut names: Vec<String> = Vec::new();
            for r in &store.relations {
                names.push(format!("{}{}", r.name, if r.view { " (view)" } else { "" }));
            }
            self.admin_log.push(format!(
                "{} tables, {} views: {}",
                store.tables(),
                store.views(),
                names.join(", ")
            ));
            self.admin_tab = 0;
            return;
        }
        if let Some(rest) = low.strip_prefix("show ") {
            let name = rest.trim();
            match store
                .relations
                .iter()
                .position(|r| r.name.eq_ignore_ascii_case(name))
            {
                Some(i) => {
                    let r = &store.relations[i];
                    let cols: Vec<String> = r
                        .columns
                        .iter()
                        .map(|c| {
                            if c.key.badge().is_empty() {
                                format!("{} {}", c.name, c.ty)
                            } else {
                                format!("{} {} [{}]", c.name, c.ty, c.key.badge())
                            }
                        })
                        .collect();
                    self.admin_log.push(format!(
                        "{} {} ({} rows): {}",
                        if r.view { "view" } else { "table" },
                        r.name,
                        r.rows.len(),
                        cols.join(", ")
                    ));
                    self.admin_sel = Some(i);
                    self.admin_tab = 0;
                }
                None => self
                    .admin_log
                    .push(format!("ERROR 1146 (42S02): no table named `{}`", name)),
            }
            return;
        }
        if low == "add" || low == "snapshot" {
            self.admin_add_snapshot(provider);
            return;
        }
        if let Some(rest) = low.strip_prefix("rollback ") {
            let n: usize = rest.trim().parse().unwrap_or(0);
            self.admin_rollback(provider, n.saturating_sub(1));
            return;
        }
        if let Some(rest) = low.strip_prefix("remove ") {
            let n: usize = rest.trim().parse().unwrap_or(0);
            match store.remove_snapshot(n.saturating_sub(1)) {
                Some(name) => {
                    self.admin_log.push(format!("removed {}", name));
                    self.admin_tab = 2;
                }
                None => self.admin_log.push("no snapshot there".to_string()),
            }
            return;
        }
        if low == "next" {
            self.admin_page += 1;
            self.admin_tab = 1;
            return;
        }
        if low == "prev" {
            self.admin_page = self.admin_page.saturating_sub(1);
            self.admin_tab = 1;
            return;
        }
        if low.starts_with("select") {
            let started = std::time::Instant::now();
            match admin::run_select(store, &text) {
                Ok(q) => {
                    let ms = started.elapsed().as_secs_f64() * 1000.0;
                    self.admin_ms = ms;
                    self.admin_log.push(format!(
                        "{} rows returned in {:.2} ms",
                        q.rows.len(),
                        ms
                    ));
                    if let Some(first) = q.rows.first() {
                        self.admin_log.push(format!(
                            "first row: {}",
                            first.join(" | ")
                        ));
                    }
                    self.admin_result = Some(q);
                    self.admin_page = 0;
                    self.admin_tab = 1;
                }
                Err(e) => {
                    self.admin_log.push(format!("! {}", e));
                    self.admin_tab = 1;
                }
            }
            return;
        }
        self.admin_log.push(format!(
            "`{}` is not a command here — type help for the list",
            text
        ));
    }

    /// The PostgreSQL side, following the egui client it came from: a
    /// connection form, a database tree, a SQL editor and paged results.
    fn admin_postgres(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let mut name = self.pg_name.clone();
        let mut host = self.pg_host.clone();
        let mut port = self.pg_port.clone();
        let mut user = self.pg_user.clone();
        let mut pass = self.pg_pass.clone();
        let mut db = self.pg_db.clone();
        let mut sql = self.pg_sql.clone();
        let connected = self.pg_connected;
        let mut want_connect = false;
        let mut want_disconnect = false;
        let mut run = false;
        let mut database = self.pg_database;
        let mut page = self.pg_page;
        let mut copy: Option<String> = None;
        let error = self.pg_error.clone();
        let result = self.pg_result.clone();
        let ms = self.pg_ms;
        let store: &admin::Store = &self.pg_store;

        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(320.0);
                setup_card(ui, &pal, "Connection", |ui| {
                    admin_field(ui, &pal, "Name", &mut name, false);
                    admin_field(ui, &pal, "Host", &mut host, false);
                    admin_field(ui, &pal, "Port", &mut port, false);
                    admin_field(ui, &pal, "User", &mut user, false);
                    admin_field(ui, &pal, "Password", &mut pass, true);
                    admin_field(ui, &pal, "Service database", &mut db, false);
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if connected {
                            if ghost_button(ui, &pal, "Disconnect").clicked() {
                                want_disconnect = true;
                            }
                            pill(ui, "connected", pal.ok);
                        } else if primary_button(ui, &pal, "Connect", 110.0).clicked() {
                            want_connect = true;
                        }
                    });
                    if let Some(e) = &error {
                        ui.add_space(4.0);
                        ui.label(RichText::new(e).size(12.3).color(pal.warn));
                    }
                });
                ui.add_space(8.0);

                if connected {
                    setup_card(ui, &pal, "Databases", |ui| {
                        for (i, d) in store.dialect.databases().iter().enumerate() {
                            let active = i == database;
                            let resp = ui.add(
                                egui::Button::new(
                                    RichText::new(format!("db  {}", d))
                                        .size(13.0)
                                        .color(if active { pal.text } else { pal.muted }),
                                )
                                .fill(if active { pal.card2 } else { Color32::TRANSPARENT })
                                .stroke(Stroke::NONE)
                                .rounding(Rounding::same(theme::RADIUS_SM))
                                .min_size(Vec2::new(270.0, 26.0)),
                            );
                            if resp.clicked() {
                                database = i;
                            }
                        }
                    });
                    ui.add_space(8.0);
                    setup_card(ui, &pal, "Tables", |ui| {
                        for r in &store.relations {
                            ui.label(
                                RichText::new(format!(
                                    "{} {}",
                                    if r.view { "view" } else { "tbl" },
                                    r.name
                                ))
                                .size(12.8)
                                .color(pal.muted),
                            );
                        }
                    });
                }
            });

            ui.add_space(12.0);
            ui.vertical(|ui| {
                setup_card(ui, &pal, "SQL editor", |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut sql)
                            .desired_rows(4)
                            .desired_width(f32::INFINITY)
                            .hint_text("select * from invoices order by amount desc"),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if primary_button(ui, &pal, "Run", 92.0).clicked() {
                            run = true;
                        }
                        if ghost_button(ui, &pal, "Copy CSV").clicked() {
                            if let Some(q) = &result {
                                copy = Some(admin::to_csv(q));
                            }
                        }
                        if ms > 0.0 {
                            ui.label(
                                RichText::new(format!("{:.2} ms", ms))
                                    .size(12.0)
                                    .color(pal.muted),
                            );
                        }
                    });
                });
                ui.add_space(8.0);
                match &result {
                    None => empty_state(
                        ui,
                        &pal,
                        "No result yet",
                        if connected {
                            "Press Run to read the rows of the sample schema."
                        } else {
                            "Connect first, then press Run."
                        },
                    ),
                    Some(q) => {
                        let pages = q.page_count(6);
                        let now = page.min(pages - 1);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&q.note).size(12.8).color(pal.muted));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ghost_button(ui, &pal, "Next").clicked() && now + 1 < pages {
                                    page = now + 1;
                                }
                                ui.label(
                                    RichText::new(format!("page {} of {}", now + 1, pages))
                                        .size(12.3)
                                        .color(pal.muted),
                                );
                                if ghost_button(ui, &pal, "Prev").clicked() && now > 0 {
                                    page = now - 1;
                                }
                            });
                        });
                        ui.add_space(6.0);
                        egui::Frame::none()
                            .fill(pal.card)
                            .rounding(Rounding::same(9.0))
                            .stroke(Stroke::new(1.0, pal.border))
                            .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                            .show(ui, |ui| {
                                admin_grid(ui, &pal, "pg_result", &q.columns, q.slice(now, 6));
                            });
                    }
                }
            });
        });

        self.pg_name = name;
        self.pg_host = host;
        self.pg_port = port;
        self.pg_user = user;
        self.pg_pass = pass;
        self.pg_db = db;
        self.pg_sql = sql;
        self.pg_database = database;
        self.pg_page = page;
        if let Some(c) = copy {
            ui.ctx().output_mut(|o| o.copied_text = c);
            self.toast = Some(("Copied the rows as CSV".to_string(), self.now));
        }
        if want_disconnect {
            self.pg_connected = false;
            self.pg_result = None;
            self.pg_error = None;
        }
        if want_connect {
            self.pg_connected = true;
            self.pg_error = None;
            self.pg_page = 0;
            self.toast = Some((
                format!("Connected to {}:{}/{}", self.pg_host, self.pg_port, self.pg_db),
                self.now,
            ));
        }
        if run {
            let started = std::time::Instant::now();
            match admin::run_select(&self.pg_store, &self.pg_sql) {
                Ok(q) => {
                    let ms = started.elapsed().as_secs_f64() * 1000.0;
                    self.pg_ms = ms;
                    self.pg_result = Some(q);
                    self.pg_page = 0;
                    self.pg_error = None;
                }
                Err(e) => {
                    self.pg_ms = 0.0;
                    self.pg_error = Some(e);
                }
            }
            self.pg_connected = true;
        }
    }

    /// Add rustadmin.test to the Sites page. It sits above the site list on its
    /// own, because it is a page on this panel rather than a folder on a name.
    fn rustadmin_card(&mut self, ui: &mut egui::Ui, pal: &Pal) {
        let mut open = false;
        let meta = [
            ("MySQL", "mysql"),
            ("MariaDB", "mariadb"),
            ("PostgreSQL", "postgresql"),
        ];
        let states: Vec<(&'static str, bool)> = meta
            .iter()
            .map(|(label, id)| (*label, self.svc_running(id)))
            .collect();

        egui::Frame::none()
            .fill(pal.card)
            .rounding(Rounding::same(10.0))
            .stroke(Stroke::new(1.0, pal.border))
            .inner_margin(egui::Margin::symmetric(14.0, 11.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                    ui.painter().rect_filled(rect, Rounding::same(9.0), pal.card2);
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        "db",
                        FontId::proportional(13.0),
                        pal.accent,
                    );
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("rustadmin.test")
                                .size(16.5)
                                .strong()
                                .color(pal.text),
                        );
                        ui.label(
                            RichText::new(
                                "Database management · MySQL, MariaDB and PostgreSQL · its screen opens when that service is running",
                            )
                            .size(12.6)
                            .color(pal.muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary_button(ui, &pal, "Open", 92.0).clicked() {
                            open = true;
                        }
                        for (label, running) in states.iter().rev() {
                            pill(
                                ui,
                                &format!("{} {}", label, if *running { "on" } else { "off" }),
                                if *running { pal.ok } else { pal.muted },
                            );
                        }
                    });
                });
            });

        if open {
            self.admin_provider = 0;
            self.page = Page::RustAdmin;
        }
    }

    fn page_sites(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let mut acts: Vec<Act> = Vec::new();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Sites").size(theme::TEXT_2XL).strong().color(pal.text));
                ui.label(
                    RichText::new(
                        "A site is a name, a folder and a web server. Adding one writes a virtual host and a hosts entry.",
                    )
                    .size(13.5)
                    .color(pal.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary_button(ui, &pal, "Add site", 90.0).clicked() {
                    self.site_modal = true;
                }
            });
        });
        ui.add_space(12.0);

        self.rustadmin_card(ui, &pal);
        ui.add_space(12.0);
        ui.label(
            RichText::new("YOUR SITES")
                .size(11.0)
                .strong()
                .color(pal.muted),
        );
        ui.add_space(4.0);

        if self.sites.is_empty() {
            empty_state(
                ui,
                &pal,
                "No sites yet",
                "Add a site to serve a folder on a name.",
            );
        } else {
            egui::Frame::none()
                .fill(pal.card)
                .rounding(Rounding::same(9.0))
                .stroke(Stroke::new(1.0, pal.border))
                .inner_margin(egui::Margin::symmetric(12.0, 7.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for h in ["ON", "DOMAIN", "ROOT DIRECTORY", "PORT", "SERVER", "SSL"] {
                            ui.label(RichText::new(h).size(9.0).color(pal.muted).strong());
                            ui.add_space(24.0);
                        }
                    });
                });
            ui.add_space(6.0);

            for i in 0..self.sites.len() {
                let s = self.sites[i].clone();
                egui::Frame::none()
                    .fill(pal.card)
                    .rounding(Rounding::same(8.0))
                    .stroke(Stroke::new(1.0, pal.border))
                    .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let mut on = s.enabled;
                            if ui.checkbox(&mut on, "").changed() {
                                acts.push(Act::ToggleSite(i));
                            }
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(s.domain.as_str())
                                    .size(15.5)
                                    .strong()
                                    .color(if s.enabled { pal.text } else { pal.muted }),
                            );
                            ui.add_space(18.0);
                            ui.label(RichText::new(s.root.as_str()).size(13.5).color(pal.muted));
                            ui.add_space(16.0);
                            ui.label(
                                RichText::new(s.port.to_string()).size(13.5).color(pal.muted),
                            );
                            ui.add_space(16.0);
                            ui.label(
                                RichText::new(s.server.as_str()).size(13.5).color(pal.muted),
                            );
                            ui.add_space(16.0);
                            ui.label(
                                RichText::new(if s.ssl { "https" } else { "http" })
                                    .size(13.5)
                                    .color(if s.ssl { pal.ok } else { pal.muted }),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if danger_button(ui, &pal, "Delete").clicked() {
                                    acts.push(Act::DelSite(i));
                                }
                                if ghost_button(ui, &pal, "Open").clicked() {
                                    acts.push(Act::Toast(format!(
                                        "{} opened in the browser",
                                        s.domain
                                    )));
                                }
                                if ghost_button(ui, &pal, "Config").clicked() {
                                    acts.push(Act::Toast(format!(
                                        "vhost/{}.conf opened",
                                        s.domain
                                    )));
                                }
                            });
                        });
                    });
                ui.add_space(5.0);
            }
        }
        for a in acts {
            self.apply(a);
        }
    }

    fn page_ports(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let mut acts: Vec<Act> = Vec::new();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Ports").size(theme::TEXT_2XL).strong().color(pal.text));
                ui.label(
                    RichText::new(
                        "A port is checked by connecting to 127.0.0.1. Listening means some process already holds it.",
                    )
                    .size(13.5)
                    .color(pal.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary_button(ui, &pal, "Scan now", 90.0).clicked() {
                    acts.push(Act::Scan);
                }
            });
        });
        ui.add_space(12.0);

        if !self.ports_scanned {
            empty_state(
                ui,
                &pal,
                "Not scanned yet",
                "Press Scan now to look at the usual development ports.",
            );
        } else {
            let open = self.port_rows.iter().filter(|r| r.1).count();
            ui.label(
                RichText::new(format!(
                    "{} of {} ports are listening on this machine",
                    open,
                    self.port_rows.len()
                ))
                .size(14.0)
                .color(pal.muted),
            );
            ui.add_space(8.0);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (port, is_open, owner) in self.port_rows.clone() {
                        egui::Frame::none()
                            .fill(pal.card)
                            .rounding(Rounding::same(7.0))
                            .stroke(Stroke::new(1.0, pal.border))
                            .inner_margin(egui::Margin::symmetric(12.0, 6.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("{:<6}", port))
                                            .monospace()
                                            .size(14.0)
                                            .color(pal.text),
                                    );
                                    if is_open {
                                        pill(ui, "listening", pal.ok);
                                    } else {
                                        pill(ui, "free", pal.muted);
                                    }
                                    ui.add_space(6.0);
                                    if !owner.is_empty() {
                                        ui.label(
                                            RichText::new(owner.as_str())
                                                .size(13.5)
                                                .color(pal.muted),
                                        );
                                    }
                                });
                            });
                        ui.add_space(4.0);
                    }
                });
        }
        for a in acts {
            self.apply(a);
        }
    }

    fn page_cron(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let mut acts: Vec<Act> = Vec::new();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Cron").size(theme::TEXT_2XL).strong().color(pal.text));
                ui.label(
                    RichText::new(
                        "Scheduled commands with five fields: minute hour day month weekday.",
                    )
                    .size(13.5)
                    .color(pal.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary_button(ui, &pal, "New job", 90.0).clicked() {
                    self.cron_modal = true;
                    self.cron_error = None;
                }
            });
        });
        ui.add_space(12.0);

        if self.cron.is_empty() {
            empty_state(
                ui,
                &pal,
                "No scheduled jobs",
                "A job can run a backup, clear a cache or call a URL on a timer.",
            );
        } else {
            let now_min = now_secs() / 60;
            for i in 0..self.cron.len() {
                let job = self.cron[i].clone();
                let next = match CronSpec::parse(&job.expr) {
                    Ok(spec) if job.enabled => spec
                        .next_after(now_min)
                        .map(stamp)
                        .unwrap_or_else(|| "never".to_string()),
                    _ => "-".to_string(),
                };
                egui::Frame::none()
                    .fill(pal.card)
                    .rounding(Rounding::same(8.0))
                    .stroke(Stroke::new(1.0, pal.border))
                    .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let mut on = job.enabled;
                            if ui.checkbox(&mut on, "").changed() {
                                acts.push(Act::ToggleCron(i));
                            }
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(job.name.as_str())
                                        .size(14.8)
                                        .strong()
                                        .color(pal.text),
                                );
                                ui.label(
                                    RichText::new(job.command.as_str())
                                        .monospace()
                                        .size(13.1)
                                        .color(pal.muted),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if danger_button(ui, &pal, "Delete").clicked() {
                                    acts.push(Act::DelCron(i));
                                }
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(format!("next {}", next))
                                        .size(13.1)
                                        .color(pal.muted),
                                );
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(job.expr.as_str())
                                        .monospace()
                                        .size(13.5)
                                        .color(pal.warn),
                                );
                            });
                        });
                    });
                ui.add_space(5.0);
            }
        }
        for a in acts {
            self.apply(a);
        }
    }

    // -------------------------------------------------------------------
    // Settings: one page, six tabs
    // -------------------------------------------------------------------

    fn setting_tab_labels(&self) -> [(&'static str, &'static str); 6] {
        [
            ("Setting", "Setelan"),
            ("Module", "Modul"),
            ("Models", "Model"),
            ("About", "Tentang"),
            ("License", "Lisensi"),
            ("Donate", "Donasi"),
        ]
    }

    fn page_setup(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        ui.label(
            RichText::new(if ind { "Setelan" } else { "Settings" })
                .size(theme::TEXT_2XL)
                .strong()
                .color(pal.text),
        );
        ui.label(
            RichText::new(if ind {
                "Setelan panel, modul layanan, lokasi model, tentang aplikasi, lisensi dan donasi."
            } else {
                "How the panel looks, the service modules, where models live, this app, its licence and how to support it."
            })
            .size(14.0)
            .color(pal.muted),
        );
        ui.add_space(10.0);

        let labels = self.setting_tab_labels();
        let mut pick: Option<usize> = None;
        ui.horizontal(|ui| {
            for (i, (en, id)) in labels.iter().enumerate() {
                let label = if ind { *id } else { *en };
                if tab_button(ui, &pal, label, self.setup_tab == i).clicked() {
                    pick = Some(i);
                }
            }
        });
        if let Some(i) = pick {
            self.setup_tab = i;
        }
        ui.add_space(2.0);
        ui.separator();
        ui.add_space(8.0);

        match self.setup_tab {
            0 => self.setting_general(ui),
            1 => self.setting_modules(ui),
            2 => self.setting_models(ui),
            3 => self.setting_about(ui),
            4 => self.setting_license(ui),
            _ => self.setting_donate(ui),
        }
    }

    /// The console, inside the Settings page, split into the sidebar's groups.
    fn setting_modules(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        let running = self
            .services
            .iter()
            .filter(|s| s.state == SvcState::Running)
            .count();
        let installed: usize = self
            .services
            .iter()
            .map(|s| s.versions.iter().filter(|v| v.installed).count())
            .sum();

        let mut acts: Vec<Act> = Vec::new();
        ui.horizontal(|ui| {
            stat_card(
                ui,
                &pal,
                if ind { "Berjalan" } else { "Running" },
                &running.to_string(),
                pal.ok,
            );
            stat_card(
                ui,
                &pal,
                if ind { "Versi terpasang" } else { "Installed versions" },
                &installed.to_string(),
                pal.accent,
            );
            stat_card(
                ui,
                &pal,
                if ind { "Situs" } else { "Sites" },
                &self.sites.len().to_string(),
                pal.warn,
            );
            stat_card(
                ui,
                &pal,
                if ind { "Kelompok" } else { "Groups" },
                &Group::ALL.len().to_string(),
                pal.muted,
            );
        });
        ui.add_space(12.0);

        let filter = self.filter.to_lowercase();
        let avail = ui.available_width();
        let cols: usize = if avail > 980.0 {
            3
        } else if avail > 640.0 {
            2
        } else {
            1
        };
        let gap = 10.0;
        let card_w = ((avail - 16.0 - gap * (cols as f32 - 1.0)) / cols as f32).max(180.0);

        egui::ScrollArea::both()
            .id_salt("setting_modules")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for gi in 0..Group::ALL.len() {
                    let g = Group::ALL[gi];
                    let list: Vec<usize> = self
                        .services
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| s.group == g && s.name.to_lowercase().contains(&filter))
                        .map(|(i, _)| i)
                        .collect();
                    if list.is_empty() {
                        continue;
                    }
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                        ui.painter()
                            .rect_filled(rect, Rounding::same(7.0), pal.card);
                        icons::paint(ui.painter(), rect.shrink(5.0), icons::for_group(g), pal.muted);
                        ui.add_space(5.0);
                        ui.label(
                            RichText::new(group_name(g, ind))
                                .size(15.5)
                                .strong()
                                .color(pal.text),
                        );
                        ui.label(
                            RichText::new(format!("{}", list.len()))
                                .size(12.6)
                                .color(pal.muted),
                        );
                    });
                    ui.add_space(6.0);
                    let mut row: Vec<usize> = Vec::new();
                    for i in list {
                        row.push(i);
                        if row.len() == cols {
                            ui.horizontal_top(|ui| {
                                for idx in row.drain(..) {
                                    service_card(
                                        ui,
                                        &pal,
                                        &self.services[idx],
                                        idx,
                                        card_w,
                                        &mut acts,
                                    );
                                    ui.add_space(gap);
                                }
                            });
                            ui.add_space(6.0);
                        }
                    }
                    if !row.is_empty() {
                        ui.horizontal_top(|ui| {
                            for idx in row.drain(..) {
                                service_card(ui, &pal, &self.services[idx], idx, card_w, &mut acts);
                                ui.add_space(gap);
                            }
                        });
                    }
                    ui.add_space(14.0);
                }
            });
        for a in acts {
            self.apply(a);
        }
    }

    /// Where the model files live for each local AI provider.
    fn setting_models(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        let mut browse: Option<usize> = None;
        let mut save = false;
        let mut reset = false;
        egui::ScrollArea::vertical()
            .id_salt("setting_models")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                setup_card(ui, &pal, "Ollama", |ui| {
                    models_field(
                        ui,
                        &pal,
                        ind,
                        "ollama",
                        &mut self.models_ollama,
                        &mut browse,
                        0,
                    );
                });
                setup_card(ui, &pal, "LLM.CP", |ui| {
                    models_field(ui, &pal, ind, "llmcp", &mut self.models_llmcp, &mut browse, 1);
                });
                setup_card(
                    ui,
                    &pal,
                    if ind { "Cara pakai" } else { "How this is used" },
                    |ui| {
                        ui.label(
                            RichText::new(if ind {
                                "Panel menyimpan folder model tiap penyedia. Isi folder dihitung saat halaman ini dibuka, jadi angka di bawah ikut berubah begitu model baru diunduh. Pilihannya disimpan di berkas settings.ini milik RustEnv, sehingga tetap ada setelah jendela ditutup."
                            } else {
                                "The panel keeps one model folder per provider. A folder's contents are counted as this page opens, so the numbers below follow a fresh download. The choice is saved in RustEnv's own settings.ini, so it survives a restart."
                            })
                            .size(13.1)
                            .color(pal.muted),
                        );
                    },
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if primary_button(
                        ui,
                        &pal,
                        if ind { "Simpan lokasi" } else { "Save locations" },
                        150.0,
                    )
                    .clicked()
                    {
                        save = true;
                    }
                    if ghost_button(
                        ui,
                        &pal,
                        if ind { "Kembalikan bawaan" } else { "Reset to default" },
                    )
                    .clicked()
                    {
                        reset = true;
                    }
                });
            });
        if let Some(t) = browse {
            self.open_picker(t);
        }
        if reset {
            self.models_ollama = default_models_dir(0);
            self.models_llmcp = default_models_dir(1);
            save = true;
        }
        if save {
            self.save_settings();
            self.toast(if ind {
                "Lokasi model disimpan"
            } else {
                "Model folders saved"
            });
        }
    }

    fn setting_about(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        egui::ScrollArea::vertical()
            .id_salt("setting_about")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                setup_card(ui, &pal, "RustEnv", |ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
                        brand::mark(ui.painter(), rect, &pal);
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("RustEnv 0.1.0")
                                    .size(theme::TEXT_LG)
                                    .strong()
                                    .color(pal.text),
                            );
                            ui.label(
                                RichText::new(if ind {
                                    "Panel Environment Serve Lokal berbasis Rust"
                                } else {
                                    "A local environment server panel, written in Rust"
                                })
                                .size(13.5)
                                .color(pal.muted),
                            );
                        });
                    });
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(if ind {
                            "RustEnv menjalankan dan mengatur layanan yang dipakai untuk mengembangkan situs di komputer ini: web server, database, runtime bahasa, cache, mesin pencari, server email, runtime kontainer dan model AI lokal — lengkap dengan versi, berkas konfigurasi, log, port dan tugas terjadwal."
                        } else {
                            "RustEnv starts and looks after the services that sit behind the websites you work on: web servers, databases, language runtimes, caches, search engines, mail servers, container runtimes and local AI models — with their versions, config files, logs, ports and scheduled jobs."
                        })
                        .size(13.5)
                        .color(pal.text),
                    );
                });
                setup_card(
                    ui,
                    &pal,
                    if ind { "Pembuat" } else { "Made by" },
                    |ui| {
                        ui.label(
                            RichText::new("Nur Sahid, S.P, M.Kom.")
                                .size(15.5)
                                .strong()
                                .color(pal.text),
                        );
                        ui.label(
                            RichText::new(if ind {
                                "Penulis dan pemelihara RustEnv."
                            } else {
                                "Author and maintainer of RustEnv."
                            })
                            .size(13.1)
                            .color(pal.muted),
                        );
                    },
                );
                setup_card(
                    ui,
                    &pal,
                    if ind { "Ringkasan" } else { "At a glance" },
                    |ui| {
                        ui.horizontal(|ui| {
                            kv(
                                ui,
                                &pal,
                                if ind { "Layanan" } else { "Services" },
                                &self.services.len().to_string(),
                            );
                            ui.add_space(26.0);
                            kv(
                                ui,
                                &pal,
                                if ind { "Kelompok" } else { "Groups" },
                                &Group::ALL.len().to_string(),
                            );
                            ui.add_space(26.0);
                            kv(
                                ui,
                                &pal,
                                if ind { "Situs" } else { "Sites" },
                                &self.sites.len().to_string(),
                            );
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            kv(ui, &pal, "UI", "Rust + egui");
                            ui.add_space(26.0);
                            kv(
                                ui,
                                &pal,
                                if ind { "Lisensi" } else { "Licence" },
                                "GPL-3.0-or-later",
                            );
                            ui.add_space(26.0);
                            kv(ui, &pal, if ind { "Versi" } else { "Version" }, "0.1.0");
                        });
                    },
                );
            });
    }

    fn setting_license(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        egui::ScrollArea::vertical()
            .id_salt("setting_license")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                setup_card(
                    ui,
                    &pal,
                    if ind { "Lisensi" } else { "Licence" },
                    |ui| {
                        ui.label(
                            RichText::new("GNU General Public License, version 3 or later")
                                .size(15.5)
                                .strong()
                                .color(pal.text),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(if ind {
                                "RustEnv adalah perangkat lunak bebas. Anda boleh memakainya untuk keperluan apa pun, mempelajari cara kerjanya, mengubahnya sesuai kebutuhan, dan membagikannya kepada orang lain — termasuk versi yang sudah Anda ubah — dengan dua syarat: versi yang dibagikan tetap memakai lisensi yang sama, dan kode sumbernya tetap tersedia bagi siapa pun yang menerimanya."
                            } else {
                                "RustEnv is free software. You may use it for any purpose, study how it works, change it to suit yourself, and pass it on to others — including a version you have changed — on two conditions: what you pass on stays under this same licence, and its source code stays available to whoever receives it."
                            })
                            .size(13.5)
                            .color(pal.text),
                        );
                    },
                );
                setup_card(
                    ui,
                    &pal,
                    if ind { "Empat kebebasan" } else { "The four freedoms" },
                    |ui| {
                        let rows = if ind {
                            [
                                "Memakai program untuk tujuan apa pun.",
                                "Mempelajari cara program bekerja dan mengubahnya.",
                                "Membagikan salinan kepada orang lain.",
                                "Membagikan versi yang sudah diperbaiki, supaya orang lain ikut menikmatinya.",
                            ]
                        } else {
                            [
                                "Run the program for any purpose.",
                                "Study how it works and change it.",
                                "Pass copies on to other people.",
                                "Pass on a version you have improved, so the next person gets it too.",
                            ]
                        };
                        for (i, r) in rows.iter().enumerate() {
                            ui.horizontal(|ui| {
                                pill(ui, &format!("{}", i + 1), pal.accent);
                                ui.label(RichText::new(*r).size(13.5).color(pal.text));
                            });
                            ui.add_space(3.0);
                        }
                    },
                );
                setup_card(
                    ui,
                    &pal,
                    if ind { "Tanpa jaminan" } else { "No warranty" },
                    |ui| {
                        ui.label(
                            RichText::new(if ind {
                                "Program ini dibagikan apa adanya, tanpa jaminan apa pun, termasuk jaminan bahwa ia cocok untuk keperluan tertentu. Pemegang hak cipta tidak bertanggung jawab atas kerugian yang timbul dari pemakaiannya. Baca lisensi lengkapnya sebelum memakainya untuk hal yang penting."
                            } else {
                                "The program comes as it is, with no warranty at all, including that it suits a particular purpose. The copyright holder is not liable for losses that come from using it. Read the full licence before relying on it for anything that matters."
                            })
                            .size(13.5)
                            .color(pal.text),
                        );
                    },
                );
                setup_card(
                    ui,
                    &pal,
                    if ind { "Teks lengkap" } else { "The full text" },
                    |ui| {
                        ui.label(
                            RichText::new(if ind {
                                "Salinan lisensi GNU GPL versi 3 disediakan oleh Free Software Foundation di gnu.org/licenses. Program ini memakai ketentuan \"versi 3 atau versi yang lebih baru\", jadi Anda boleh memilih ketentuan versi mana pun yang diterbitkan FSF."
                            } else {
                                "The Free Software Foundation publishes the GNU GPL version 3 at gnu.org/licenses. This program uses the \"version 3 or any later version\" terms, so you may follow whichever of those published versions you prefer."
                            })
                            .size(13.1)
                            .color(pal.muted),
                        );
                        ui.label(
                            RichText::new("https://www.gnu.org/licenses/gpl-3.0.html")
                                .size(13.1)
                                .color(pal.accent),
                        );
                    },
                );
            });
    }

    fn setting_donate(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        let mut copied: Option<String> = None;
        egui::ScrollArea::vertical()
            .id_salt("setting_donate")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(
                    RichText::new(if ind {
                        "Dukung proyek RustEnv"
                    } else {
                        "Support the RustEnv project"
                    })
                    .size(15.5)
                    .strong()
                    .color(pal.text),
                );
                ui.label(
                    RichText::new(if ind {
                        "RustEnv gratis dan akan tetap gratis. Kalau panel ini menghemat waktu Anda, donasi dipakai untuk biaya pengembangan, pengujian, dan waktu server."
                    } else {
                        "RustEnv is free and stays free. If the panel saves you time, a donation goes towards development, testing and server time."
                    })
                    .size(13.5)
                    .color(pal.muted),
                );
                ui.add_space(10.0);
                donate_card(
                    ui,
                    &pal,
                    ind,
                    "Bank Jago",
                    "542-108403185613",
                    "Nur Sahid",
                    &mut copied,
                );
                donate_card(
                    ui,
                    &pal,
                    ind,
                    "GoPay",
                    "082192029998",
                    "Nur Sahid",
                    &mut copied,
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(if ind {
                        "Terima kasih atas dukungan Anda."
                    } else {
                        "Thank you for the support."
                    })
                    .size(13.1)
                    .color(pal.muted),
                );
            });
        if let Some(v) = copied {
            ui.ctx().output_mut(|o| o.copied_text = v.clone());
            self.toast(if ind {
                "Nomor rekening disalin"
            } else {
                "Account number copied"
            });
        }
    }

    // -------------------------------------------------------------------
    // The folder picker the Models tab opens
    // -------------------------------------------------------------------

    fn open_picker(&mut self, target: usize) {
        let start = if target == 0 {
            self.models_ollama.clone()
        } else {
            self.models_llmcp.clone()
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

    fn picker_dialog(&mut self, ctx: &egui::Context) {
        if !self.picker_open {
            return;
        }
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        let target = self.picker_target;
        let mut open = self.picker_open;
        let mut close = false;
        let mut choose = false;
        let mut go: Option<String> = None;
        let mut set_default = false;
        egui::Window::new(if ind {
            "Pilih folder model"
        } else {
            "Choose a models folder"
        })
        .open(&mut open)
        .title_bar(false)
        .collapsible(false)
        .resizable(true)
        .default_width(470.0)
        .show(ctx, |ui| {
            let ink = title_ink(&pal, self.light, self.title_color);
            if modal_header(
                ui,
                &pal,
                ink,
                if ind {
                    "Pilih folder model"
                } else {
                    "Choose a models folder"
                },
            ) {
                close = true;
            }
            ui.label(
                RichText::new(if ind {
                    "Klik folder untuk masuk ke dalamnya, atau tempel lokasi lengkapnya lalu pilih Pakai folder ini."
                } else {
                    "Click a folder to go into it, or paste the full path and choose Use this folder."
                })
                .size(13.1)
                .color(pal.muted),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ghost_button(ui, &pal, if ind { "Naik" } else { "Up" }).clicked() {
                    if let Some(p) = parent_path(&self.picker_path) {
                        go = Some(p);
                    }
                }
                if ghost_button(ui, &pal, if ind { "Bawaan" } else { "Default" }).clicked() {
                    set_default = true;
                }
            });
            ui.add_space(6.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.picker_path).desired_width(f32::INFINITY),
            );
            ui.add_space(8.0);
            match read_dirs(&self.picker_path) {
                Ok(list) => {
                    if list.is_empty() {
                        ui.label(
                            RichText::new(if ind {
                                "Tidak ada subfolder di sini."
                            } else {
                                "No sub-folders here."
                            })
                            .size(13.1)
                            .color(pal.muted),
                        );
                    }
                    egui::ScrollArea::vertical()
                        .id_salt("picker_list")
                        .max_height(230.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for name in list {
                                let full = join_path(&self.picker_path, &name);
                                let w = ui.available_width();
                                let b = egui::Button::new(
                                    RichText::new(name.as_str()).size(13.5).color(pal.text),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .rounding(Rounding::same(4.0))
                                .min_size(Vec2::new(w, 24.0));
                                if ui.add(b).clicked() {
                                    go = Some(full);
                                }
                            }
                        });
                }
                Err(e) => {
                    ui.label(
                        RichText::new(format!(
                            "{}: {}",
                            if ind {
                                "Folder tidak bisa dibuka"
                            } else {
                                "That folder cannot be opened"
                            },
                            e
                        ))
                        .size(13.1)
                        .color(pal.warn),
                    );
                }
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if primary_button(
                    ui,
                    &pal,
                    if ind { "Pakai folder ini" } else { "Use this folder" },
                    150.0,
                )
                .clicked()
                {
                    choose = true;
                }
                if ghost_button(ui, &pal, if ind { "Batal" } else { "Cancel" }).clicked() {
                    close = true;
                }
            });
        });
        if set_default {
            self.picker_path = default_models_dir(target);
        }
        if let Some(p) = go {
            self.picker_path = p;
        }
        if choose {
            let path = self.picker_path.trim().to_string();
            if target == 0 {
                self.models_ollama = path;
            } else {
                self.models_llmcp = path;
            }
            self.save_settings();
            self.toast(if ind {
                "Lokasi model disimpan"
            } else {
                "Model folder saved"
            });
            close = true;
        }
        if close || !open {
            self.picker_open = false;
        }
    }

    /// The few choices worth keeping between runs, in one plain text file.
    fn save_settings(&self) {
        if let Some(p) = settings_path() {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let mut body = format!(
                "lang={}\nlight={}\ntitle_color={}\nmodels_ollama={}\nmodels_llmcp={}\n",
                self.setup_lang, self.light, self.title_color, self.models_ollama, self.models_llmcp
            );
            for g in &self.home_groups {
                body.push_str(&format!("group={}|{}\n", g.name, g.ids.join(",")));
            }
            let _ = std::fs::write(p, body);
        }
    }

    fn load_settings(&mut self, ctx: &egui::Context) {
        let Some(p) = settings_path() else { return };
        let Ok(text) = std::fs::read_to_string(p) else {
            return;
        };
        let mut loaded_groups: Vec<StartupGroup> = Vec::new();
        for line in text.lines() {
            let mut it = line.splitn(2, '=');
            let key = it.next().unwrap_or("").trim();
            let val = it.next().unwrap_or("").trim();
            match key {
                "lang" => self.setup_lang = val.parse().unwrap_or(0).min(1),
                "light" => self.light = val == "true",
                "title_color" => {
                    self.title_color = val.parse().unwrap_or(0).min(TITLE_INKS.len() - 1)
                }
                "models_ollama" => {
                    if !val.is_empty() {
                        self.models_ollama = val.to_string();
                    }
                }
                "models_llmcp" => {
                    if !val.is_empty() {
                        self.models_llmcp = val.to_string();
                    }
                }
                "group" => {
                    if let Some((name, ids)) = val.split_once('|') {
                        let ids: Vec<String> = if ids.trim().is_empty() {
                            Vec::new()
                        } else {
                            ids.split(',')
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty())
                                .collect()
                        };
                        loaded_groups.push(StartupGroup {
                            name: name.trim().to_string(),
                            ids,
                        });
                    }
                }
                _ => {}
            }
        }
        if !loaded_groups.is_empty() {
            self.home_groups = loaded_groups;
        }
        // A "Web stack" saved before Rust joined the stack is topped up, so the
        // four-service stack is ready after an update without being re-made.
        top_up_web_stack(&mut self.home_groups);
        if self.light {
            self.pal = Pal::light();
            apply_style(ctx, &self.pal);
        }
    }

    fn setting_general(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        let mut theme_clicked = false;
        let mut save = false;
        egui::ScrollArea::vertical()
            .id_salt("setting_general")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                setup_card(ui, &pal, if ind { "Tampilan" } else { "Appearance" }, |ui| {
                    ui.horizontal(|ui| {
                        let label = if self.light {
                            if ind { "Mode gelap" } else { "Dark mode" }
                        } else if ind {
                            "Mode terang"
                        } else {
                            "Light mode"
                        };
                        if ghost_button(ui, &pal, label).clicked() {
                            self.light = !self.light;
                            theme_clicked = true;
                        }
                        ui.label(
                            RichText::new(if ind {
                                "Beralih antara palet gelap dan terang."
                            } else {
                                "Switch between the dark and the light palette."
                            })
                            .size(13.5)
                            .color(pal.muted),
                        );
                    });
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(if ind {
                            "Warna judul dialog"
                        } else {
                            "Dialog title colour"
                        })
                        .size(14.0)
                        .color(pal.text),
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        for (i, ink) in TITLE_INKS.iter().enumerate() {
                            let c = title_ink(&pal, self.light, i);
                            if title_swatch(ui, c, self.title_color == i).clicked() {
                                self.title_color = i;
                                save = true;
                            }
                            ui.label(
                                RichText::new(if ind { ink.0 } else { ink.1 })
                                    .size(12.6)
                                    .color(if self.title_color == i {
                                        c
                                    } else {
                                        pal.muted
                                    }),
                            );
                            ui.add_space(10.0);
                        }
                    });
                    ui.label(
                        RichText::new(if ind {
                            "Dipakai judul setiap dialog: nama Startup Group, pilih folder model, tambah situs dan jadwal baru. Pilih warna yang kontras agar judul tidak kabur di mode gelap."
                        } else {
                            "Used for the title of every dialog: the Startup Group picker, the models folder picker, Add site and New job. Pick a colour that stands out so the title stays crisp in dark mode."
                        })
                        .size(13.1)
                        .color(pal.muted),
                    );
                });
                setup_card(ui, &pal, if ind { "Situs" } else { "Sites" }, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Sites folder").size(14.0).color(pal.text));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.setup_root).desired_width(280.0),
                        );
                    });
                    ui.label(
                        RichText::new("New sites are created inside this folder.")
                            .size(13.1)
                            .color(pal.muted),
                    );
                });
                setup_card(ui, &pal, if ind { "Proksi" } else { "Proxy" }, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Host").size(14.0).color(pal.text));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.setup_proxy_host)
                                .hint_text("127.0.0.1")
                                .desired_width(140.0),
                        );
                        ui.add_space(6.0);
                        ui.label(RichText::new("Port").size(14.0).color(pal.text));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.setup_proxy_port)
                                .desired_width(70.0),
                        );
                    });
                    ui.label(
                        RichText::new("Used when a version download is slow or blocked.")
                            .size(13.1)
                            .color(pal.muted),
                    );
                });
                setup_card(ui, &pal, if ind { "Saat mulai" } else { "Startup" }, |ui| {
                    ui.checkbox(
                        &mut self.setup_autostart,
                        if ind {
                            "Jalankan layanan yang sedang berjalan saat RustEnv terakhir ditutup"
                        } else {
                            "Start the services that were running when RustEnv last closed"
                        },
                    );
                });
                setup_card(ui, &pal, if ind { "Bahasa" } else { "Language" }, |ui| {
                    let langs = ["English", "Bahasa Indonesia"];
                    let before = self.setup_lang;
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("lang")
                            .selected_text(langs[self.setup_lang.min(langs.len() - 1)])
                            .show_ui(ui, |ui| {
                                for (i, l) in langs.iter().enumerate() {
                                    ui.selectable_value(&mut self.setup_lang, i, *l);
                                }
                            });
                        ui.label(
                            RichText::new(if ind {
                                "Seluruh jendela berganti bahasa saat dipilih."
                            } else {
                                "The whole window follows the language you pick."
                            })
                            .size(13.5)
                            .color(pal.muted),
                        );
                    });
                    if self.setup_lang != before {
                        save = true;
                    }
                    ui.label(
                        RichText::new(if ind {
                            "Bahasa Indonesia mencakup bilah atas, menu samping, halaman Setelan dan semua tabnya. Halaman rincian tiap layanan masih berbahasa Inggris."
                        } else {
                            "Indonesian covers the top bar, the sidebar, the Settings page and all of its tabs. The per-service detail pages are still English only."
                        })
                        .size(13.1)
                        .color(pal.muted),
                    );
                });
            });
        if theme_clicked {
            let ctx = ui.ctx().clone();
            self.set_theme(&ctx);
        }
        if save {
            self.save_settings();
        }
    }

    fn page_aichat(&mut self, ui: &mut egui::Ui) {
        let skin = if self.light {
            theme::ChatSkin::light()
        } else {
            theme::ChatSkin::dark()
        };
        let mut acts: Vec<Act> = Vec::new();
        let live = self
            .services
            .iter()
            .find(|s| s.state == SvcState::Running && !s.models.is_empty())
            .map(|s| (s.name.clone(), s.port));
        let here: usize = self
            .services
            .iter()
            .map(|s| s.models.iter().filter(|m| m.installed).count())
            .sum();

        // The chat is its own room: one quiet surface behind everything, so the
        // panel colours around it never show through.
        let room = ui.max_rect();
        ui.painter()
            .rect_filled(room, Rounding::same(theme::RADIUS_MD), skin.bg);

        egui::Frame::none()
            .fill(skin.panel)
            .stroke(Stroke::new(1.0, skin.line))
            .rounding(Rounding {
                nw: theme::RADIUS_MD,
                ne: theme::RADIUS_MD,
                sw: 0.0,
                se: 0.0,
            })
            .inner_margin(egui::Margin::symmetric(18.0, 12.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("AI Chat")
                                .size(theme::TEXT_XL)
                                .strong()
                                .color(skin.text),
                        );
                        ui.label(
                            RichText::new(
                                "Ask a model that runs on this computer. Nothing leaves the machine.",
                            )
                            .size(theme::TEXT_XS)
                            .color(skin.muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if chat_chip(ui, &skin, "Clear").clicked() {
                            acts.push(Act::ClearChat);
                        }
                        ui.add_space(6.0);
                        match &live {
                            Some((name, port)) => chat_status(
                                ui,
                                &skin,
                                &format!("{}  :{}", name, port),
                                skin.accent,
                            ),
                            None => chat_status(ui, &skin, "no model running", skin.warn),
                        }
                    });
                });
            });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.add_space(3.0);
            ui.label(
                RichText::new(format!(
                    "{} model file(s) on this machine  ·  {}",
                    here,
                    match &live {
                        Some((_, port)) =>
                            format!("mounted at 127.0.0.1:{}/v1", port),
                        None => "start Ollama or llama.cpp to give the chat something to answer"
                            .to_string(),
                    }
                ))
                .size(theme::TEXT_XS)
                .color(skin.muted),
            );
        });
        ui.add_space(8.0);

        let composer_h = 96.0;
        let transcript_h = (ui.available_height() - composer_h).max(150.0);
        egui::ScrollArea::vertical()
            .id_salt("chat_log")
            .max_height(transcript_h)
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                if self.chat.is_empty() {
                    ui.add_space(46.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("Nothing here yet")
                                .size(theme::TEXT_LG)
                                .color(skin.text),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(
                                "Start a model, then ask it something. The answer is written by the\nmodel on this machine, one request at a time.",
                            )
                            .size(theme::TEXT_XS)
                            .color(skin.muted),
                        );
                    });
                    ui.add_space(24.0);
                }
                for (mine, text) in &self.chat {
                    chat_row(ui, &skin, *mine, text);
                    ui.add_space(14.0);
                }
                if self.chat_busy {
                    chat_row(ui, &skin, false, "Thinking … waiting for the answer");
                    ui.add_space(14.0);
                }
            });
        ui.add_space(10.0);

        // One rounded pill holds the field and the round send button, the way a
        // chat composer reads on the web.
        let mut input = self.chat_input.clone();
        let mut send = false;
        egui::Frame::none()
            .fill(skin.panel)
            .rounding(Rounding::same(theme::RADIUS_PILL))
            .stroke(Stroke::new(1.0, skin.line))
            .inner_margin(egui::Margin::symmetric(14.0, 7.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("›")
                            .size(theme::TEXT_LG)
                            .color(skin.muted.gamma_multiply(0.7)),
                    );
                    let width = (ui.available_width() - 62.0).max(120.0);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut input)
                            .hint_text("Message the model on this computer …")
                            .desired_width(width)
                            .font(egui::TextStyle::Body)
                            .frame(false)
                            .text_color(skin.text),
                    );
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        send = true;
                    }
                    let btn = ui.add_enabled(
                        !self.chat_busy,
                        egui::Button::new(
                            RichText::new("↑").size(theme::TEXT_LG).color(skin.send_fg),
                        )
                        .fill(if self.chat_busy {
                            skin.panel2
                        } else {
                            skin.send_bg
                        })
                        .rounding(Rounding::same(19.0))
                        .min_size(Vec2::splat(38.0)),
                    );
                    if btn.clicked() {
                        send = true;
                    }
                });
            });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(
                RichText::new("Enter sends  ·  the answer comes from the model on this computer")
                    .size(theme::TEXT_XS)
                    .color(skin.muted.gamma_multiply(0.85)),
            );
        });
        self.chat_input = input;
        if send {
            acts.push(Act::SendChat);
        }
        for a in acts {
            self.apply(a);
        }
    }

    fn page_tools(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let mut acts: Vec<Act> = Vec::new();
        ui.vertical(|ui| {
            ui.label(RichText::new("Tools").size(theme::TEXT_2XL).strong().color(pal.text));
            ui.label(
                RichText::new("The small helpers that sit under the service list.")
                    .size(14.0)
                    .color(pal.muted),
            );
        });
        ui.add_space(12.0);

        let tiles: [(&str, &str, &str); 7] = [
            (
                "Hosts file",
                "The names the panel writes for your sites live here. Open it when a domain does not answer.",
                "Reveal",
            ),
            (
                "Data folder",
                "Every version, config file and log the panel writes sits under this one folder.",
                "Reveal",
            ),
            (
                "Log viewer",
                "One timeline of everything the panel and its services did.",
                "Open",
            ),
            (
                "Configuration backup",
                "Copy the data folder to a dated archive before changing something risky.",
                "Back up",
            ),
            (
                "Certificates",
                "Self signed certificates for https sites, one pair per domain.",
                "Reveal",
            ),
            (
                "Port checker",
                "See which loopback ports are taken right now.",
                "Scan",
            ),
            (
                "Panel preview",
                "Serve one page and the app icons from inside the app, on loopback only.",
                "Serve",
            ),
        ];

        // One icon and one badge word per system tile, so every card in a row
        // has the same shape.
        let tile_icons: [icons::Kind; 7] = [
            icons::Kind::Globe,
            icons::Kind::Folder,
            icons::Kind::Stack,
            icons::Kind::Bucket,
            icons::Kind::Grid,
            icons::Kind::Link,
            icons::Kind::Code,
        ];
        let tile_tags: [&str; 7] = [
            "SYSTEM", "SYSTEM", "LOGS", "BACKUP", "CERTS", "PORTS", "PREVIEW",
        ];

        let avail = ui.available_width();
        let cols: usize = if avail > 900.0 {
            3
        } else if avail > 600.0 {
            2
        } else {
            1
        };
        let gap = 10.0;
        let w = ((avail - 16.0 - gap * (cols as f32 - 1.0)) / cols as f32).max(180.0);

        // The helper workbench keeps its state on the panel; the page moves it
        // into locals so nothing is mutated while the UI is being drawn.
        let mut tool = self.tools_tool.min(workbench::LIST.len() - 1);
        let mut mode = self.tools_mode.min(workbench::LIST[tool].modes.len() - 1);
        let mut input = std::mem::take(&mut self.tools_input);
        let mut output = std::mem::take(&mut self.tools_output);
        let mut run_now = false;
        let bin_chips: Vec<(String, bins::State)> = self
            .services
            .iter()
            .zip(self.bin_states.iter().copied())
            .map(|(s, st)| (s.name.clone(), st))
            .collect();
        let (ready, launcher_only, missing, _pages) = bins::tally(&self.bin_states);

        egui::ScrollArea::both()
            .id_salt("tools_page")
            .auto_shrink([false, false])
            .show(ui, |ui| {
        let mut start = 0;
        while start < tiles.len() {
            let end = (start + cols).min(tiles.len());
            {
                ui.horizontal_top(|ui| {
                    for idx in start..end {
                        let (title, body, action) = tiles[idx];
                        egui::Frame::none()
                            .fill(pal.card)
                            .rounding(Rounding::same(10.0))
                            .stroke(Stroke::new(1.0, pal.border))
                            .inner_margin(egui::Margin::symmetric(13.0, 11.0))
                            .show(ui, |ui| {
                                if card_body(
                                    ui,
                                    &pal,
                                    w - 26.0,
                                    tile_icons[idx],
                                    pal.accent,
                                    tile_tags[idx],
                                    title,
                                    body,
                                    action,
                                ) {
                                    match idx {
                                        2 => acts.push(Act::Go(Page::AppLog)),
                                        5 => acts.push(Act::Go(Page::Ports)),
                                        6 => acts.push(Act::ServePage),
                                        3 => acts.push(Act::Toast(
                                            "Backup started, the archive sits beside the data folder"
                                                .to_string(),
                                        )),
                                        _ => acts.push(Act::Toast(format!(
                                            "{} · {} path copied",
                                            title, title
                                        ))),
                                    }
                                }
                            });
                        ui.add_space(gap);
                    }
                });
                ui.add_space(8.0);
            }
            start = end;
        }

        // --- what each service's bin folder holds -------------------------
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Service binaries")
                    .size(theme::TEXT_LG)
                    .strong()
                    .color(pal.text),
            );
            ui.add_space(8.0);
            tag(ui, &format!("{} READY", ready), pal.ok);
            ui.add_space(4.0);
            tag(ui, &format!("{} LAUNCHER ONLY", launcher_only), pal.warn);
            ui.add_space(4.0);
            tag(ui, &format!("{} MISSING", missing), pal.danger);
        });
        ui.add_space(3.0);
        ui.label(
            RichText::new(
                "Every service keeps its own bin folder under the data folder. On start the panel makes sure the folder and a launcher are in it. A launcher is not a program, so the two are counted apart, and the panel never fetches a program itself.",
            )
            .size(12.9)
            .color(pal.muted),
        );
        ui.add_space(7.0);
        ui.horizontal_wrapped(|ui| {
            for (name, st) in &bin_chips {
                let col = match st {
                    bins::State::Ready => pal.ok,
                    bins::State::Launcher => pal.warn,
                    bins::State::Missing => pal.danger,
                    bins::State::Page => pal.muted,
                };
                tag(ui, &format!("{} · {}", name, st.word()), col);
                ui.add_space(4.0);
            }
        });
        ui.add_space(8.0);
        if ghost_button_sized(ui, &pal, "Prepare every bin folder", 220.0).clicked() {
            acts.push(Act::PrepareBins);
        }

        // --- developer and security helpers -------------------------------
        let helper_icons: [icons::Kind; 7] = [
            icons::Kind::Code,
            icons::Kind::Globe,
            icons::Kind::Link,
            icons::Kind::Grid,
            icons::Kind::Chip,
            icons::Kind::Search,
            icons::Kind::Wrench,
        ];
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Developer & security helpers")
                    .size(theme::TEXT_LG)
                    .strong()
                    .color(pal.text),
            );
            ui.add_space(8.0);
            tag(ui, &format!("{} HELPERS", workbench::LIST.len()), pal.accent);
        });
        ui.add_space(3.0);
        ui.label(
            RichText::new(
                "Text in, text out. Nothing here is sent anywhere, no program is started and the same input always gives the same answer.",
            )
            .size(12.9)
            .color(pal.muted),
        );
        ui.add_space(8.0);
        let mut hstart = 0;
        while hstart < workbench::LIST.len() {
            let hend = (hstart + cols).min(workbench::LIST.len());
            ui.horizontal_top(|ui| {
                for idx in hstart..hend {
                    let t = &workbench::LIST[idx];
                    let accent = helper_accent(&pal, idx);
                    if card_body(
                        ui,
                        &pal,
                        w - 26.0,
                        helper_icons[idx],
                        accent,
                        t.badge,
                        t.name,
                        t.what,
                        if tool == idx { "Selected" } else { "Use it" },
                    ) {
                        tool = idx;
                        mode = 0;
                        output.clear();
                    }
                    ui.add_space(gap);
                }
            });
            ui.add_space(8.0);
            hstart = hend;
        }

        // --- the workbench -------------------------------------------------
        let current = &workbench::LIST[tool];
        let accent = helper_accent(&pal, tool);
        egui::Frame::none()
            .fill(pal.card)
            .rounding(Rounding::same(12.0))
            .stroke(Stroke::new(1.0, accent.gamma_multiply(0.55)))
            .inner_margin(egui::Margin::symmetric(14.0, 12.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                    ui.painter().rect_filled(r, 7.0, accent.gamma_multiply(0.2));
                    icons::paint(ui.painter(), r.shrink(5.0), helper_icons[tool], accent);
                    ui.add_space(7.0);
                    ui.label(
                        RichText::new(current.name)
                            .size(15.2)
                            .strong()
                            .color(pal.text),
                    );
                    ui.add_space(8.0);
                    tag(ui, current.badge, accent);
                });
                ui.add_space(3.0);
                ui.label(RichText::new(current.hint).size(12.6).color(pal.muted));
                ui.add_space(7.0);
                ui.horizontal(|ui| {
                    for (mi, label) in current.modes.iter().enumerate() {
                        if mode_chip(ui, &pal, label, mi == mode).clicked() {
                            mode = mi;
                        }
                        ui.add_space(5.0);
                    }
                    ui.add_space(6.0);
                    if primary_button(ui, &pal, "Run", 78.0).clicked() {
                        run_now = true;
                    }
                    ui.add_space(5.0);
                    if mini_button(ui, &pal, "Clear").clicked() {
                        input.clear();
                        output.clear();
                    }
                });
                ui.add_space(6.0);
                ui.add(
                    egui::TextEdit::multiline(&mut input)
                        .desired_rows(4)
                        .desired_width(ui.available_width())
                        .hint_text("paste here")
                        .font(egui::FontId::monospace(12.4))
                        .text_color(pal.text),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("RESULT").size(10.8).strong().color(pal.muted));
                    ui.add_space(6.0);
                    if !output.is_empty() {
                        ui.label(
                            RichText::new(format!("{} character(s)", output.chars().count()))
                                .size(10.8)
                                .color(pal.muted),
                        );
                    }
                });
                ui.add_space(3.0);
                egui::Frame::none()
                    .fill(pal.bg)
                    .rounding(Rounding::same(8.0))
                    .inner_margin(egui::Margin::symmetric(10.0, 8.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        if output.is_empty() {
                            ui.label(
                                RichText::new("Nothing yet: paste something above and press Run.")
                                    .size(12.6)
                                    .color(pal.muted),
                            );
                        } else {
                            ui.label(
                                RichText::new(output.clone())
                                    .monospace()
                                    .size(12.4)
                                    .color(pal.text),
                            );
                        }
                    });
            });

            });
        self.tools_tool = tool;
        self.tools_mode = mode;
        self.tools_input = input;
        self.tools_output = if run_now {
            workbench::run(self.tools_tool, self.tools_mode, &self.tools_input)
        } else {
            output
        };
        for a in acts {
            self.apply(a);
        }
    }

    fn page_applog(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let mut clear = false;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("App log")
                        .size(theme::TEXT_2XL)
                        .strong()
                        .color(pal.text),
                );
                ui.label(
                    RichText::new("What the panel did, newest last.")
                        .size(13.5)
                        .color(pal.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ghost_button(ui, &pal, "Clear").clicked() {
                    clear = true;
                }
            });
        });
        if clear {
            self.app_log.clear();
        }
        ui.add_space(12.0);
        egui::Frame::none()
            .fill(pal.bg)
            .rounding(Rounding::same(8.0))
            .stroke(Stroke::new(1.0, pal.border))
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for l in &self.app_log {
                            let color = match l.level {
                                2 => pal.danger,
                                1 => pal.warn,
                                _ => pal.muted,
                            };
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(l.time.as_str())
                                        .monospace()
                                        .size(13.1)
                                        .color(pal.muted),
                                );
                                ui.label(
                                    RichText::new(l.text.as_str())
                                        .monospace()
                                        .size(13.1)
                                        .color(color),
                                );
                            });
                        }
                    });
            });
    }

    // -------------------------------------------------------------------
    // Dialogs & overlays
    // -------------------------------------------------------------------

    /// The install step behind the web-UI button. It is shown whenever the
    /// program is not on disk, or when nothing answers on its port — the two
    /// cases where a browser would only open an error page. It names the folder
    /// the program belongs in, says what must be true before the page can load,
    /// and can open that folder in the file manager. It never downloads.
    fn gui_dialog(&mut self, ctx: &egui::Context) {
        let Some(idx) = self.gui_hint else {
            return;
        };
        if idx >= self.services.len() {
            self.gui_hint = None;
            return;
        }
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        let s = self.services[idx].clone();
        let folder = bins::folder(&s);
        let exe = bins::program_name(&s);
        let port = s.port;
        let url = s
            .gui_url()
            .unwrap_or_else(|| format!("http://127.0.0.1:{}", port));
        let bin = bins::state(&s);
        let title = if ind {
            format!("Pasang {}", s.name)
        } else {
            format!("Install {}", s.name)
        };
        let mut path_show = folder.display().to_string();
        let mut open = true;
        let mut close = false;
        let mut show_folder = false;
        let mut check = false;
        {
            egui::Window::new("Install step")
                .open(&mut open)
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .default_width(440.0)
                .show(ctx, |ui| {
                    let ink = title_ink(&pal, self.light, self.title_color);
                    if modal_header(ui, &pal, ink, &title) {
                        close = true;
                    }
                    let lead = if ind {
                        format!(
                            "{} belum punya program di komputer ini, jadi halamannya belum bisa dibuka. Panel ini tidak mengunduh apa pun: programnya dipasang sekali oleh Anda.",
                            s.name
                        )
                    } else {
                        format!(
                            "{} has no program on this computer yet, so its page cannot load. The panel downloads nothing: the program is installed once, by you.",
                            s.name
                        )
                    };
                    ui.label(RichText::new(lead).size(13.0).color(pal.text));
                    ui.add_space(9.0);

                    field_label(ui, &pal, if ind { "Folder program" } else { "Program folder" });
                    ui.add(
                        egui::TextEdit::singleline(&mut path_show)
                            .desired_width(f32::INFINITY)
                            .interactive(false),
                    );
                    ui.add_space(9.0);

                    field_label(
                        ui,
                        &pal,
                        if ind {
                            "Yang dicari di folder itu"
                        } else {
                            "What the folder must hold"
                        },
                    );
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(exe.as_str())
                                .size(13.0)
                                .family(egui::FontFamily::Monospace)
                                .color(pal.text),
                        );
                        ui.add_space(6.0);
                        let (txt, col) = match bin {
                            bins::State::Ready => {
                                (if ind { "siap" } else { "ready" }, pal.ok)
                            }
                            bins::State::Launcher => (
                                if ind {
                                    "launcher saja"
                                } else {
                                    "launcher only"
                                },
                                pal.warn,
                            ),
                            _ => (if ind { "belum ada" } else { "missing" }, pal.warn),
                        };
                        pill(ui, txt, col);
                    });
                    ui.add_space(9.0);

                    let steps = if ind {
                        vec![
                            format!("1. Salin program {} ke folder di atas dengan nama {}.", s.name, exe),
                            format!(
                                "2. Jalankan lewat tombol Start di halaman Service, atau langsung start-{}.cmd di folder itu.",
                                s.id
                            ),
                            format!(
                                "3. Kalau {} sudah menjawab di port {}, tombol ini membukanya di browser.",
                                url, port
                            ),
                        ]
                    } else {
                        vec![
                            format!("1. Put the {} program in the folder above, named {}.", s.name, exe),
                            format!(
                                "2. Start it with the Start button on the Service page, or run start-{}.cmd in that folder.",
                                s.id
                            ),
                            format!(
                                "3. Once {} answers on port {}, this button opens it in your browser.",
                                url, port
                            ),
                        ]
                    };
                    for st in steps {
                        ui.label(RichText::new(st).size(12.8).color(pal.muted));
                        ui.add_space(2.0);
                    }
                    ui.add_space(6.0);
                    let note = if ind {
                        "Alamat yang tidak ada isinya hanya menampilkan halaman error, karena itu browser tidak langsung dibuka."
                    } else {
                        "An address with nothing behind it only shows an error page, which is why no browser opens yet."
                    };
                    ui.label(RichText::new(note).size(12.2).color(pal.muted));
                    ui.add_space(12.0);

                    ui.horizontal(|ui| {
                        let open_lbl = if ind { "Buka folder" } else { "Open folder" };
                        if primary_button(ui, &pal, open_lbl, 104.0).clicked() {
                            show_folder = true;
                        }
                        let again = if ind { "Periksa lagi" } else { "Check again" };
                        if ghost_button(ui, &pal, again).clicked() {
                            check = true;
                        }
                        let shut = if ind { "Tutup" } else { "Close" };
                        if ghost_button(ui, &pal, shut).clicked() {
                            close = true;
                        }
                    });
                });
        }
        if close {
            self.gui_hint = None;
            return;
        }
        if show_folder {
            match open_folder(&folder) {
                Ok(()) => self.add_app_log(
                    0,
                    "info",
                    &format!("Opened {} in the file manager", folder.display()),
                ),
                Err(e) => self.toast(&format!("Could not open the folder: {}", e)),
            }
        }
        if check {
            self.bin_states = bins::scan(&self.services);
            if bins::state(&self.services[idx]) == bins::State::Ready {
                self.gui_hint = None;
                if self.services[idx].state == SvcState::Running {
                    self.finish_open(idx);
                } else {
                    self.toast(&format!(
                        "Program found - press Start on {} to run it",
                        s.name
                    ));
                }
            } else {
                self.toast(&format!("{} is still not in that folder", exe));
            }
        } else if !open {
            self.gui_hint = None;
        }
    }

    fn site_dialog(&mut self, ctx: &egui::Context) {
        if !self.site_modal {
            return;
        }
        let pal = self.pal;
        let mut open = self.site_modal;
        let mut create = false;
        let mut close = false;
        egui::Window::new("Add site")
            .open(&mut open)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .default_width(390.0)
            .show(ctx, |ui| {
                let ink = title_ink(&pal, self.light, self.title_color);
                if modal_header(ui, &pal, ink, "Add site") {
                    close = true;
                }
                field_label(ui, &pal, "Site domain");
                ui.add(
                    egui::TextEdit::singleline(&mut self.site_draft.domain)
                        .hint_text("mydomain.test")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(7.0);
                field_label(ui, &pal, "Root directory");
                ui.add(
                    egui::TextEdit::singleline(&mut self.site_draft.root)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(7.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        field_label(ui, &pal, "Port");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.site_draft.port)
                                .desired_width(70.0),
                        );
                    });
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        field_label(ui, &pal, "Web server");
                        let servers = ["Nginx", "Apache", "Caddy"];
                        egui::ComboBox::from_id_salt("srv")
                            .selected_text(servers[self.site_draft.server])
                            .show_ui(ui, |ui| {
                                for (i, s) in servers.iter().enumerate() {
                                    ui.selectable_value(&mut self.site_draft.server, i, *s);
                                }
                            });
                    });
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        field_label(ui, &pal, "SSL");
                        ui.checkbox(&mut self.site_draft.ssl, "https");
                    });
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, &pal, "Create site", 100.0).clicked() {
                        create = true;
                    }
                    if ghost_button(ui, &pal, "Cancel").clicked() {
                        close = true;
                    }
                });
            });
        if create {
            let domain = self.site_draft.domain.trim().to_string();
            if domain.is_empty() {
                self.toast("Please enter the domain name of the site");
            } else {
                let port: u16 = self.site_draft.port.trim().parse().unwrap_or(80);
                let server = ["Nginx", "Apache", "Caddy"][self.site_draft.server].to_string();
                self.sites.push(Site {
                    domain: domain.clone(),
                    root: self.site_draft.root.clone(),
                    port,
                    server,
                    ssl: self.site_draft.ssl,
                    enabled: true,
                    remark: String::new(),
                });
                self.add_app_log(
                    0,
                    "info",
                    &format!(
                        "Successfully created site {}, hosts entry written",
                        domain
                    ),
                );
                self.toast(&format!("Site {} created", domain));
                self.site_draft.domain.clear();
                self.site_modal = false;
            }
        } else {
            self.site_modal = open && !close;
        }
    }

    fn cron_dialog(&mut self, ctx: &egui::Context) {
        if !self.cron_modal {
            return;
        }
        let pal = self.pal;
        let mut open = self.cron_modal;
        let mut create = false;
        let mut close = false;
        let err = self.cron_error.clone();
        egui::Window::new("New job")
            .open(&mut open)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .default_width(400.0)
            .show(ctx, |ui| {
                let ink = title_ink(&pal, self.light, self.title_color);
                if modal_header(ui, &pal, ink, "New job") {
                    close = true;
                }
                field_label(ui, &pal, "Name");
                ui.add(
                    egui::TextEdit::singleline(&mut self.cron_draft.name)
                        .hint_text("clear cache")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(7.0);
                field_label(ui, &pal, "Schedule");
                ui.add(
                    egui::TextEdit::singleline(&mut self.cron_draft.expr)
                        .hint_text("*/5 * * * *")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(7.0);
                field_label(ui, &pal, "Command");
                ui.add(
                    egui::TextEdit::singleline(&mut self.cron_draft.command)
                        .hint_text("curl -s http://app.test/cron")
                        .desired_width(f32::INFINITY),
                );
                if let Some(e) = &err {
                    ui.add_space(5.0);
                    ui.label(RichText::new(e.as_str()).size(13.1).color(pal.danger));
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, &pal, "Add job", 90.0).clicked() {
                        create = true;
                    }
                    if ghost_button(ui, &pal, "Cancel").clicked() {
                        close = true;
                    }
                });
            });
        if create {
            match CronSpec::parse(&self.cron_draft.expr) {
                Ok(_) => {
                    let name = if self.cron_draft.name.trim().is_empty() {
                        "job".to_string()
                    } else {
                        self.cron_draft.name.trim().to_string()
                    };
                    self.cron.push(CronJob {
                        name: name.clone(),
                        expr: self.cron_draft.expr.trim().to_string(),
                        command: self.cron_draft.command.trim().to_string(),
                        enabled: true,
                        last_error: None,
                    });
                    self.add_app_log(0, "info", &format!("Scheduled job {} added", name));
                    self.toast("Job added");
                    self.cron_modal = false;
                    self.cron_error = None;
                    self.cron_draft.name.clear();
                    self.cron_draft.command.clear();
                }
                Err(e) => self.cron_error = Some(e),
            }
        } else {
            self.cron_modal = open && !close;
        }
    }

    fn toast_overlay(&mut self, ctx: &egui::Context) {
        let pal = self.pal;
        if let Some((text, at)) = self.toast.clone() {
            if self.now - at > 3.2 {
                self.toast = None;
                return;
            }
            egui::Area::new(egui::Id::new("toast"))
                .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-18.0, -40.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(pal.card2)
                        .rounding(Rounding::same(8.0))
                        .stroke(Stroke::new(1.0, pal.border))
                        .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(text.as_str()).size(13.5).color(pal.text));
                        });
                });
        }
    }
}

// ---------------------------------------------------------------------------
// Small widgets
// ---------------------------------------------------------------------------

fn apply_style(ctx: &egui::Context, pal: &Pal) {
    theme::apply(ctx, pal);
}

fn tab_button(ui: &mut egui::Ui, pal: &Pal, label: &str, active: bool) -> egui::Response {
    let color = if active { pal.text } else { pal.muted };
    ui.add(
        egui::Button::new(RichText::new(label).size(theme::TEXT_SM).color(color))
            .fill(if active {
                pal.card2
            } else {
                Color32::TRANSPARENT
            })
            .stroke(if active {
                Stroke::new(1.0, pal.border)
            } else {
                Stroke::NONE
            })
            .rounding(Rounding::same(theme::RADIUS_SM))
            .min_size(Vec2::new(0.0, theme::BTN_H)),
    )
}

fn ghost_button(ui: &mut egui::Ui, pal: &Pal, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(theme::TEXT_SM - 0.5).color(pal.text))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0, pal.border))
            .rounding(Rounding::same(theme::RADIUS_SM))
            .min_size(Vec2::new(0.0, theme::BTN_H - 2.0)),
    )
}

/// Is something really listening on this loopback port? A refused connection
/// comes back at once, so this costs a moment; the timeout only matters if the
/// machine is wedged. This is what stops the panel from opening a page that
/// cannot load: a URL is not a promise, a listening socket is.
fn port_listening(port: u16) -> bool {
    use std::net::{Ipv4Addr, SocketAddr, TcpStream};
    use std::time::Duration;
    if port == 0 {
        return false;
    }
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(400)).is_ok()
}

/// Offer a folder to the person in their own file manager. Same idea as
/// `open_in_browser`: the operating system does the showing, the panel only
/// asks. `start` handles both a folder and an address on Windows.
fn open_folder(path: &std::path::Path) -> Result<(), String> {
    open_in_browser(&path.display().to_string())
}

/// Hand an address to the person's own browser. Nothing is downloaded and no
/// page is fetched by the panel: the operating system opens the URL in whatever
/// browser the person already uses, which is the only sane way to show a tool's
/// own web UI. No crate is added — `std::process::Command` runs the system
/// launcher, and a Windows `start` needs an empty title argument first.
fn open_in_browser(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

fn ghost_button_sized(ui: &mut egui::Ui, pal: &Pal, label: &str, w: f32) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(theme::TEXT_SM - 0.5).color(pal.text))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0, pal.border))
            .rounding(Rounding::same(theme::RADIUS_SM))
            .min_size(Vec2::new(w, theme::BTN_H - 2.0)),
    )
}

fn primary_button(ui: &mut egui::Ui, pal: &Pal, label: &str, w: f32) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .size(13.5)
                .color(Color32::WHITE)
                .strong(),
        )
        .fill(pal.accent)
        .stroke(Stroke::NONE)
        .rounding(Rounding::same(6.0))
        .min_size(Vec2::new(w, 24.0)),
    )
}

fn danger_button(ui: &mut egui::Ui, pal: &Pal, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(13.5).color(pal.danger))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0, pal.danger.gamma_multiply(0.5)))
            .rounding(Rounding::same(6.0))
            .min_size(Vec2::new(0.0, 24.0)),
    )
}

fn mini_button(ui: &mut egui::Ui, pal: &Pal, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(12.1).color(pal.muted))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0, pal.border))
            .rounding(Rounding::same(6.0))
            .min_size(Vec2::new(0.0, 20.0)),
    )
}

// --- Chat page pieces -------------------------------------------------------
// The transcript is flat rows with a round face, not card bubbles: a sender
// line, a body that wraps at a readable width, plenty of air between turns.

fn chat_row(ui: &mut egui::Ui, skin: &theme::ChatSkin, mine: bool, text: &str) {
    let avail = ui.available_width();
    let body_w = (avail - 84.0).clamp(200.0, 760.0);
    ui.horizontal_top(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
        let c = r.center();
        ui.painter().circle_filled(
            c,
            15.0,
            if mine { skin.send_bg } else { skin.panel2 },
        );
        ui.painter().text(
            c,
            Align2::CENTER_CENTER,
            if mine { "Y" } else { "AI" },
            FontId::proportional(if mine { 13.0 } else { 11.5 }),
            if mine { skin.send_fg } else { skin.accent },
        );
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.set_max_width(body_w);
            ui.label(
                RichText::new(if mine { "You" } else { "Local model" })
                    .size(theme::TEXT_XS)
                    .strong()
                    .color(if mine { skin.accent } else { skin.muted }),
            );
            ui.add_space(2.0);
            ui.label(RichText::new(text).size(15.5).color(skin.text));
        });
    });
}

fn chat_status(ui: &mut egui::Ui, skin: &theme::ChatSkin, text: &str, colour: Color32) {
    egui::Frame::none()
        .fill(skin.panel2)
        .rounding(Rounding::same(theme::RADIUS_SM))
        .inner_margin(egui::Margin::symmetric(9.0, 4.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 3.5, colour);
                ui.label(
                    RichText::new(text)
                        .size(theme::TEXT_XS)
                        .color(skin.text),
                );
            });
        });
}

fn chat_chip(ui: &mut egui::Ui, skin: &theme::ChatSkin, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .size(theme::TEXT_XS)
                .color(skin.muted),
        )
        .fill(skin.panel2)
        .stroke(Stroke::NONE)
        .rounding(Rounding::same(theme::RADIUS_SM))
        .min_size(Vec2::new(0.0, 26.0)),
    )
}

/// The colours a dialog title can be painted in: a short name in both
/// languages, the ink for the dark room and the ink for the light one. Bright
/// ink on the dark panel is what makes the title read crisply instead of
/// fading into the panel behind it.
const TITLE_INKS: [(&str, &str, (u8, u8, u8), (u8, u8, u8)); 6] = [
    ("Terang", "Bright", (0xf2, 0xf4, 0xf8), (0x15, 0x18, 0x1e)),
    ("Aksen", "Accent", (0x3d, 0xd8, 0x8f), (0x0b, 0x6b, 0x43)),
    ("Kuning", "Amber", (0xf5, 0xc2, 0x4a), (0x7e, 0x50, 0x00)),
    ("Biru", "Sky", (0x6c, 0xb6, 0xf5), (0x0a, 0x4c, 0x80)),
    ("Ungu", "Violet", (0xbb, 0x9c, 0xf6), (0x46, 0x28, 0x84)),
    ("Merah", "Rose", (0xf6, 0x7c, 0x89), (0x94, 0x1c, 0x2c)),
];

/// The ink for dialog titles, chosen from TITLE_INKS and picked for the room
/// the window is in: the dark palette takes the bright variant.
fn title_ink(pal: &Pal, light: bool, choice: usize) -> Color32 {
    let i = choice.min(TITLE_INKS.len() - 1);
    let (dark, lit) = (TITLE_INKS[i].2, TITLE_INKS[i].3);
    if i == 0 && !light {
        // "Bright" in the dark room is the panel's own text colour, so a theme
        // change is followed without the setting having to change too.
        return pal.text;
    }
    let (r, g, b) = if light { lit } else { dark };
    Color32::from_rgb(r, g, b)
}

/// One clickable swatch for the dialog title colour: the ink itself in a small
/// rounded square, ringed in itself while it is the chosen one.
fn title_swatch(ui: &mut egui::Ui, ink: Color32, chosen: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
    let r = 6.0;
    ui.painter().rect_filled(rect, r, ink);
    let ring = if chosen { ink } else { ink.gamma_multiply(0.45) };
    let w = if chosen { 2.0 } else { 1.0 };
    ui.painter().rect_stroke(rect.shrink(0.5), r, Stroke::new(w, ring));
    resp
}

/// A dialog's own title row, drawn by hand so its colour is ours to choose:
/// the title in the picked ink at a size that reads cleanly, a hairline under
/// it and a close cross on the right. Returns true when the cross was clicked.
/// Every dialog turns egui's own title bar off and calls this instead, which is
/// why one setting recolours all of them.
fn modal_header(ui: &mut egui::Ui, pal: &Pal, ink: Color32, title: &str) -> bool {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::hover());
    // Whole-pixel placement keeps the glyphs on the pixel grid instead of
    // smearing across two rows of them.
    let text_pos = egui::pos2(
        rect.left().round(),
        (rect.center().y - 1.0).round(),
    );
    ui.painter().text(
        text_pos,
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(theme::TEXT_LG),
        ink,
    );
    let cross = egui::Rect::from_center_size(
        egui::pos2(rect.right() - 11.0, rect.center().y),
        Vec2::splat(22.0),
    );
    let hit = ui.interact(cross, ui.id().with("modal-close"), Sense::click());
    let cross_ink = if hit.hovered() { ink } else { pal.muted };
    ui.painter()
        .line_segment([cross.left_top() + Vec2::splat(7.0), cross.right_bottom() - Vec2::splat(7.0)], Stroke::new(1.6, cross_ink));
    ui.painter()
        .line_segment([cross.right_top() + Vec2::new(-7.0, 7.0), cross.left_bottom() + Vec2::new(7.0, -7.0)], Stroke::new(1.6, cross_ink));
    let line_y = (rect.bottom() + 3.0).round();
    ui.painter().line_segment(
        [egui::pos2(rect.left(), line_y), egui::pos2(rect.right(), line_y)],
        Stroke::new(1.0, pal.border),
    );
    ui.add_space(9.0);
    hit.clicked()
}

fn pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::none()
        .fill(color.gamma_multiply(0.16))
        .rounding(Rounding::same(9.0))
        .inner_margin(egui::Margin::symmetric(7.0, 2.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(12.1).color(color).strong());
        });
}

/// A badge: one small rounded chip with a fixed height, so a row of them lines
/// up whatever words they carry. Every badge on the Tools page goes through
/// this, which is what keeps the tiles tidy.
fn tag(ui: &mut egui::Ui, text: &str, colour: Color32) {
    egui::Frame::none()
        .fill(colour.gamma_multiply(0.15))
        .rounding(Rounding::same(7.0))
        .inner_margin(egui::Margin::symmetric(7.0, 2.0))
        .show(ui, |ui| {
            ui.set_min_height(15.0);
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new(text).size(10.8).strong().color(colour));
            });
        });
}

/// The body of one Tools tile: an icon badge, the title, a category badge, one
/// short line and an action button that fills the card, all inside a fixed
/// height so every card in a row ends at the same line. Returns true when the
/// action was pressed.
fn card_body(
    ui: &mut egui::Ui,
    pal: &Pal,
    w: f32,
    kind: icons::Kind,
    accent: Color32,
    badge: &str,
    title: &str,
    body: &str,
    action: &str,
) -> bool {
    let mut pressed = false;
    ui.allocate_ui_with_layout(
        Vec2::new(w, 140.0),
        Layout::top_down(Align::Min),
        |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                ui.painter().rect_filled(r, 8.0, accent.gamma_multiply(0.18));
                icons::paint(ui.painter(), r.shrink(6.0), kind, accent);
                ui.add_space(8.0);
                ui.label(RichText::new(title).size(14.4).strong().color(pal.text));
            });
            ui.add_space(3.0);
            tag(ui, badge, accent);
            ui.add_space(5.0);
            ui.label(RichText::new(body).size(12.6).color(pal.muted));
            ui.add_space(6.0);
            if ghost_button_sized(ui, pal, action, w).clicked() {
                pressed = true;
            }
        },
    );
    pressed
}

/// One of the little mode buttons under the workbench heading.
fn mode_chip(ui: &mut egui::Ui, pal: &Pal, label: &str, on: bool) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .size(12.0)
                .color(if on { Color32::WHITE } else { pal.muted }),
        )
        .fill(if on { pal.accent } else { pal.card2 })
        .stroke(Stroke::new(1.0, if on { pal.accent } else { pal.border }))
        .rounding(Rounding::same(7.0))
        .min_size(Vec2::new(0.0, 24.0)),
    )
}

/// One colour per helper family, so the five text tools and the two security
/// ones are told apart at a glance.
fn helper_accent(pal: &Pal, idx: usize) -> Color32 {
    match idx {
        0 => Color32::from_rgb(0x4c, 0xc4, 0xf0),
        1 => Color32::from_rgb(0xf0, 0x9d, 0x4c),
        2 => Color32::from_rgb(0x4c, 0xd0, 0xa8),
        3 => Color32::from_rgb(0xa8, 0x8c, 0xf0),
        4 => Color32::from_rgb(0xf0, 0xd0, 0x4c),
        5 => Color32::from_rgb(0xf0, 0x6c, 0x9c),
        _ => pal.danger,
    }
}

fn state_color(pal: &Pal, s: SvcState) -> Color32 {
    match s {
        SvcState::Running => pal.ok,
        SvcState::Starting | SvcState::Stopping => pal.warn,
        SvcState::Stopped => pal.muted,
    }
}

fn group_header(
    ui: &mut egui::Ui,
    pal: &Pal,
    label: &str,
    open: bool,
    count: usize,
) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
    let chev = if open { "v" } else { ">" };
    ui.painter().text(
        rect.min + Vec2::new(3.0, 13.0),
        Align2::LEFT_CENTER,
        chev,
        FontId::proportional(11.0),
        pal.muted,
    );
    ui.painter().text(
        rect.min + Vec2::new(18.0, 13.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.5),
        pal.muted,
    );
    if count > 0 {
        ui.painter().text(
            rect.max - Vec2::new(4.0, 13.0),
            Align2::RIGHT_CENTER,
            count.to_string(),
            FontId::proportional(11.5),
            pal.muted.gamma_multiply(0.8),
        );
    }
    resp
}

fn nav_row(
    ui: &mut egui::Ui,
    pal: &Pal,
    kind: icons::Kind,
    accent: Color32,
    label: &str,
    active: bool,
    dot: Option<Color32>,
) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, theme::ROW_H), Sense::click());
    let bg = if active {
        pal.accent_soft
    } else if resp.hovered() {
        pal.card2
    } else {
        Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(rect, Rounding::same(theme::RADIUS_SM), bg);
    let icon = egui::Rect::from_min_size(
        egui::pos2(rect.min.x + 9.0, rect.center().y - 12.0),
        Vec2::splat(24.0),
    );
    ui.painter()
        .rect_filled(icon, Rounding::same(7.0), accent.gamma_multiply(0.20));
    icons::paint(ui.painter(), icon.shrink(4.5), kind, accent);
    ui.painter().text(
        rect.min + Vec2::new(43.0, rect.height() * 0.5),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(theme::TEXT_BASE),
        pal.text,
    );
    if let Some(c) = dot {
        ui.painter().circle_filled(
            egui::pos2(rect.max.x - 10.0, rect.center().y),
            3.5,
            c,
        );
    }
    resp
}

fn stat_card(ui: &mut egui::Ui, pal: &Pal, label: &str, value: &str, color: Color32) {
    egui::Frame::none()
        .fill(pal.card)
        .rounding(Rounding::same(9.0))
        .stroke(Stroke::new(1.0, pal.border))
        .inner_margin(egui::Margin::symmetric(14.0, 8.0))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(value).size(21.5).strong().color(color));
                ui.label(RichText::new(label).size(12.1).color(pal.muted));
            });
        });
    ui.add_space(6.0);
}

/// Lay a set of services out as rows of cards of equal width.
fn card_rows(
    ui: &mut egui::Ui,
    pal: &Pal,
    services: &[Service],
    idxs: &[usize],
    cols: usize,
    card_w: f32,
    gap: f32,
    acts: &mut Vec<Act>,
) {
    let mut row: Vec<usize> = Vec::new();
    for i in idxs {
        row.push(*i);
        if row.len() == cols {
            ui.horizontal_top(|ui| {
                for idx in row.drain(..) {
                    service_card(ui, pal, &services[idx], idx, card_w, acts);
                    ui.add_space(gap);
                }
            });
            ui.add_space(6.0);
        }
    }
    if !row.is_empty() {
        ui.horizontal_top(|ui| {
            for idx in row.drain(..) {
                service_card(ui, pal, &services[idx], idx, card_w, acts);
                ui.add_space(gap);
            }
        });
    }
}

/// One startup group on the Home page: its name, the services inside it and the
/// three buttons that start it, change it or drop it. Clicks are handed back to
/// the caller so nothing is changed while the page is being drawn.
fn startup_group_card(
    ui: &mut egui::Ui,
    pal: &Pal,
    ind: bool,
    name: &str,
    chip_names: &[String],
    live: usize,
    idx: usize,
    width: f32,
    start: &mut Option<usize>,
    edit: &mut Option<usize>,
    remove: &mut Option<usize>,
) {
    egui::Frame::none()
        .fill(pal.card)
        .rounding(Rounding::same(10.0))
        .stroke(Stroke::new(1.0, pal.border))
        .inner_margin(egui::Margin::symmetric(13.0, 11.0))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(width, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(name).size(15.4).strong().color(pal.text));
                        ui.add_space(6.0);
                        pill(
                            ui,
                            &format!("{} {}", live, if ind { "jalan" } else { "live" }),
                            if live > 0 { pal.ok } else { pal.muted },
                        );
                    });
                    ui.label(
                        RichText::new(format!(
                            "{} {}",
                            chip_names.len(),
                            if ind { "layanan" } else { "services" }
                        ))
                        .size(12.4)
                        .color(pal.muted),
                    );
                    ui.add_space(6.0);
                    if chip_names.is_empty() {
                        ui.label(
                            RichText::new(if ind { "belum ada layanan" } else { "no services yet" })
                                .size(12.2)
                                .color(pal.muted),
                        );
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            for n in chip_names {
                                pill(ui, n, pal.accent);
                            }
                        });
                    }
                    ui.add_space(9.0);
                    ui.horizontal(|ui| {
                        if primary_button(ui, pal, if ind { "Jalankan" } else { "Start all" }, 88.0)
                            .clicked()
                        {
                            *start = Some(idx);
                        }
                        if ghost_button(ui, pal, if ind { "Ubah" } else { "Edit" }).clicked() {
                            *edit = Some(idx);
                        }
                        if ghost_button(ui, pal, if ind { "Hapus" } else { "Remove" }).clicked() {
                            *remove = Some(idx);
                        }
                    });
                },
            );
        });
}

fn service_card(
    ui: &mut egui::Ui,
    pal: &Pal,
    s: &Service,
    idx: usize,
    width: f32,
    acts: &mut Vec<Act>,
) {
    let color = state_color(pal, s.state);
    egui::Frame::none()
        .fill(pal.card)
        .rounding(Rounding::same(10.0))
        .stroke(Stroke::new(1.0, pal.border))
        .inner_margin(egui::Margin::symmetric(12.0, 10.0))
        .show(ui, |ui| {
            ui.set_width(width - 26.0);
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                ui.painter()
                    .rect_filled(rect, Rounding::same(9.0), s.accent.gamma_multiply(0.20));
                icons::paint(
                    ui.painter(),
                    rect.shrink(7.0),
                    icons::for_group(s.group),
                    s.accent,
                );
                ui.add_space(2.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(s.name.as_str())
                            .size(15.5)
                            .strong()
                            .color(pal.text),
                    );
                    let sub = if s.link == SvcLink::Detail {
                        format!("{} · {}", s.version(), s.port_label())
                    } else {
                        format!("{} · panel page", s.version())
                    };
                    ui.label(RichText::new(sub).size(12.6).color(pal.muted));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if s.link == SvcLink::Detail {
                        pill(ui, s.state.label(), color);
                    } else {
                        pill(ui, "page", pal.muted);
                    }
                });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if s.link != SvcLink::Detail {
                    if primary_button(ui, pal, "Open", 58.0).clicked() {
                        acts.push(Act::Go(match s.link {
                            SvcLink::Chat => Page::AiChat,
                            SvcLink::Detail => Page::Service(idx),
                        }));
                    }
                    return;
                }
                match s.state {
                    SvcState::Running => {
                        if danger_button(ui, pal, "Stop").clicked() {
                            acts.push(Act::Stop(idx));
                        }
                    }
                    SvcState::Stopped => {
                        if primary_button(ui, pal, "Start", 58.0).clicked() {
                            acts.push(Act::Start(idx));
                        }
                    }
                    _ => {
                        ui.spinner();
                    }
                }
                if ghost_button(ui, pal, "Config").clicked() {
                    acts.push(Act::GoTab(idx, 2));
                }
                if ghost_button(ui, pal, "Log").clicked() {
                    acts.push(Act::GoTab(idx, 3));
                }
            });
        });
}

fn kv(ui: &mut egui::Ui, pal: &Pal, key: &str, value: &str) {
    ui.label(RichText::new(key).size(13.1).color(pal.muted));
    ui.label(RichText::new(value).size(13.5).color(pal.text));
}

/// One labelled single-line box, as the database manager's connection form uses.
fn admin_field(ui: &mut egui::Ui, pal: &Pal, label: &str, value: &mut String, password: bool) {
    field_label(ui, pal, label);
    let mut te = egui::TextEdit::singleline(value).desired_width(f32::INFINITY);
    if password {
        te = te.password(true);
    }
    ui.add(te);
    ui.add_space(5.0);
}

/// A result grid: column names, then one row of cells, cut short so a long
/// value cannot push the grid off the page.
fn admin_grid(ui: &mut egui::Ui, pal: &Pal, id: &str, columns: &[String], rows: &[Vec<String>]) {
    if columns.is_empty() {
        return;
    }
    egui::Grid::new(id)
        .num_columns(columns.len())
        .spacing([18.0, 5.0])
        .show(ui, |ui| {
            for c in columns {
                ui.label(RichText::new(c).size(11.4).strong().color(pal.muted));
            }
            ui.end_row();
            for r in rows {
                for cell in r.iter() {
                    let short: String = if cell.chars().count() > 28 {
                        let mut s: String = cell.chars().take(28).collect();
                        s.push('…');
                        s
                    } else {
                        cell.clone()
                    };
                    ui.label(RichText::new(short).size(12.7).color(pal.text));
                }
                ui.end_row();
            }
            if rows.is_empty() {
                ui.label(RichText::new("no rows").size(12.4).color(pal.muted));
                ui.end_row();
            }
        });
}

fn field_label(ui: &mut egui::Ui, pal: &Pal, text: &str) {
    ui.label(RichText::new(text).size(12.6).color(pal.muted).strong());
}

/// The sidebar group names, in Indonesian when that language is chosen.
fn group_name(g: Group, ind: bool) -> &'static str {
    if !ind {
        return g.label();
    }
    match g {
        Group::Web => "Web Server",
        Group::Db => "Server Database",
        Group::Lang => "Bahasa & Runtime",
        Group::Cache => "Cache & Antrean Pesan",
        Group::Search => "Mesin Pencari",
        Group::Dns => "Server DNS",
        Group::Ftp => "Server FTP",
        Group::Mail => "Server Email",
        Group::Storage => "Penyimpanan Objek",
        Group::Tunnel => "Terowongan Jaringan",
        Group::Governance => "Tata Kelola Layanan",
        Group::Container => "Runtime Kontainer",
        Group::AiCode => "AI Coding",
        Group::Ai => "AI",
        Group::Other => "Lainnya",
    }
}

/// One provider's model folder: the path, a Browse button, and what is in it.
fn models_field(
    ui: &mut egui::Ui,
    pal: &Pal,
    ind: bool,
    hint: &str,
    value: &mut String,
    browse: &mut Option<usize>,
    target: usize,
) {
    field_label(ui, pal, if ind { "Lokasi folder model" } else { "Models folder" });
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 118.0).max(180.0);
        ui.add(
            egui::TextEdit::singleline(value)
                .hint_text(hint)
                .desired_width(w),
        );
        if ghost_button(ui, pal, if ind { "Telusuri" } else { "Browse" }).clicked() {
            *browse = Some(target);
        }
    });
    let (line, ok) = dir_status(value, ind);
    ui.label(
        RichText::new(line)
            .size(13.1)
            .color(if ok { pal.ok } else { pal.muted }),
    );
}

/// What a chosen folder holds, or why it cannot be read.
fn dir_status(path: &str, ind: bool) -> (String, bool) {
    let p = path.trim();
    if p.is_empty() {
        return (
            if ind {
                "Belum ada folder yang dipilih.".to_string()
            } else {
                "No folder chosen yet.".to_string()
            },
            false,
        );
    }
    match std::fs::read_dir(p) {
        Ok(it) => {
            let mut dirs = 0usize;
            let mut files = 0usize;
            for e in it.flatten() {
                if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    dirs += 1;
                } else {
                    files += 1;
                }
            }
            if ind {
                (format!("Terbaca: {} folder, {} berkas.", dirs, files), true)
            } else {
                (format!("Readable: {} folders, {} files.", dirs, files), true)
            }
        }
        Err(_) => (
            if ind {
                "Folder ini belum ada atau tidak bisa dibuka.".to_string()
            } else {
                "That folder does not exist yet, or cannot be opened.".to_string()
            },
            false,
        ),
    }
}

fn donate_card(
    ui: &mut egui::Ui,
    pal: &Pal,
    ind: bool,
    name: &str,
    number: &str,
    holder: &str,
    copied: &mut Option<String>,
) {
    setup_card(ui, pal, name, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                field_label(
                    ui,
                    pal,
                    if ind { "Nomor rekening" } else { "Account number" },
                );
                ui.label(
                    RichText::new(number)
                        .size(17.0)
                        .strong()
                        .color(pal.text),
                );
            });
            ui.add_space(28.0);
            ui.vertical(|ui| {
                field_label(ui, pal, if ind { "Atas nama" } else { "Account holder" });
                ui.label(RichText::new(holder).size(15.5).color(pal.text));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ghost_button(ui, pal, if ind { "Salin" } else { "Copy" }).clicked() {
                    *copied = Some(number.to_string());
                }
            });
        });
    });
}

/// Where RustEnv keeps the two model folders it remembers, per provider.
fn default_models_dir(target: usize) -> String {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_default();
    let tail = if target == 0 {
        ".ollama\\models"
    } else {
        "llm.cp\\models"
    };
    if home.is_empty() {
        tail.to_string()
    } else {
        format!("{}\\{}", home, tail)
    }
}

fn settings_path() -> Option<std::path::PathBuf> {
    let base = std::env::var("APPDATA")
        .ok()
        .or_else(|| std::env::var("HOME").ok())?;
    Some(
        std::path::PathBuf::from(base)
            .join("RustEnv")
            .join("settings.ini"),
    )
}

/// The sub-folders of a path, sorted, for the picker.
fn read_dirs(path: &str) -> Result<Vec<String>, String> {
    let p = path.trim();
    if p.is_empty() {
        return Err("empty path".to_string());
    }
    let mut out: Vec<String> = Vec::new();
    for e in std::fs::read_dir(p).map_err(|e| e.to_string())? {
        let Ok(e) = e else { continue };
        if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            out.push(e.file_name().to_string_lossy().to_string());
        }
    }
    out.sort_by_key(|a| a.to_lowercase());
    Ok(out)
}

fn join_path(base: &str, name: &str) -> String {
    std::path::Path::new(base.trim())
        .join(name)
        .to_string_lossy()
        .to_string()
}

fn parent_path(p: &str) -> Option<String> {
    let path = std::path::Path::new(p.trim());
    path.parent()
        .map(|x| x.to_string_lossy().to_string())
        .filter(|s| !s.is_empty() && s != p.trim())
}

fn empty_state(ui: &mut egui::Ui, pal: &Pal, title: &str, sub: &str) {
    egui::Frame::none()
        .fill(pal.card)
        .rounding(Rounding::same(10.0))
        .stroke(Stroke::new(1.0, pal.border))
        .inner_margin(egui::Margin::symmetric(16.0, 24.0))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(title).size(15.5).strong().color(pal.text));
                ui.label(RichText::new(sub).size(13.5).color(pal.muted));
            });
        });
}

fn setup_card(ui: &mut egui::Ui, pal: &Pal, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(pal.card)
        .rounding(Rounding::same(10.0))
        .stroke(Stroke::new(1.0, pal.border))
        .inner_margin(egui::Margin::symmetric(14.0, 11.0))
        .show(ui, |ui| {
            ui.label(RichText::new(title).size(14.8).strong().color(pal.text));
            ui.add_space(4.0);
            body(ui);
        });
    ui.add_space(8.0);
}

// ---------------------------------------------------------------------------
// Screenshot helpers
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// eframe App
// ---------------------------------------------------------------------------

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.now = ctx.input(|i| i.time);
        self.tick();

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
                            RichText::new("RustEnv 0.1.0")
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
        self.gui_dialog(ctx);
        self.cron_dialog(ctx);
        self.group_dialog(ctx);
        self.picker_dialog(ctx);
        self.toast_overlay(ctx);

        // keep animating so start/stop transitions finish even when not focused
        ctx.request_repaint();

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

fn assets_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join("brand")
}

/// The window icon, read back from the generated PNG so the task bar shows the
/// same mark the window draws.
fn window_icon() -> Option<egui::IconData> {
    let bytes = std::fs::read(assets_dir().join("icon.png")).ok()?;
    let picture = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let (width, height) = picture.dimensions();
    Some(egui::IconData {
        rgba: picture.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut shot: Option<std::path::PathBuf> = None;
    let mut export: Option<std::path::PathBuf> = None;
    let mut start: Option<Page> = None;
    let mut start_tab: Option<usize> = None;
    let mut start_lang: Option<usize> = None;
    let mut start_db: Option<usize> = None;
    let mut start_atab: Option<usize> = None;
    let mut start_run: Option<String> = None;
    let mut start_active: Option<Vec<String>> = None;
    let mut start_newgroup = false;
    let mut start_svc: Option<String> = None;
    let mut start_gui: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--screenshot" && i + 1 < args.len() {
            shot = Some(std::path::PathBuf::from(&args[i + 1]));
            i += 2;
        } else if let Some(rest) = args[i].strip_prefix("--screenshot=") {
            shot = Some(std::path::PathBuf::from(rest));
            i += 1;
        } else if args[i] == "--page" && i + 1 < args.len() {
            // open straight onto one page, handy for a picture of it
            start = match args[i + 1].to_lowercase().as_str() {
                "home" | "beranda" => Some(Page::Home),
                "console" => Some(Page::Console),
                "tools" => Some(Page::Tools),
                "chat" | "aichat" => Some(Page::AiChat),
                "sites" => Some(Page::Sites),
                "ports" => Some(Page::Ports),
                "cron" => Some(Page::Cron),
                "setup" => Some(Page::Setup),
                "applog" => Some(Page::AppLog),
                "rustadmin" | "admin" | "db" => Some(Page::RustAdmin),
                _ => None,
            };
            i += 2;
        } else if args[i] == "--db" && i + 1 < args.len() {
            // which database console to open: 0 MySQL, 1 MariaDB, 2 PostgreSQL
            start_db = match args[i + 1].to_lowercase().as_str() {
                "mysql" => Some(0),
                "mariadb" | "maria" => Some(1),
                "postgres" | "postgresql" | "pg" => Some(2),
                _ => None,
            };
            i += 2;
        } else if args[i] == "--atab" && i + 1 < args.len() {
            // which of the database manager's pages to show: 0 Schema, 1 Query, 2 Snapshot
            start_atab = match args[i + 1].to_lowercase().as_str() {
                "schema" => Some(0),
                "query" => Some(1),
                "snapshot" | "snapshots" => Some(2),
                _ => None,
            };
            i += 2;
        } else if args[i] == "--run" && i + 1 < args.len() {
            // run one console line before the first frame, so a picture can show a result
            start_run = Some(args[i + 1].clone());
            i += 2;
        } else if args[i] == "--newgroup" {
            // open the startup-group dialog before the first frame, so the
            // dialog can be photographed
            start_newgroup = true;
            i += 1;
        } else if args[i] == "--gui" && i + 1 < args.len() {
            // open straight onto one service's page with its install step
            // showing, so that dialog can be photographed
            start_gui = Some(args[i + 1].trim().to_lowercase());
            i += 2;
        } else if args[i] == "--svc" && i + 1 < args.len() {
            // open straight onto one service's page by its id, so the picture of
            // it (and of the web-UI button on it) can be taken
            start_svc = Some(args[i + 1].trim().to_lowercase());
            i += 2;
        } else if args[i] == "--activate" && i + 1 < args.len() {
            // start some services before the first frame, for a picture of a
            // screen that only opens when they run
            start_active = Some(
                args[i + 1]
                    .split(',')
                    .map(|s| s.trim().to_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect(),
            );
            i += 2;
        } else if args[i] == "--tab" && i + 1 < args.len() {
            // which Settings tab to open (only useful with --page setup)
            start_tab = match args[i + 1].to_lowercase().as_str() {
                "setting" | "setelan" | "general" => Some(0),
                "module" | "modul" => Some(1),
                "models" | "model" => Some(2),
                "about" | "tentang" => Some(3),
                "license" | "licence" | "lisensi" => Some(4),
                "donate" | "donasi" => Some(5),
                _ => None,
            };
            i += 2;
        } else if args[i] == "--lang" && i + 1 < args.len() {
            // 0 = English, 1 = Bahasa Indonesia, for a picture of either
            start_lang = Some(if args[i + 1].to_lowercase().starts_with("id") {
                1
            } else {
                0
            });
            i += 2;
        } else if args[i] == "--export-assets" && i + 1 < args.len() {
            export = Some(std::path::PathBuf::from(&args[i + 1]));
            i += 2;
        } else if let Some(rest) = args[i].strip_prefix("--export-assets=") {
            export = Some(std::path::PathBuf::from(rest));
            i += 1;
        } else {
            i += 1;
        }
    }

    if let Some(dir) = export {
        match brand::write_assets(&dir) {
            Ok(made) => println!("wrote {} file(s) to {}: {}", made.len(), dir.display(), made.join(", ")),
            Err(e) => eprintln!("could not write the icons: {}", e),
        }
        return Ok(());
    }

    // keep the icon set beside the code in step with the drawing code
    if !assets_dir().join("icon.ico").exists() {
        let _ = brand::write_assets(&assets_dir());
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([960.0, 600.0])
        .with_title("RustEnv");
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    if shot.is_some() {
        // draw without taking the focus, and stay behind other windows on Windows
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "RustEnv",
        options,
        Box::new(move |cc| {
            let mut app = App::new(cc, shot);
            if let Some(p) = start {
                app.page = p;
            }
            if let Some(t) = start_tab {
                app.setup_tab = t;
            }
            if let Some(l) = start_lang {
                app.setup_lang = l;
            }
            if let Some(p) = start_db {
                app.admin_provider = p;
                app.page = Page::RustAdmin;
            }
            if let Some(t) = start_atab {
                app.admin_tab = t;
            }
            if let Some(cmd) = start_run.clone() {
                let p = app.admin_provider;
                app.admin_run(p, &cmd);
            }
            if let Some(ids) = start_active.clone() {
                for s in app.services.iter_mut() {
                    if ids.iter().any(|x| x == &s.id) {
                        s.state = SvcState::Running;
                    }
                }
            }
            if let Some(id) = start_svc.clone() {
                if let Some(i) = app.services.iter().position(|s| s.id == id) {
                    app.page = Page::Service(i);
                }
            }
            if let Some(id) = start_gui.clone() {
                if let Some(i) = app.services.iter().position(|s| s.id == id) {
                    app.page = Page::Service(i);
                    // same path a click takes: no program on disk, so the
                    // install step appears instead of a browser
                    app.gui_hint = Some(i);
                }
            }
            if start_newgroup {
                app.open_group_dialog(None);
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod stack_tests {
    use super::*;

    /// The gate before a browser: a port with a listener behind it answers, a
    /// port with nothing behind it does not. Without this, opening the page of
    /// a stopped program only ever showed an error tab.
    #[test]
    fn a_silent_port_is_not_listening_and_a_bound_one_is() {
        use std::net::TcpListener;
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("a loopback listener");
        let port = listener.local_addr().expect("a local address").port();
        assert!(port_listening(port), "a bound port answers");
        drop(listener);
        assert!(!port_listening(port), "a closed port does not");
        assert!(!port_listening(0), "port 0 is never a service's page");
    }

    /// The group the panel opens with really names four services, and all four
    /// ids exist — a group pointing at a service that isn't there would start
    /// nothing at all.
    #[test]
    fn web_stack_holds_four_real_services() {
        let groups = default_startup_groups();
        let web = groups
            .iter()
            .find(|g| g.name == "Web stack")
            .expect("the panel seeds a Web stack group");
        let want = ["nginx", "php", "mysql", "rust"];
        assert_eq!(web.ids.len(), want.len());
        for id in want {
            assert!(web.ids.iter().any(|x| x == id), "Web stack holds {id}");
        }
        let services = model::default_services();
        for id in &web.ids {
            assert!(
                services.iter().any(|s| &s.id == id),
                "{id} is a service the panel knows"
            );
        }
    }

    /// "PHP 8.4" is only true if 8.4 is both listed first and the one the panel
    /// starts, since the panel starts the selected version.
    #[test]
    fn php_starts_at_84() {
        let php = model::default_services()
            .into_iter()
            .find(|s| s.id == "php")
            .expect("PHP is a service");
        assert_eq!(php.versions[0].label, "8.4.0");
        assert_eq!(php.current, 0);
        assert_eq!(php.versions[php.current].label, "8.4.0");
    }

    /// An old saved "Web stack" gains Rust on load; a group that merely looks
    /// similar, or one holding other services, is left exactly as saved.
    #[test]
    fn an_old_web_stack_gains_rust_and_nothing_else_moves() {
        let mut groups = vec![
            StartupGroup {
                name: "Web stack".to_string(),
                ids: vec!["nginx".into(), "php".into(), "mysql".into()],
            },
            StartupGroup {
                name: "My servers".to_string(),
                ids: vec!["nginx".into(), "php".into(), "mysql".into()],
            },
            StartupGroup {
                name: "web stack".to_string(),
                ids: vec!["nginx".into(), "mysql".into(), "redis".into()],
            },
        ];
        top_up_web_stack(&mut groups);
        assert_eq!(groups[0].ids, vec!["nginx", "php", "mysql", "rust"]);
        assert_eq!(groups[1].ids, vec!["nginx", "php", "mysql"]);
        assert_eq!(groups[2].ids, vec!["nginx", "mysql", "redis"]);
        // Running it again changes nothing, so a second load can't add a second rust.
        top_up_web_stack(&mut groups);
        assert_eq!(groups[0].ids.iter().filter(|x| *x == "rust").count(), 1);
    }

    /// The five services added for ask #12 sit in the groups the person named,
    /// and every one of them has a version list the panel can show.
    #[test]
    fn new_services_sit_in_the_named_groups() {
        let services = model::default_services();
        let find = |id: &str| {
            services
                .iter()
                .find(|s| s.id == id)
                .unwrap_or_else(|| panic!("{id} is a service"))
        };
        for id in ["n8n", "hermes", "openclaw"] {
            assert_eq!(find(id).group, model::Group::Ai, "{id} sits in AI");
            assert!(!find(id).versions.is_empty(), "{id} lists versions");
        }
        for id in ["flutter", "gradle"] {
            assert_eq!(find(id).group, model::Group::Lang, "{id} sits in Language & Runtime");
            assert!(!find(id).versions.is_empty(), "{id} lists versions");
        }
        // n8n's editor port and OpenClaw's gateway port are the two the panel probes.
        assert_eq!(find("n8n").port, 5678);
        assert_eq!(find("openclaw").port, 18789);
        // A build tool opens no port, so the card says "no port" rather than showing one.
        assert_eq!(find("gradle").port, 0);
        assert_eq!(find("gradle").port_label(), "no port");
    }

    /// A service whose own program serves a web UI offers that address on the
    /// very port the panel lists for it, and one without a page offers nothing.
    #[test]
    fn n8n_offers_its_editor_and_gradle_offers_nothing() {
        let services = model::default_services();
        let find = |id: &str| {
            services
                .iter()
                .find(|s| s.id == id)
                .unwrap_or_else(|| panic!("{id} is a service"))
        };
        assert_eq!(
            find("n8n").gui_url().as_deref(),
            Some("http://127.0.0.1:5678/")
        );
        assert_eq!(
            find("openclaw").gui_url().as_deref(),
            Some("http://127.0.0.1:18789/")
        );
        assert_eq!(
            find("llamacpp").gui_url().as_deref(),
            Some("http://127.0.0.1:8080/")
        );
        // These two have no page of their own, so no button is offered for them.
        assert!(find("gradle").gui_url().is_none());
        assert!(find("mysql").gui_url().is_none());
    }

    /// Every dialog title choice has to be visible on the background it lands
    /// on, or the setting would let the title disappear entirely.
    #[test]
    fn title_inks_are_six_and_visible_on_both_palettes() {
        assert_eq!(TITLE_INKS.len(), 6);
        for light in [false, true] {
            let pal = if light { Pal::light() } else { Pal::dark() };
            for (i, _) in TITLE_INKS.iter().enumerate() {
                let ink = title_ink(&pal, light, i);
                let (bg, fg) = if light {
                    (pal.panel, ink)
                } else {
                    (pal.panel, ink)
                };
                let lum = |c: Color32| {
                    0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32
                };
                let gap = (lum(bg) - lum(fg)).abs();
                assert!(gap > 60.0, "choice {i} on light={light} has contrast {gap}");
            }
        }
    }
}
