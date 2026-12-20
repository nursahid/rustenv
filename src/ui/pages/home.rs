// Home page: cached machine summary + startup groups.

use crate::app::{gb, uptime_text, Act, App, LogLevel, Page};
use crate::model::SvcState;
use crate::theme;
use crate::ui::widgets::{
    empty_state, ghost_button, pill, primary_button, setup_card, startup_group_card, stat_card_w,
    GroupCardAction, StartupGroupCardArgs,
};
use eframe::egui::{self, Align, Layout, RichText};

impl App {
    pub fn page_home(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        let m = self.refresh_machine_if_stale();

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

        let installing_per_group: Vec<Vec<(String, String, Option<f32>)>> = self
            .home_groups
            .iter()
            .map(|g| {
                g.ids
                    .iter()
                    .filter(|id| self.installing.contains(*id))
                    .map(|id| {
                        let name = self
                            .services
                            .iter()
                            .find(|s| &s.id == id)
                            .map(|s| s.name.clone())
                            .unwrap_or_else(|| id.clone());
                        let (msg, pct) = self
                            .install_status
                            .get(id)
                            .cloned()
                            .unwrap_or_else(|| ("Installing…".to_string(), None));
                        (name, msg, pct)
                    })
                    .collect()
            })
            .collect();

        let mut acts: Vec<Act> = Vec::new();
        let mut new_group = false;
        let mut group_action: Option<GroupCardAction> = None;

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
                if ghost_button(ui, &pal, "Windows Security")
                .on_hover_text(if ind {
                    "Buka Windows Security (App & browser control / Smart App Control) sebelum instalasi jika binary terblokir (error 4551)"
                } else {
                    "Open Windows Security (App & browser control / Smart App Control) if Windows blocks downloaded binaries (error 4551)"
                })
                .clicked()
                {
                    let _ = crate::infra::os_open::open_windows_security();
                }
            });
        });
        ui.add_space(12.0);

        let card_w = ((ui.available_width() - 68.0) / 4.0).max(140.0);
        ui.horizontal(|ui| {
            stat_card_w(
                ui,
                &pal,
                if ind {
                    "Layanan berjalan"
                } else {
                    "Services running"
                },
                &format!("{} / {}", running, total),
                pal.ok,
                card_w,
            );
            stat_card_w(
                ui,
                &pal,
                if ind { "RAM terpakai" } else { "RAM in use" },
                &gb(m.ram_used),
                pal.accent,
                card_w,
            );
            stat_card_w(
                ui,
                &pal,
                if ind { "Inti CPU" } else { "CPU cores" },
                &m.cores.to_string(),
                pal.warn,
                card_w,
            );
            stat_card_w(
                ui,
                &pal,
                "Uptime",
                &uptime_text(m.uptime_secs),
                pal.muted,
                card_w,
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
                    if ind {
                        "Ringkasan server"
                    } else {
                        "Server summary"
                    },
                    |ui| {
                        egui::Grid::new("home_system")
                            .num_columns(2)
                            .spacing([26.0, 7.0])
                            .show(ui, |ui| {
                                let rows: [(&str, String); 8] = [
                                    (
                                        if ind {
                                            "Sistem operasi"
                                        } else {
                                            "Operating system"
                                        },
                                        m.os.clone(),
                                    ),
                                    (if ind { "Prosesor" } else { "Processor" }, m.cpu.clone()),
                                    (
                                        if ind { "Inti CPU" } else { "CPU cores" },
                                        m.cores.to_string(),
                                    ),
                                    (
                                        if ind {
                                            "RAM terpasang"
                                        } else {
                                            "RAM installed"
                                        },
                                        gb(m.ram_total),
                                    ),
                                    (
                                        if ind { "RAM terpakai" } else { "RAM in use" },
                                        format!("{} ({}%)", gb(m.ram_used), m.ram_load),
                                    ),
                                    ("Uptime", uptime_text(m.uptime_secs)),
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
                                "RAM dan uptime dibaca dari sistem operasi dan disegarkan tiap 2 detik."
                            } else {
                                "Memory and uptime are read from the operating system and refreshed every 2 seconds."
                            })
                            .size(12.2)
                            .color(pal.muted),
                        );
                    },
                );
                ui.add_space(14.0);

                // Bundled App: Rust Automator (enabled when Ollama or llama.cpp is active)
                let ollama_live = self
                    .services
                    .iter()
                    .find(|s| s.id == "ollama" && s.state == SvcState::Running)
                    .map(|s| s.port);
                let llama_live = self
                    .services
                    .iter()
                    .find(|s| s.id == "llamacpp" && s.state == SvcState::Running)
                    .map(|s| s.port);
                let ai_ready = ollama_live.is_some() || llama_live.is_some();
                let ra_running = self.rust_automator.is_running();
                let ra_installed = crate::infra::rust_automator::RustAutomatorManager::find_exe().is_some();

                setup_card(
                    ui,
                    &pal,
                    "Rust Automator — Local AI Automation Engine",
                    |ui| {
                        ui.horizontal(|ui| {
                            if ra_running {
                                pill(ui, "Running :8088", pal.ok);
                                if !self.rust_automator.active_backend.is_empty() {
                                    pill(ui, &self.rust_automator.active_backend, pal.accent);
                                }
                            } else if ai_ready {
                                let label = if let Some(p) = ollama_live {
                                    format!("Ollama :{} ready", p)
                                } else {
                                    format!("llama.cpp :{} ready", llama_live.unwrap_or(8080))
                                };
                                pill(ui, &label, pal.accent);
                            } else {
                                pill(
                                    ui,
                                    if ind {
                                        "Aktifkan Ollama / llama.cpp dulu"
                                    } else {
                                        "Start Ollama or llama.cpp first"
                                    },
                                    pal.muted,
                                );
                            }
                            if !ra_installed {
                                pill(ui, "Binary missing", pal.warn);
                            }
                        });
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(if ind {
                                "Mesin otomasi AI lokal berbasis Rust (Webhook, Cron, File Watcher & MCP) pada http://127.0.0.1:8088. Aktif otomatis saat Ollama atau llama.cpp berjalan."
                            } else {
                                "Local Rust AI automation engine (Webhook, Cron, File Watcher & MCP) on http://127.0.0.1:8088. Enabled when Ollama or llama.cpp is running."
                            })
                            .size(12.6)
                            .color(pal.muted),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ra_running {
                                if ghost_button(ui, &pal, if ind { "Hentikan" } else { "Stop" })
                                    .clicked()
                                {
                                    self.rust_automator.stop();
                                    self.add_app_log(LogLevel::Info, "Stopped Rust Automator");
                                    self.toast("Rust Automator stopped");
                                }
                                if primary_button(
                                    ui,
                                    &pal,
                                    if ind { "Buka Status :8088" } else { "Open :8088/health" },
                                    140.0,
                                )
                                .clicked()
                                {
                                    let _ = crate::infra::os_open::open_in_browser(
                                        "http://127.0.0.1:8088/health",
                                    );
                                }
                                if crate::infra::rust_automator::RustAutomatorManager::find_visual_exe()
                                    .is_some()
                                    && primary_button(
                                        ui,
                                        &pal,
                                        if ind {
                                            "Buka Rust Visual Automator"
                                        } else {
                                            "Launch Rust Visual Automator"
                                        },
                                        195.0,
                                    )
                                    .clicked()
                                {
                                    match self.rust_automator.launch_visual() {
                                        Ok(()) => {
                                            self.add_app_log(
                                                LogLevel::Info,
                                                "Launched Rust Visual Automator",
                                            );
                                            self.toast_with(
                                                crate::app::ToastKind::Success,
                                                "Rust Visual Automator dibuka",
                                            );
                                        }
                                        Err(e) => {
                                            self.add_app_log(LogLevel::Error, &e);
                                            self.toast_with(crate::app::ToastKind::Error, &e);
                                        }
                                    }
                                }
                            } else {
                                ui.add_enabled_ui(ai_ready && ra_installed, |ui| {
                                    if primary_button(
                                        ui,
                                        &pal,
                                        if ind {
                                            "Jalankan Rust Automator"
                                        } else {
                                            "Start Rust Automator"
                                        },
                                        170.0,
                                    )
                                    .on_disabled_hover_text(if ind {
                                        "Nyalakan layanan Ollama atau llama.cpp terlebih dahulu untuk mengaktifkan Rust Automator"
                                    } else {
                                        "Start Ollama or llama.cpp service first to enable Rust Automator"
                                    })
                                    .clicked()
                                    {
                                        let (url, lbl) = if let Some(p) = ollama_live {
                                            (format!("http://127.0.0.1:{}", p), format!("Ollama :{}", p))
                                        } else {
                                            let p = llama_live.unwrap_or(8080);
                                            (format!("http://127.0.0.1:{}", p), format!("llama.cpp :{}", p))
                                        };
                                        match self.rust_automator.start(&url, &lbl) {
                                            Ok(pid) => {
                                                let msg = format!(
                                                    "Rust Automator running on :8088 ({}, pid {})",
                                                    lbl, pid
                                                );
                                                self.add_app_log(LogLevel::Info, &msg);
                                                self.toast_with(
                                                    crate::app::ToastKind::Success,
                                                    &msg,
                                                );
                                            }
                                            Err(e) => {
                                                self.add_app_log(LogLevel::Error, &e);
                                                self.toast_with(crate::app::ToastKind::Error, &e);
                                            }
                                        }
                                    }
                                });
                            }
                            if ghost_button(ui, &pal, "Config").clicked() {
                                let cfg_dir =
                                    crate::infra::rust_automator::RustAutomatorManager::config_dir();
                                let _ = std::fs::create_dir_all(&cfg_dir);
                                let _ = crate::infra::os_open::open_folder(&cfg_dir);
                            }
                            if ghost_button(ui, &pal, "Log").clicked() {
                                let lp =
                                    crate::infra::rust_automator::RustAutomatorManager::log_path();
                                if lp.is_file() {
                                    let _ = crate::infra::os_open::open_file(&lp);
                                } else if let Some(parent) = lp.parent() {
                                    let _ = std::fs::create_dir_all(parent);
                                    let _ = crate::infra::os_open::open_folder(parent);
                                }
                            }
                        });
                    },
                );
                ui.add_space(14.0);

                if !self.installing.is_empty() {
                    setup_card(
                        ui,
                        &pal,
                        if ind {
                            "Instalasi paket & unduhan model berlangsung"
                        } else {
                            "Installing packages & downloading models"
                        },
                        |ui| {
                            let mut active: Vec<(String, String, Option<f32>)> = self
                                .installing
                                .iter()
                                .map(|id| {
                                    let name = self
                                        .services
                                        .iter()
                                        .find(|s| &s.id == id)
                                        .map(|s| s.name.clone())
                                        .unwrap_or_else(|| id.clone());
                                    let (msg, pct) = self
                                        .install_status
                                        .get(id)
                                        .cloned()
                                        .unwrap_or_else(|| ("Installing…".to_string(), None));
                                    (name, msg, pct)
                                })
                                .collect();
                            active.sort_by(|a, b| a.0.cmp(&b.0));
                            for (name, msg, pct) in active {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(RichText::new(&name).size(13.2).strong().color(pal.text));
                                    ui.label(RichText::new("—").color(pal.muted));
                                    ui.label(RichText::new(&msg).size(12.6).color(pal.warn));
                                });
                                ui.add(
                                    egui::ProgressBar::new(pct.unwrap_or(0.35).clamp(0.04, 1.0))
                                        .desired_height(6.0)
                                        .animate(true)
                                        .fill(pal.warn),
                                );
                                ui.add_space(6.0);
                            }
                        },
                    );
                    ui.add_space(12.0);
                }

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(if ind {
                                "KELOMPOK STARTUP"
                            } else {
                                "STARTUP GROUPS"
                            })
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
                        if ind {
                            "Belum ada kelompok"
                        } else {
                            "No startup group yet"
                        },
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
                    let w = ((avail - 16.0 - gap * (cols as f32 - 1.0)) / cols as f32 - 26.0)
                        .max(196.0);
                    for chunk in (0..self.home_groups.len()).collect::<Vec<_>>().chunks(cols) {
                        ui.horizontal_top(|ui| {
                            for &g in chunk {
                                let (live, _) = per_group[g];
                                if let Some(act) = startup_group_card(
                                    ui,
                                    StartupGroupCardArgs {
                                        pal: &pal,
                                        ind,
                                        name: &self.home_groups[g].name,
                                        chip_names: &chip_names[g],
                                        installing_chips: &installing_per_group[g],
                                        live,
                                        idx: g,
                                        width: w,
                                    },
                                ) {
                                    group_action = Some(act);
                                }
                                ui.add_space(gap);
                            }
                        });
                        ui.add_space(6.0);
                    }
                }
            });

        for a in acts {
            self.apply(a);
        }
        if new_group {
            self.open_group_dialog(None);
        }
        match group_action {
            Some(GroupCardAction::Edit(g)) => self.open_group_dialog(Some(g)),
            Some(GroupCardAction::Remove(g)) => {
                if g < self.home_groups.len() {
                    let gone = self.home_groups.remove(g);
                    self.save_settings();
                    self.add_app_log(
                        LogLevel::Info,
                        &format!("Startup group {} removed", gone.name),
                    );
                    self.toast(if ind {
                        "Kelompok dihapus"
                    } else {
                        "Group removed"
                    });
                }
            }
            Some(GroupCardAction::Start(g)) => {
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
                        LogLevel::Info,
                        &format!("Startup group {} requested start for {} service(s)", grp.name, n),
                    );
                }
            }
            None => {}
        }
    }
}
