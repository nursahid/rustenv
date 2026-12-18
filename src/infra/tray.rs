// Native Windows System Tray icon, quick-toggle popup menu, and Windows login
// Auto-Start registry helper (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`).

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayCommand {
    ShowMain,
    StartAll,
    StopAll,
    ToggleService(String),
    Exit,
}

#[cfg(windows)]
mod imp {
    use super::TrayCommand;
    use crate::localserve::EMBED_ICON_PNG;
    use std::collections::HashMap;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    const TRAY_SERVICES: [(&str, &str); 9] = [
        ("nginx", "Nginx"),
        ("php", "PHP"),
        ("mysql", "MySQL"),
        ("mariadb", "MariaDB"),
        ("postgresql", "PostgreSQL"),
        ("redis", "Redis"),
        ("ollama", "Ollama"),
        ("llamacpp", "llama.cpp"),
        ("rust", "Rust"),
    ];

    pub struct TrayController {
        _tray: TrayIcon,
        checks: HashMap<String, CheckMenuItem>,
    }

    impl TrayController {
        pub fn new() -> Option<Self> {
            let img = image::load_from_memory(EMBED_ICON_PNG).ok()?.to_rgba8();
            let (w, h) = img.dimensions();
            let icon = Icon::from_rgba(img.into_raw(), w, h).ok()?;

            let menu = Menu::new();
            let start_all = MenuItem::with_id("start_all", "Default Server (Start All)", true, None);
            let stop_all = MenuItem::with_id("stop_all", "Stop All Services", true, None);
            let _ = menu.append(&start_all);
            let _ = menu.append(&stop_all);
            let _ = menu.append(&PredefinedMenuItem::separator());

            let mut checks = HashMap::new();
            for (id, label) in TRAY_SERVICES {
                let item = CheckMenuItem::with_id(format!("svc:{}", id), label, true, false, None);
                let _ = menu.append(&item);
                checks.insert(id.to_string(), item);
            }

            let _ = menu.append(&PredefinedMenuItem::separator());
            let show_main = MenuItem::with_id("show_main", "Show Main Window", true, None);
            let exit_item = MenuItem::with_id("exit", "Exit", true, None);
            let _ = menu.append(&show_main);
            let _ = menu.append(&exit_item);

            let tray = TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_tooltip("RustEnv — Local Dev Environment")
                .with_icon(icon)
                .with_menu_on_left_click(true)
                .build()
                .ok()?;

            Some(Self {
                _tray: tray,
                checks,
            })
        }

        pub fn sync_states(&self, running_ids: &[String]) {
            for (id, item) in &self.checks {
                let on = running_ids.iter().any(|r| r == id);
                item.set_checked(on);
            }
        }

        pub fn poll(&self) -> Vec<TrayCommand> {
            let mut cmds = Vec::new();
            while let Ok(ev) = MenuEvent::receiver().try_recv() {
                let id = ev.id.0.as_str();
                if id == "show_main" {
                    cmds.push(TrayCommand::ShowMain);
                } else if id == "start_all" {
                    cmds.push(TrayCommand::StartAll);
                } else if id == "stop_all" {
                    cmds.push(TrayCommand::StopAll);
                } else if id == "exit" {
                    cmds.push(TrayCommand::Exit);
                } else if let Some(svc_id) = id.strip_prefix("svc:") {
                    cmds.push(TrayCommand::ToggleService(svc_id.to_string()));
                }
            }
            while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
                if let TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } = ev
                {
                    cmds.push(TrayCommand::ShowMain);
                } else if let TrayIconEvent::Click {
                    button: MouseButton::Middle,
                    button_state: MouseButtonState::Up,
                    ..
                } = ev
                {
                    cmds.push(TrayCommand::ShowMain);
                }
            }
            cmds
        }
    }

    /// Register or remove RustEnv in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
    /// so Windows launches RustEnv directly into the System Tray on login.
    pub fn sync_windows_autostart(enabled: bool) {
        let reg = if std::path::Path::new(r"C:\Windows\System32\reg.exe").is_file() {
            r"C:\Windows\System32\reg.exe"
        } else {
            "reg.exe"
        };
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        if enabled {
            if let Ok(exe) = std::env::current_exe() {
                let val = format!("\"{}\" --tray", exe.display());
                let mut cmd = Command::new(reg);
                cmd.args(["ADD", key, "/v", "RustEnv", "/t", "REG_SZ", "/d", &val, "/f"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .creation_flags(CREATE_NO_WINDOW);
                let _ = cmd.status();
            }
        } else {
            let mut cmd = Command::new(reg);
            cmd.args(["DELETE", key, "/v", "RustEnv", "/f"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW);
            let _ = cmd.status();
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::TrayCommand;

    pub struct TrayController;

    impl TrayController {
        pub fn new() -> Option<Self> {
            None
        }
        pub fn sync_states(&self, _running_ids: &[String]) {}
        pub fn poll(&self) -> Vec<TrayCommand> {
            Vec::new()
        }
    }

    pub fn sync_windows_autostart(_enabled: bool) {}
}

pub use imp::{sync_windows_autostart, TrayController};
