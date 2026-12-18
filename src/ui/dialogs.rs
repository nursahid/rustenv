// Modal dialogs: Startup Group, Web-GUI Install Step, Add Site, New Cron Job, Models Folder Picker.

use crate::app::actions::write_vhost;
use crate::app::{default_models_dir, Act, App, LogLevel, StartupGroup};
use crate::bins;
use crate::infra::{installer, os_open};
use crate::model::{CronJob, CronSpec, Group, Site, SvcState};
use crate::ui::widgets::{
    field_label, ghost_button, group_name, join_path, modal_header, parent_path, pill,
    primary_button, read_dirs, title_ink,
};
use eframe::egui::{self, Color32, RichText, Rounding, Stroke, Vec2};

impl App {
    pub fn group_dialog(&mut self, ctx: &egui::Context) {
        if !self.group_modal {
            return;
        }
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        let mut open = self.group_modal;
        let mut save = false;
        let mut close = false;
        egui::Window::new(if ind {
            "Kelompok startup"
        } else {
            "Startup group"
        })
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
                if ind {
                    "Kelompok startup"
                } else {
                    "Startup group"
                },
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
                    for &g in &Group::ALL {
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
            // BL-14: sanitize name, reject empty service list and duplicate names.
            let clean_name = self
                .group_draft_name
                .replace(['|', '\r', '\n'], " ")
                .trim()
                .to_string();
            let name = if clean_name.is_empty() {
                if ind { "Kelompok" } else { "Group" }.to_string()
            } else {
                clean_name
            };
            if self.group_draft_ids.is_empty() {
                self.toast(if ind {
                    "Pilih minimal satu layanan"
                } else {
                    "Pick at least one service"
                });
                return;
            }
            let duplicate = self
                .home_groups
                .iter()
                .enumerate()
                .any(|(i, g)| Some(i) != self.group_edit && g.name.eq_ignore_ascii_case(&name));
            if duplicate {
                self.toast(if ind {
                    "Nama kelompok sudah dipakai"
                } else {
                    "A group with that name already exists"
                });
                return;
            }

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
            self.add_app_log(LogLevel::Info, &format!("Startup group {} saved", name));
            self.toast(if ind {
                "Kelompok disimpan"
            } else {
                "Group saved"
            });
            self.group_modal = false;
        } else {
            self.group_modal = open && !close;
        }
    }

