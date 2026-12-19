// Native Windows System Tray icon, quick-toggle popup menu, and Windows login
// Auto-Start registry helper (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`).
//
// Uses a dedicated background listener thread + Win32 `ShowWindow`/`SetForegroundWindow`
// so clicking "Show Main Window" works instantaneously even when the eframe window
// is hidden and `update()` is paused by Windows.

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
    use eframe::egui;
    use std::collections::HashMap;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::sync::{Arc, Mutex};
    use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;

    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(lp_class_name: *const u16, lp_window_name: *const u16) -> isize;
        fn ShowWindow(hwnd: isize, n_cmd_show: i32) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
    }

    fn restore_main_window_win32() {
        let title: Vec<u16> = "RustEnv\0".encode_utf16().collect();
        unsafe {
            let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            if hwnd != 0 {
                ShowWindow(hwnd, SW_SHOW);
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
        }
    }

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
        queue: Arc<Mutex<Vec<TrayCommand>>>,
    }

    impl TrayController {
        pub fn new(ctx: egui::Context) -> Option<Self> {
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

            let queue: Arc<Mutex<Vec<TrayCommand>>> = Arc::new(Mutex::new(Vec::new()));

            // Dedicated menu-event thread: wakes immediately even when main window is hidden.
            let q_menu = Arc::clone(&queue);
            let ctx_menu = ctx.clone();
            std::thread::spawn(move || {
                let rx = MenuEvent::receiver();
                while let Ok(ev) = rx.recv() {
                    let id = ev.id.0.as_str();
                    let cmd = if id == "show_main" {
                        Some(TrayCommand::ShowMain)
                    } else if id == "start_all" {
                        Some(TrayCommand::StartAll)
                    } else if id == "stop_all" {
                        Some(TrayCommand::StopAll)
                    } else if id == "exit" {
                        Some(TrayCommand::Exit)
                    } else {
                        id.strip_prefix("svc:")
                            .map(|svc_id| TrayCommand::ToggleService(svc_id.to_string()))
                    };
                    if let Some(c) = cmd {
                        let is_show = c == TrayCommand::ShowMain;
                        let is_exit = c == TrayCommand::Exit;
                        if let Ok(mut g) = q_menu.lock() {
                            g.push(c);
                        }
                        if is_show {
                            restore_main_window_win32();
                            ctx_menu.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                            ctx_menu.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                            ctx_menu.send_viewport_cmd(egui::ViewportCommand::Focus);
                        } else if is_exit {
                            restore_main_window_win32();
                        }
                        ctx_menu.request_repaint();
                    }
                }
            });

            // Dedicated tray-icon double-click listener thread.
            let q_icon = Arc::clone(&queue);
            let ctx_icon = ctx;
            std::thread::spawn(move || {
                let rx = TrayIconEvent::receiver();
                while let Ok(ev) = rx.recv() {
                    let should_show = matches!(
                        ev,
                        TrayIconEvent::DoubleClick {
                            button: MouseButton::Left,
                            ..
                        } | TrayIconEvent::Click {
                            button: MouseButton::Middle,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    );
                    if should_show {
                        if let Ok(mut g) = q_icon.lock() {
                            g.push(TrayCommand::ShowMain);
                        }
                        restore_main_window_win32();
                        ctx_icon.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        ctx_icon.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                        ctx_icon.send_viewport_cmd(egui::ViewportCommand::Focus);
                        ctx_icon.request_repaint();
                    }
                }
            });

            Some(Self {
                _tray: tray,
                checks,
                queue,
            })
        }

        pub fn sync_states(&self, running_ids: &[String]) {
            for (id, item) in &self.checks {
                let on = running_ids.iter().any(|r| r == id);
                item.set_checked(on);
            }
        }

        pub fn poll(&self) -> Vec<TrayCommand> {
            if let Ok(mut g) = self.queue.lock() {
                std::mem::take(&mut *g)
            } else {
                Vec::new()
            }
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
    use eframe::egui;

    pub struct TrayController;

    impl TrayController {
        pub fn new(_ctx: egui::Context) -> Option<Self> {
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
