// Modal dialogs: Startup Group, Web-GUI Install Step, Add Site, New Cron Job, Models Folder Picker.

use crate::app::actions::{ensure_site_ssl_cert, find_available_port, write_vhost};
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
        .min_width(430.0)
        .max_width(430.0)
        .show(ctx, |ui| {
            ui.set_width(430.0);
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
                    .margin(egui::Margin::symmetric(10.0, 6.0))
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
            .min_width(440.0)
            .max_width(440.0)
            .show(ctx, |ui| {
                ui.set_width(440.0);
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
                        .margin(egui::Margin::symmetric(10.0, 6.0))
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
        let rust_running = self.svc_running("rust");
        let rust_idx = self.svc_index("rust");
        let mut open = self.site_modal;
        let mut create = false;
        let mut close = false;
        let mut want_browse = false;
        let mut want_start_rust = false;

        let frameworks = [
            "None (Empty / Static)",
            "Laravel PHP",
            "Laravel Rust",
            "CodeIgniter 4",
        ];

        let is_edit = self.site_edit.is_some();
        let modal_title = if is_edit { "Edit site" } else { "Add site" };

        egui::Window::new(modal_title)
            .id(egui::Id::new("site_modal_fixed"))
            .open(&mut open)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .min_width(480.0)
            .max_width(480.0)
            .show(ctx, |ui| {
                ui.set_width(480.0);
                let ink = title_ink(&pal, self.light, self.title_color);
                if modal_header(ui, &pal, ink, modal_title) {
                    close = true;
                }
                ui.add_space(4.0);

                field_label(ui, &pal, "Site domain");
                ui.add(
                    egui::TextEdit::singleline(&mut self.site_draft.domain)
                        .hint_text("myapp.test")
                        .margin(egui::Margin::symmetric(10.0, 6.0))
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(10.0);

                field_label(ui, &pal, "Install location (Root directory)");
                ui.horizontal(|ui| {
                    let browse_w = 88.0;
                    let input_w = (ui.available_width() - browse_w - 10.0).max(200.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.site_draft.root)
                            .hint_text("./www/myapp")
                            .margin(egui::Margin::symmetric(10.0, 6.0))
                            .desired_width(input_w),
                    );
                    if ghost_button(ui, &pal, "Browse…").clicked() {
                        want_browse = true;
                    }
                });
                ui.add_space(10.0);

                field_label(ui, &pal, "Framework (optional)");
                ui.horizontal(|ui| {
                    let fw_idx = self.site_draft.framework.min(frameworks.len() - 1);
                    egui::ComboBox::from_id_salt("site_framework")
                        .width(230.0)
                        .selected_text(frameworks[fw_idx])
                        .show_ui(ui, |ui| {
                            for (i, label) in frameworks.iter().enumerate() {
                                ui.selectable_value(&mut self.site_draft.framework, i, *label);
                            }
                        });
                    if self.site_draft.framework == 2 {
                        ui.add_space(8.0);
                        if rust_running {
                            pill(ui, "Rust running ✓", pal.ok);
                        } else {
                            pill(ui, "Rust stopped", pal.danger);
                            if rust_idx.is_some()
                                && ghost_button(ui, &pal, "Start Rust").clicked()
                            {
                                want_start_rust = true;
                            }
                        }
                    }
                });
                if self.site_draft.framework == 2 && !rust_running {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Rust service must be running before installing Laravel Rust.",
                        )
                        .size(12.2)
                        .color(pal.warn),
                    );
                }
                ui.add_space(10.0);

                let active_servers: Vec<String> = self
                    .services
                    .iter()
                    .filter(|s| s.group == Group::Web && s.state == SvcState::Running)
                    .map(|s| s.name.clone())
                    .collect();
                if !active_servers.is_empty() && self.site_draft.server >= active_servers.len() {
                    self.site_draft.server = 0;
                }

                egui::Grid::new("site_dialog_opts")
                    .num_columns(3)
                    .spacing([16.0, 6.0])
                    .show(ui, |ui| {
                        field_label(ui, &pal, "Web server");
                        field_label(ui, &pal, "Port");
                        field_label(ui, &pal, "SSL");
                        ui.end_row();

                        let selected_srv = active_servers
                            .get(self.site_draft.server)
                            .map(|s| s.as_str())
                            .unwrap_or("No active web server");
                        egui::ComboBox::from_id_salt("srv")
                            .width(145.0)
                            .selected_text(selected_srv)
                            .show_ui(ui, |ui| {
                                if active_servers.is_empty() {
                                    ui.label(
                                        RichText::new("Start Nginx / Apache / Caddy first")
                                            .size(12.0)
                                            .color(pal.warn),
                                    );
                                } else {
                                    for (i, s) in active_servers.iter().enumerate() {
                                        ui.selectable_value(&mut self.site_draft.server, i, s);
                                    }
                                }
                            });

                        ui.add(
                            egui::TextEdit::singleline(&mut self.site_draft.port)
                                .margin(egui::Margin::symmetric(10.0, 6.0))
                                .desired_width(80.0),
                        );

                        if ui
                            .checkbox(&mut self.site_draft.ssl, "Enable HTTPS (auto SSL)")
                            .changed()
                        {
                            if self.site_draft.ssl {
                                let p = find_available_port(443);
                                self.site_draft.port = p.to_string();
                            } else if matches!(
                                self.site_draft.port.trim(),
                                "443" | "8443" | "8444" | "8445" | "9443" | "4443"
                            ) {
                                self.site_draft.port = "80".to_string();
                            }
                        }
                        ui.end_row();
                    });

                ui.add_space(12.0);
                ui.separator();
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let submit_lbl = if is_edit { "Save changes" } else { "Create site" };
                    if primary_button(ui, &pal, submit_lbl, 118.0).clicked() {
                        create = true;
                    }
                    if ghost_button(ui, &pal, "Cancel").clicked() {
                        close = true;
                    }
                });
            });

        if want_start_rust {
            if let Some(idx) = rust_idx {
                self.apply(Act::Start(idx));
            }
        }
        if want_browse {
            let cur = self.site_draft.root.trim();
            let start_dir = if cur.is_empty() || cur == "./www/" || cur == "./www" {
                crate::model::app_base_dir()
                    .join("www")
                    .display()
                    .to_string()
            } else {
                cur.to_string()
            };
            let (tx, rx) = std::sync::mpsc::channel();
            self.browse_rx = Some(rx);
            std::thread::spawn(move || {
                let picked = os_open::browse_folder_native(&start_dir);
                let _ = tx.send(picked);
            });
        }

        if create {
            // LB-11: strict validation for domain, port, duplicates, SSL, and Laravel Rust prerequisite.
            let domain = self.site_draft.domain.trim().to_ascii_lowercase();
            if domain.is_empty() || domain.contains(char::is_whitespace) || !domain.contains('.') {
                self.toast("Enter a valid domain without spaces (e.g. app.test)");
                return;
            }
            if self
                .sites
                .iter()
                .enumerate()
                .any(|(idx, s)| Some(idx) != self.site_edit && s.domain.eq_ignore_ascii_case(&domain))
            {
                self.toast("A site with that domain already exists");
                return;
            }
            if self.site_draft.framework == 2 && !rust_running {
                self.toast("Start the Rust service first before installing Laravel Rust");
                return;
            }
            let Ok(mut port) = self.site_draft.port.trim().parse::<u16>() else {
                self.toast("Port must be a number between 1 and 65535");
                return;
            };
            if port == 0 {
                self.toast("Port must be between 1 and 65535");
                return;
            }
            if self.site_draft.ssl {
                if port == 80 || port == 443 {
                    port = find_available_port(443);
                }
                let _ = ensure_site_ssl_cert(&domain);
            }

            let active_servers: Vec<String> = self
                .services
                .iter()
                .filter(|s| s.group == Group::Web && s.state == SvcState::Running)
                .map(|s| s.name.clone())
                .collect();
            if active_servers.is_empty() {
                self.toast("Start a web server (e.g. Nginx) first before creating a site");
                return;
            }
            let server = active_servers
                .get(self.site_draft.server)
                .cloned()
                .unwrap_or_else(|| active_servers[0].clone());
            let base_root = if self.site_draft.root.trim().is_empty()
                || self.site_draft.root.trim().ends_with(['/', '\\'])
            {
                let prefix = if self.site_draft.root.trim().is_empty() {
                    self.setup_root.trim_end_matches(['/', '\\']).to_string()
                } else {
                    self.site_draft
                        .root
                        .trim()
                        .trim_end_matches(['/', '\\'])
                        .to_string()
                };
                let folder_slug = domain.split('.').next().unwrap_or(&domain);
                format!("{}/{}", prefix, folder_slug)
            } else {
                self.site_draft.root.trim().to_string()
            };

            let framework = self.site_draft.framework;
            let docroot = if framework == 1 || framework == 3 {
                format!("{}/public", base_root.trim_end_matches(['/', '\\']))
            } else {
                base_root.clone()
            };
            let remark = match framework {
                1 => "Laravel PHP".to_string(),
                2 => "Laravel Rust".to_string(),
                3 => "CodeIgniter 4".to_string(),
                _ => String::new(),
            };

            let prev_proxy = self
                .site_edit
                .and_then(|ei| self.sites.get(ei))
                .map(|s| s.proxy_pass.clone())
                .unwrap_or_default();
            let site = Site {
                domain: domain.clone(),
                root: docroot,
                port,
                server,
                ssl: self.site_draft.ssl,
                enabled: true,
                remark,
                proxy_pass: prev_proxy,
            };
            match write_vhost(&site) {
                Ok(path) => {
                    self.add_app_log(
                        LogLevel::Info,
                        &format!(
                            "Created site {} (vhost written to {}; port {}; SSL={})",
                            domain,
                            path.display(),
                            port,
                            site.ssl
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

            if framework > 0 {
                let target_dir = {
                    let p = std::path::Path::new(&base_root);
                    if p.is_absolute() {
                        p.to_path_buf()
                    } else {
                        let rel = base_root
                            .trim_start_matches("./")
                            .trim_start_matches(".\\");
                        crate::model::app_base_dir().join(rel)
                    }
                };
                let proxy = self.proxy_url();
                let dom_clone = domain.clone();
                let (tx, rx) = std::sync::mpsc::channel();
                self.scaffold_rx = Some(rx);
                std::thread::spawn(move || {
                    let res = installer::scaffold_framework(
                        framework,
                        &target_dir,
                        &dom_clone,
                        proxy.as_deref(),
                    );
                    let _ = tx.send(res);
                });
                self.toast(&format!(
                    "Site {} created — installing {}…",
                    domain, frameworks[framework]
                ));
            } else {
                self.toast(&format!("Site {} created", domain));
            }

            if let Some(edit_idx) = self.site_edit {
                if let Some(old_site) = self.sites.get(edit_idx).cloned() {
                    if !old_site.domain.eq_ignore_ascii_case(&site.domain) {
                        let _ = std::fs::remove_file(crate::app::actions::vhost_path_for(&old_site));
                    }
                }
                if edit_idx < self.sites.len() {
                    self.sites[edit_idx] = site;
                }
                self.save_settings();
                self.reload_nginx_if_running();
                self.toast(&format!("Site {} updated", domain));
            } else {
                self.sites.push(site);
                self.save_settings();
                self.reload_nginx_if_running();
            }
            self.site_edit = None;
            self.site_draft.domain.clear();
            self.site_draft.root = format!("{}/", self.setup_root.trim_end_matches(['/', '\\']));
            self.site_draft.port = "80".to_string();
            self.site_draft.ssl = false;
            self.site_draft.framework = 0;
            self.site_modal = false;
        } else {
            self.site_modal = open && !close;
            if !self.site_modal {
                self.site_edit = None;
            }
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
            .min_width(410.0)
            .max_width(410.0)
            .show(ctx, |ui| {
                ui.set_width(410.0);
                let ink = title_ink(&pal, self.light, self.title_color);
                if modal_header(ui, &pal, ink, "New job") {
                    close = true;
                }
                field_label(ui, &pal, "Name");
                ui.add(
                    egui::TextEdit::singleline(&mut self.cron_draft.name)
                        .hint_text("clear cache")
                        .margin(egui::Margin::symmetric(10.0, 6.0))
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(9.0);
                field_label(ui, &pal, "Schedule");
                ui.add(
                    egui::TextEdit::singleline(&mut self.cron_draft.expr)
                        .hint_text("*/5 * * * *")
                        .margin(egui::Margin::symmetric(10.0, 6.0))
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(9.0);
                field_label(ui, &pal, "Command");
                ui.add(
                    egui::TextEdit::singleline(&mut self.cron_draft.command)
                        .hint_text("echo hello")
                        .margin(egui::Margin::symmetric(10.0, 6.0))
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

        let picker_title = if target == 2 {
            if ind {
                "Pilih folder situs"
            } else {
                "Choose a site folder"
            }
        } else if ind {
            "Pilih folder model"
        } else {
            "Choose a models folder"
        };

        egui::Window::new(picker_title)
        .open(&mut open)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .min_width(470.0)
        .max_width(470.0)
        .show(ctx, |ui| {
            ui.set_width(470.0);
            let ink = title_ink(&pal, self.light, self.title_color);
            if modal_header(ui, &pal, ink, picker_title) {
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
                egui::TextEdit::singleline(&mut self.picker_path)
                    .margin(egui::Margin::symmetric(10.0, 6.0))
                    .desired_width(f32::INFINITY),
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
            self.picker_path = if target == 2 {
                crate::model::app_base_dir()
                    .join("www")
                    .display()
                    .to_string()
            } else {
                default_models_dir(target)
            };
        }
        if let Some(p) = go {
            self.picker_path = p;
        }
        if choose {
            let path = self.picker_path.trim().to_string();
            if target == 2 {
                self.site_draft.root = path;
            } else {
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
            }
            close = true;
        }
        if close || !open {
            self.picker_open = false;
        }
    }

    pub fn update_dialog(&mut self, ctx: &egui::Context) {
        if !self.updater.prompt_open {
            return;
        }
        let Some(info) = self.updater.available.clone() else {
            self.updater.prompt_open = false;
            return;
        };
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        let mut open = self.updater.prompt_open;
        let mut approve = false;
        let mut dismiss = false;

        egui::Window::new(if ind {
            "Pembaruan tersedia"
        } else {
            "Update available"
        })
        .id(egui::Id::new("update_modal_fixed"))
        .open(&mut open)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .min_width(420.0)
        .max_width(420.0)
        .show(ctx, |ui| {
            ui.set_width(420.0);
            let ink = title_ink(&pal, self.light, self.title_color);
            if modal_header(
                ui,
                &pal,
                ink,
                if ind {
                    "Pembaruan RustEnv tersedia"
                } else {
                    "RustEnv update available"
                },
            ) {
                dismiss = true;
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                pill(
                    ui,
                    &format!("v{}", crate::infra::updater::CURRENT_VERSION),
                    pal.muted,
                );
                ui.label(RichText::new("→").color(pal.muted));
                pill(ui, &format!("v{}", info.version), pal.ok);
            });
            ui.add_space(8.0);
            ui.label(
                RichText::new(if ind {
                    "Versi baru ditemukan di GitHub (nursahid/rustenv). Jika disetujui, paket pembaruan akan diunduh diam-diam di latar belakang."
                } else {
                    "A new release is available on GitHub (nursahid/rustenv). If approved, it will download quietly in the background."
                })
                .size(13.0)
                .color(pal.text),
            );
            if !info.notes.trim().is_empty() {
                ui.add_space(8.0);
                egui::Frame::none()
                    .fill(pal.card)
                    .rounding(Rounding::same(8.0))
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .inner_margin(egui::Margin::symmetric(10.0, 8.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(info.notes.trim())
                                .size(12.2)
                                .color(pal.muted),
                        );
                    });
            }
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if primary_button(
                    ui,
                    &pal,
                    if ind {
                        "Unduh pembaruan"
                    } else {
                        "Download update"
                    },
                    142.0,
                )
                .clicked()
                {
                    approve = true;
                }
                if ghost_button(ui, &pal, if ind { "Nanti" } else { "Later" }).clicked() {
                    dismiss = true;
                }
            });
        });

        if approve {
            let proxy = self.proxy_url();
            self.updater.start_download(&info, proxy);
        } else if dismiss || !open {
            self.updater.prompt_open = false;
        }
    }

    pub fn flyenv_dialog(&mut self, ctx: &egui::Context) {
        if !self.flyenv_modal {
            return;
        }
        let Some(scan) = self.flyenv_scan.clone() else {
            self.flyenv_modal = false;
            return;
        };
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        let mut open = self.flyenv_modal;
        let mut do_import = false;
        let mut close = false;

        egui::Window::new(if ind {
            "Impor dari FlyEnv"
        } else {
            "Import from FlyEnv"
        })
        .id(egui::Id::new("flyenv_modal_fixed"))
        .open(&mut open)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .min_width(500.0)
        .max_width(500.0)
        .show(ctx, |ui| {
            ui.set_width(500.0);
            let ink = title_ink(&pal, self.light, self.title_color);
            if modal_header(
                ui,
                &pal,
                ink,
                if ind {
                    "Impor pengaturan & data FlyEnv"
                } else {
                    "Import FlyEnv settings & data"
                },
            ) {
                close = true;
            }
            ui.label(
                RichText::new(format!(
                    "{}: {}",
                    if ind {
                        "Folder FlyEnv terdeteksi"
                    } else {
                        "Detected FlyEnv folder"
                    },
                    scan.root.display()
                ))
                .size(12.6)
                .color(pal.muted),
            );
            ui.add_space(10.0);

            if !scan.sites.is_empty() {
                ui.checkbox(
                    &mut self.flyenv_imp_sites,
                    RichText::new(format!(
                        "{} ({} sites)",
                        if ind {
                            "Impor situs & lokasi folder proyek"
                        } else {
                            "Import sites & project folder paths"
                        },
                        scan.sites.len()
                    ))
                    .size(13.4)
                    .strong()
                    .color(pal.text),
                );
                let preview: String = scan
                    .sites
                    .iter()
                    .take(5)
                    .map(|s| s.domain.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                ui.label(
                    RichText::new(format!("   {}", preview))
                        .size(12.0)
                        .color(pal.muted),
                );
                ui.add_space(6.0);
            }

            if !scan.db_folders.is_empty() {
                ui.checkbox(
                    &mut self.flyenv_imp_db,
                    RichText::new(format!(
                        "{} ({})",
                        if ind {
                            "Salin/pindahkan data database ke folder RustEnv"
                        } else {
                            "Transfer compatible database data folders into RustEnv"
                        },
                        scan.db_folders.len()
                    ))
                    .size(13.4)
                    .strong()
                    .color(pal.text),
                );
                for db in &scan.db_folders {
                    ui.label(
                        RichText::new(format!(
                            "   {} : {} → {}",
                            db.label,
                            db.src.display(),
                            db.dst.display()
                        ))
                        .size(11.8)
                        .color(pal.muted),
                    );
                }
                ui.add_space(6.0);
            }

            if scan.ollama_models_src.is_some() || scan.ai_provider.is_some() {
                ui.checkbox(
                    &mut self.flyenv_imp_ollama,
                    RichText::new(if ind {
                        "Impor model Ollama & setelan bawaan AI FlyEnv"
                    } else {
                        "Import Ollama models & FlyEnv AI defaults"
                    })
                    .size(13.4)
                    .strong()
                    .color(pal.text),
                );
                if let Some(ref src) = scan.ollama_models_src {
                    ui.label(
                        RichText::new(format!(
                            "   Ollama models: {} → {}",
                            src.display(),
                            scan.ollama_models_dst.display()
                        ))
                        .size(11.8)
                        .color(pal.muted),
                    );
                }
                ui.add_space(6.0);
            }

            ui.separator();
            ui.add_space(6.0);
            ui.checkbox(
                &mut self.flyenv_move_folders,
                RichText::new(if ind {
                    "Pindahkan folder (hapus sumber di FlyEnv setelah selesai)"
                } else {
                    "Move folders (remove source in FlyEnv after transfer)"
                })
                .size(12.6)
                .color(pal.warn),
            );

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if self.flyenv_busy {
                    ui.spinner();
                    ui.label(
                        RichText::new(if ind {
                            "Memindahkan data…"
                        } else {
                            "Migrating data…"
                        })
                        .size(13.0)
                        .color(pal.warn),
                    );
                } else {
                    if primary_button(
                        ui,
                        &pal,
                        if ind { "Impor sekarang" } else { "Import now" },
                        136.0,
                    )
                    .clicked()
                    {
                        do_import = true;
                    }
                    if ghost_button(ui, &pal, if ind { "Nanti" } else { "Later" }).clicked() {
                        close = true;
                    }
                }
            });
        });

        if do_import {
            let mut imported_sites = 0usize;
            if self.flyenv_imp_sites {
                let certs_dir = crate::model::app_base_dir().join("data").join("certs");
                let _ = std::fs::create_dir_all(&certs_dir);
                for s in &scan.sites {
                    if !self
                        .sites
                        .iter()
                        .any(|cur| cur.domain.eq_ignore_ascii_case(&s.domain))
                    {
                        if s.ssl {
                            if let Some((src_crt, src_key)) =
                                scan.site_certs.get(&s.domain.to_ascii_lowercase())
                            {
                                let _ = std::fs::copy(
                                    src_crt,
                                    certs_dir.join(format!("{}.crt", s.domain)),
                                );
                                let _ = std::fs::copy(
                                    src_key,
                                    certs_dir.join(format!("{}.key", s.domain)),
                                );
                            }
                            let _ = ensure_site_ssl_cert(&s.domain);
                        }
                        let _ = write_vhost(s);
                        self.sites.push(s.clone());
                        imported_sites += 1;
                    }
                }
                if imported_sites > 0 {
                    self.reload_nginx_if_running();
                }
            }
            if self.flyenv_imp_ollama {
                if let Some(ref prov) = scan.ai_provider {
                    self.chat_provider = prov.clone();
                }
                if scan.ollama_models_src.is_some() {
                    self.models_ollama = scan.ollama_models_dst.display().to_string();
                }
            }
            self.save_settings();

            let mut transfers: Vec<(String, std::path::PathBuf, std::path::PathBuf)> = Vec::new();
            if self.flyenv_imp_db {
                for db in &scan.db_folders {
                    transfers.push((db.label.clone(), db.src.clone(), db.dst.clone()));
                }
            }
            if self.flyenv_imp_ollama {
                if let Some(ref src) = scan.ollama_models_src {
                    transfers.push((
                        "Ollama models".to_string(),
                        src.clone(),
                        scan.ollama_models_dst.clone(),
                    ));
                }
            }

            if transfers.is_empty() {
                self.toast(&format!(
                    "Imported {} site(s) from FlyEnv",
                    imported_sites
                ));
                self.flyenv_modal = false;
            } else {
                let move_files = self.flyenv_move_folders;
                let (tx, rx) = std::sync::mpsc::channel();
                self.flyenv_busy = true;
                self.flyenv_rx = Some(rx);
                self.flyenv_modal = false;
                self.toast(if ind {
                    "Mengimpor folder FlyEnv di latar belakang…"
                } else {
                    "Transferring FlyEnv folders in background…"
                });
                std::thread::spawn(move || {
                    let mut total_files = 0usize;
                    let mut done_names = Vec::new();
                    for (label, src, dst) in transfers {
                        match crate::infra::flyenv::transfer_folder(&src, &dst, move_files) {
                            Ok(n) => {
                                total_files += n;
                                done_names.push(label);
                            }
                            Err(e) => {
                                let _ = tx.send(Err(e));
                                return;
                            }
                        }
                    }
                    let msg = format!(
                        "FlyEnv import finished: {} site(s), {} ({} file(s) transferred)",
                        imported_sites,
                        done_names.join(", "),
                        total_files
                    );
                    let _ = tx.send(Ok(msg));
                });
            }
        } else if close || !open {
            self.flyenv_modal = false;
        }
    }

    /// Internal text editor modal for editing a site's Nginx/Apache/Caddy vhost config.
    pub fn site_config_dialog(&mut self, ctx: &egui::Context) {
        if !self.site_cfg_modal {
            return;
        }
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        let ink = title_ink(&pal, self.light, self.title_color);
        let domain = self
            .site_cfg_idx
            .and_then(|i| self.sites.get(i))
            .map(|s| s.domain.clone())
            .unwrap_or_else(|| "site".to_string());
        let path_str = self.site_cfg_path.display().to_string();

        let mut open = true;
        let mut close = false;
        let mut save = false;
        let mut revert = false;
        let mut regen = false;
        let mut open_ext = false;

        let win = egui::Window::new(format!("site-cfg-{}", domain))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .fixed_size(Vec2::new(680.0, 500.0))
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .open(&mut open)
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(pal.card)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(egui::Margin::same(16.0)),
            );

        win.show(ctx, |ui| {
            ui.set_width(648.0);
            let title = if ind {
                format!("Editor Konfigurasi — {}", domain)
            } else {
                format!("Config Editor — {}", domain)
            };
            if modal_header(ui, &pal, ink, &title) {
                close = true;
            }
            ui.label(
                RichText::new(&path_str)
                    .size(12.2)
                    .monospace()
                    .color(pal.muted),
            );
            ui.add_space(8.0);

            egui::Frame::none()
                .fill(pal.bg)
                .rounding(Rounding::same(8.0))
                .stroke(Stroke::new(1.0_f32, pal.border))
                .inner_margin(egui::Margin::same(6.0))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("site_cfg_editor_scroll")
                        .max_height(340.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut self.site_cfg_draft)
                                    .font(egui::TextStyle::Monospace)
                                    .code_editor()
                                    .margin(egui::Margin::symmetric(10.0, 8.0))
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(19),
                            );
                        });
                });

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ghost_button(ui, &pal, if ind { "Muat ulang" } else { "Revert" }).clicked() {
                    revert = true;
                }
                if ghost_button(ui, &pal, if ind { "Reset default" } else { "Regenerate" })
                    .clicked()
                {
                    regen = true;
                }
                if ghost_button(ui, &pal, if ind { "Buka eksternal" } else { "Open external" })
                    .clicked()
                {
                    open_ext = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_button(
                        ui,
                        &pal,
                        if ind { "Simpan & Reload" } else { "Save & Reload" },
                        136.0,
                    )
                    .clicked()
                    {
                        save = true;
                    }
                    if ghost_button(ui, &pal, if ind { "Tutup" } else { "Close" }).clicked() {
                        close = true;
                    }
                });
            });
        });

        if save {
            match std::fs::write(&self.site_cfg_path, &self.site_cfg_draft) {
                Ok(()) => {
                    self.reload_nginx_if_running();
                    self.add_app_log(
                        LogLevel::Info,
                        &format!("Saved vhost config for {}", domain),
                    );
                    self.toast(&format!("Saved config for {} & reloaded Nginx", domain));
                    self.site_cfg_modal = false;
                }
                Err(e) => {
                    self.toast(&format!("Failed saving config: {}", e));
                }
            }
        } else if revert {
            if let Ok(text) = std::fs::read_to_string(&self.site_cfg_path) {
                self.site_cfg_draft = text;
                self.toast("Reverted to saved file");
            }
        } else if regen {
            if let Some(idx) = self.site_cfg_idx {
                if let Some(s) = self.sites.get(idx).cloned() {
                    if let Ok(path) = write_vhost(&s) {
                        self.site_cfg_path = path.clone();
                        self.site_cfg_draft = std::fs::read_to_string(&path).unwrap_or_default();
                        self.reload_nginx_if_running();
                        self.toast(&format!("Regenerated default config for {}", domain));
                    }
                }
            }
        } else if open_ext {
            if let Err(e) = crate::infra::os_open::open_file(&self.site_cfg_path) {
                self.toast(&format!("Could not open external editor: {}", e));
            }
        } else if close || !open {
            self.site_cfg_modal = false;
        }
    }
}