    pub fn gui_dialog(&mut self, ctx: &egui::Context) {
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
        let bin = self.cached_bin_state(idx);
        let is_ready = bin == bins::State::Ready;

        // BL-10: Distinguish "program missing" from "program ready, port not listening".
        let title = if is_ready {
            if ind {
                format!("{} belum menjawab di port {}", s.name, port)
            } else {
                format!("{} is not listening on port {}", s.name, port)
            }
        } else if ind {
            format!("Pasang {}", s.name)
        } else {
            format!("Install {}", s.name)
        };
        let mut path_show = folder.display().to_string();
        let mut open = true;
        let mut close = false;
        let mut show_folder = false;
        let mut check = false;
        let mut install_now = false;
        let can_install = !is_ready && installer::source_for(&s.id).is_some();
        let is_installing = self.installing.contains(&s.id);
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
                let lead = if is_ready {
                    if ind {
                        format!(
                            "Program {} sudah ada di komputer ini, tetapi belum ada layanan yang menjawab di port {}. Pastikan prosesnya sudah berjalan lalu periksa lagi.",
                            s.name, port
                        )
                    } else {
                        format!(
                            "{} is installed on this computer, but nothing is listening on port {} yet. Make sure the process is running, then check again.",
                            s.name, port
                        )
                    }
                } else if ind {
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
                        bins::State::Ready => (if ind { "siap" } else { "ready" }, pal.ok),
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
                        format!(
                            "1. Salin program {} ke folder di atas dengan nama {}.",
                            s.name, exe
                        ),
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
                        format!(
                            "1. Put the {} program in the folder above, named {}.",
                            s.name, exe
                        ),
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
                    if is_installing {
                        ui.spinner();
                        ui.label(
                            RichText::new(if ind { "Memasang…" } else { "Installing…" })
                                .size(13.0)
                                .color(pal.warn),
                        );
                    } else if can_install {
                        let inst_lbl = if ind {
                            "Pasang sekarang"
                        } else {
                            "Install now"
                        };
                        if primary_button(ui, &pal, inst_lbl, 120.0).clicked() {
                            install_now = true;
                        }
                    }
                    let open_lbl = if ind { "Buka folder" } else { "Open folder" };
                    if ghost_button(ui, &pal, open_lbl).clicked() {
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

        if close {
            self.gui_hint = None;
            return;
        }
        if install_now {
            self.apply(Act::InstallBinary(idx));
        }
        if show_folder {
            let _ = std::fs::create_dir_all(&folder);
            match os_open::open_folder(&folder) {
                Ok(()) => self.add_app_log(
                    LogLevel::Info,
                    &format!("Opened {} in the file manager", folder.display()),
                ),
                Err(e) => self.toast(&format!("Could not open the folder: {}", e)),
            }
        }
        if check {
            self.bin_states = bins::scan(&self.services);
            self.bins_cached_at = self.now;
            if bins::state(&self.services[idx]) == bins::State::Ready {
                self.gui_hint = None;
                if self.services[idx].state == SvcState::Running {
                    self.finish_open(idx);
                } else {
                    self.toast(&format!(
                        "Program found — press Start on {} to run it",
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

    pub fn site_dialog(&mut self, ctx: &egui::Context) {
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
            // LB-11: strict validation for domain, port, duplicates, and SSL/port 80.
            let domain = self.site_draft.domain.trim().to_ascii_lowercase();
            if domain.is_empty() || domain.contains(char::is_whitespace) || !domain.contains('.') {
                self.toast("Enter a valid domain without spaces (e.g. app.test)");
                return;
            }
            if self
                .sites
                .iter()
                .any(|s| s.domain.eq_ignore_ascii_case(&domain))
            {
                self.toast("A site with that domain already exists");
                return;
            }
            let Ok(port) = self.site_draft.port.trim().parse::<u16>() else {
                self.toast("Port must be a number between 1 and 65535");
                return;
            };
            if port == 0 {
                self.toast("Port must be between 1 and 65535");
                return;
            }
            if self.site_draft.ssl && port == 80 {
                self.toast("HTTPS should not use port 80 (try 443)");
                return;
            }

            let server = ["Nginx", "Apache", "Caddy"][self.site_draft.server].to_string();
            let root = if self.site_draft.root.trim().is_empty() {
                format!("{}/{}", self.setup_root.trim_end_matches(['/', '\\']), domain)
            } else {
                self.site_draft.root.trim().to_string()
            };
            let site = Site {
                domain: domain.clone(),
                root,
                port,
                server,
                ssl: self.site_draft.ssl,
                enabled: true,
                remark: String::new(),
            };
            match write_vhost(&site) {
                Ok(path) => {
                    self.add_app_log(
                        LogLevel::Info,
                        &format!(
                            "Created site {} (vhost written to {}; OS hosts file not modified)",
                            domain,
                            path.display()
                        ),
                    );
                }
                Err(e) => {
                    self.add_app_log(
                        LogLevel::Warn,
                        &format!("Created site {} (vhost write failed: {})", domain, e),
                    );
                }
            }
            self.sites.push(site);
            self.save_settings();
            self.toast(&format!("Site {} created", domain));
            self.site_draft.domain.clear();
            self.site_draft.root = format!("{}/", self.setup_root.trim_end_matches(['/', '\\']));
            self.site_modal = false;
        } else {
            self.site_modal = open && !close;
        }
    }

    pub fn cron_dialog(&mut self, ctx: &egui::Context) {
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
                        .hint_text("echo hello")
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
            let cmd = self.cron_draft.command.trim().to_string();
            if cmd.is_empty() {
                self.cron_error = Some("command cannot be empty".to_string());
                return;
            }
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
                        command: cmd,
                        enabled: true,
                        last_run_min: 0,
                        last_error: None,
                    });
                    self.save_settings();
                    self.add_app_log(LogLevel::Info, &format!("Scheduled job {} added", name));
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

    pub fn picker_dialog(&mut self, ctx: &egui::Context) {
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

        // PF-04: cache directory listing for 2 seconds per path.
        if self.picker_dirs_cache.0 != self.picker_path
            || self.now - self.picker_dirs_cache.1 >= 2.0
        {
            let listing = read_dirs(&self.picker_path);
            self.picker_dirs_cache = (self.picker_path.clone(), self.now, listing);
        }
        let cached_listing = self.picker_dirs_cache.2.clone();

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
            match &cached_listing {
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
                                let full = join_path(&self.picker_path, name);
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
                    if ind {
                        "Pakai folder ini"
                    } else {
                        "Use this folder"
                    },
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
                self.models_llamacpp = path;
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
}
