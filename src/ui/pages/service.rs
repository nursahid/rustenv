// Per-service detail page: Service, Version, Models, Config, Log.

use crate::app::{Act, App, Page};
use crate::bins;
use crate::infra::{env_path, installer};
use crate::model::SvcState;
use crate::theme;
use crate::ui::widgets::{
    danger_button, ghost_button, kv, pill, primary_button, state_color, tab_button,
};
use eframe::egui::{self, Align, Color32, Layout, RichText, Rounding, Sense, Stroke, Vec2};

impl App {
    pub fn page_service(&mut self, ui: &mut egui::Ui, idx: usize) {
        if idx >= self.services.len() {
            self.page = Page::Console;
            return;
        }
        let pal = self.pal;
        let s = self.services[idx].clone();
        let tab = self.svc_tab;
        let bin_state = self.cached_bin_state(idx);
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
            crate::icons::paint_service(ui.painter(), rect.shrink(9.0), &s.id, s.group, s.accent);
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(s.name.as_str())
                            .size(theme::TEXT_2XL)
                            .strong()
                            .color(pal.text),
                    );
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
                if let Some(url) = s.gui_url() {
                    let ready = bin_state == bins::State::Ready;
                    let live = ready && s.state == SvcState::Running;
                    let ind = self.setup_lang == 1;
                    let label = if !ready {
                        if ind { "Pasang dulu" } else { "Install first" }
                    } else if live {
                        if ind { "Buka GUI" } else { "Open web UI" }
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
                            .stroke(Stroke::new(1.0_f32, edge))
                            .rounding(Rounding::same(8.0));
                    let tip = if !ready {
                        format!(
                            "No {} program in {} yet — opens the install step",
                            s.name,
                            bins::folder(&s).display()
                        )
                    } else if live {
                        format!("{} (the port is checked before a browser opens)", url)
                    } else {
                        format!("Starts {}, then opens {} once the port answers", s.name, url)
                    };
                    if ui.add(btn).on_hover_text(tip).clicked() {
                        acts.push(Act::OpenGui(idx));
                    }
                    ui.add_space(2.0);
                }
                // "Set to ENV" button: adds/removes this service's bin folder in User PATH.
                if bin_state == bins::State::Ready {
                    let bin_dir = bins::folder(&s);
                    let in_env = env_path::contains_dir(&self.user_env_paths, &bin_dir);
                    if in_env {
                        let btn = egui::Button::new(
                            RichText::new("In ENV").size(theme::TEXT_SM).color(pal.ok),
                        )
                        .fill(pal.ok.gamma_multiply(0.14))
                        .stroke(Stroke::new(1.0_f32, pal.ok.gamma_multiply(0.55)))
                        .rounding(Rounding::same(8.0));
                        let tip = format!(
                            "{} is in your User PATH — click to remove",
                            bin_dir.display()
                        );
                        if ui.add(btn).on_hover_text(tip).clicked() {
                            acts.push(Act::UnsetEnv(idx));
                        }
                    } else {
                        let tip = format!("Add {} to your User PATH", bin_dir.display());
                        if ghost_button(ui, &pal, "Set to ENV")
                            .on_hover_text(tip)
                            .clicked()
                        {
                            acts.push(Act::SetEnv(idx));
                        }
                    }
                    ui.add_space(2.0);
                }
                let is_installing = self.installing.contains(&s.id);
                if is_installing {
                    ui.spinner();
                    let label = self
                        .install_status
                        .get(&s.id)
                        .map(|(m, _)| m.as_str())
                        .unwrap_or("Installing…");
                    ui.label(RichText::new(label).size(12.6).color(pal.warn));
                } else if bin_state != bins::State::Ready {
                    let tip = format!(
                        "Install {} into {} ({})",
                        s.name,
                        bins::folder(&s).display(),
                        installer::source_label(&s.id)
                    );
                    if primary_button(ui, &pal, "Install", 84.0)
                        .on_hover_text(tip)
                        .clicked()
                    {
                        acts.push(Act::InstallBinary(idx));
                    }
                } else {
                    let ind = self.setup_lang == 1;
                    let can_uninstall = s.state == SvcState::Stopped;
                    let uninst_btn = egui::Button::new(
                        RichText::new("Uninstall").size(theme::TEXT_SM).color(
                            if can_uninstall {
                                pal.danger
                            } else {
                                pal.muted
                            },
                        ),
                    )
                    .fill(if can_uninstall {
                        pal.danger.gamma_multiply(0.10)
                    } else {
                        Color32::TRANSPARENT
                    })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if can_uninstall {
                            pal.danger.gamma_multiply(0.55)
                        } else {
                            pal.border
                        },
                    ))
                    .rounding(Rounding::same(8.0));
                    let uninst_tip = if can_uninstall {
                        if ind {
                            "Hapus binary & dependensi layanan ini (konfigurasi sistem bawaan tetap disimpan)"
                        } else {
                            "Remove this service's binaries & dependencies (preserves default system config)"
                        }
                    } else if ind {
                        "Matikan layanan terlebih dahulu sebelum Uninstall"
                    } else {
                        "Stop the service first before uninstalling"
                    };
                    if ui
                        .add_enabled(can_uninstall, uninst_btn)
                        .on_hover_text(uninst_tip)
                        .on_disabled_hover_text(uninst_tip)
                        .clicked()
                    {
                        acts.push(Act::UninstallBinary(idx));
                    }
                    ui.add_space(2.0);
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
                }
            });
        });
        ui.add_space(10.0);

        if let Some((status_msg, pct)) = self.install_status.get(&s.id).cloned() {
            egui::Frame::none()
                .fill(pal.card)
                .rounding(Rounding::same(8.0))
                .stroke(Stroke::new(1.0_f32, pal.warn))
                .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(&status_msg).size(12.6).color(pal.warn));
                    });
                    ui.add_space(4.0);
                    ui.add(
                        egui::ProgressBar::new(pct.unwrap_or(0.35).clamp(0.04, 1.0))
                            .desired_height(6.0)
                            .animate(true)
                            .fill(pal.warn),
                    );
                });
            ui.add_space(8.0);
        }

        let mut want_tab: Option<usize> = None;
        ui.horizontal(|ui| {
            let mut tabs: Vec<(&str, usize)> = Vec::new();
            if s.id == "flutter" {
                tabs.push(("General", 5));
            }
            tabs.push(("Service", 0));
            tabs.push(("Version", 1));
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

        let effective_tab = if s.id == "flutter" && tab == 5 {
            5
        } else if s.id != "flutter" && tab == 5 {
            0
        } else {
            tab
        };

        match effective_tab {
            5 => {
                self.tab_flutter_general(ui, &s);
            }
            0 => {
                egui::Frame::none()
                    .fill(pal.card)
                    .rounding(Rounding::same(10.0))
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .inner_margin(egui::Margin::same(14.0))
                    .show(ui, |ui| {
                        egui::Grid::new("svc_info")
                            .num_columns(2)
                            .spacing([26.0, 9.0])
                            .show(ui, |ui| {
                                kv(ui, &pal, "Version", s.version());
                                kv(ui, &pal, "Port", &s.port_label());
                                ui.end_row();
                                // LB-08: Show all four states accurately.
                                kv(ui, &pal, "Status", &s.state.label().to_lowercase());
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
                                kv(ui, &pal, "Binary status", bin_state.word());
                                ui.end_row();
                                kv(ui, &pal, "Config file", &s.cfg_path);
                                ui.end_row();
                                kv(ui, &pal, "Log file", &s.log_path);
                                ui.end_row();
                            });

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(8.0);

                        let resolved_bin = bins::program_path(&s).display().to_string();
                        if self.svc_bin_for.as_deref() != Some(s.id.as_str()) {
                            self.svc_bin_draft = resolved_bin.clone();
                            self.svc_bin_for = Some(s.id.clone());
                        }
                        let has_custom = bins::custom_path(&s.id).is_some();
                        let mut save_bin = false;
                        let mut reset_bin = false;
                        let mut browse_bin = false;

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Binary")
                                    .size(13.1)
                                    .color(pal.muted),
                            );
                            if has_custom {
                                pill(ui, "custom", pal.accent);
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let reserve = if has_custom { 248.0 } else { 184.0 };
                            let input_w = (ui.available_width() - reserve).max(200.0);
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.svc_bin_draft)
                                    .margin(egui::Margin::symmetric(10.0, 6.0))
                                    .desired_width(input_w),
                            );
                            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                save_bin = true;
                            }
                            if ghost_button(ui, &pal, "Browse…").clicked() {
                                browse_bin = true;
                            }
                            if primary_button(ui, &pal, "Save", 68.0).clicked() {
                                save_bin = true;
                            }
                            if has_custom && ghost_button(ui, &pal, "Reset").clicked() {
                                reset_bin = true;
                            }
                        });

                        if browse_bin {
                            let svc_id = s.id.clone();
                            let init = self.svc_bin_draft.trim().to_string();
                            let title = format!("Select binary for {}", s.name);
                            let (tx, rx) = std::sync::mpsc::channel();
                            self.svc_bin_browse_rx = Some(rx);
                            std::thread::spawn(move || {
                                let picked = crate::infra::os_open::browse_file_native(&init, &title);
                                let _ = tx.send((svc_id, picked));
                            });
                        }
                        if save_bin {
                            let trimmed = self.svc_bin_draft.trim().to_string();
                            if trimmed.is_empty() {
                                bins::set_custom_path(&s.id, None);
                                self.svc_bin_draft = bins::program_path(&s).display().to_string();
                                self.toast(&format!("{} binary reset to default", s.name));
                            } else {
                                bins::set_custom_path(&s.id, Some(std::path::PathBuf::from(&trimmed)));
                                self.toast(&format!("{} binary path saved", s.name));
                            }
                            self.bin_states = bins::scan(&self.services);
                            self.bins_cached_at = self.now;
                            self.save_settings();
                        }
                        if reset_bin {
                            bins::set_custom_path(&s.id, None);
                            self.svc_bin_draft = bins::program_path(&s).display().to_string();
                            self.bin_states = bins::scan(&self.services);
                            self.bins_cached_at = self.now;
                            self.save_settings();
                            self.toast(&format!("{} binary reset to default", s.name));
                        }
                    });
                ui.add_space(14.0);
                ui.label(RichText::new("About").size(15.5).strong().color(pal.text));
                ui.add_space(3.0);
                ui.label(RichText::new(s.desc.as_str()).size(14.0).color(pal.muted));
            }
            1 => {
                ui.label(
                    RichText::new("Version library")
                        .size(15.5)
                        .strong()
                        .color(pal.text),
                );
                ui.label(
                    RichText::new(format!(
                        "Packages install into {} ({}) and are registered automatically in the binary list.",
                        bins::folder(&s).display(),
                        installer::source_label(&s.id)
                    ))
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
                                    1.0_f32,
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
                                            pill(ui, "marked", pal.ok);
                                        } else {
                                            pill(ui, "not marked", pal.muted);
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
                                                    ui, &pal, "Install", 74.0,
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
                                .margin(egui::Margin::symmetric(10.0, 8.0))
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
                        RichText::new("Save writes directly to the configuration file above.")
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
                    .stroke(Stroke::new(1.0_f32, pal.border))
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
                                    // LB-17: case-insensitive error highlight.
                                    let low = line.to_ascii_lowercase();
                                    let color = if low.contains("error") {
                                        pal.danger
                                    } else if low.contains("warn") {
                                        pal.warn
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
                let active_dir = if s.id == "ollama" {
                    self.models_ollama.clone()
                } else {
                    self.models_llamacpp.clone()
                };
                if self.model_dir_for != Some(idx) {
                    self.model_dir_draft = active_dir.clone();
                    self.model_dir_for = Some(idx);
                }

                // Move Models Folder card (Browse + Save & Move -> updates .conf & all AI paths).
                egui::Frame::none()
                    .fill(pal.card)
                    .rounding(Rounding::same(9.0))
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Pindahkan Folder Model")
                                    .size(13.8)
                                    .strong()
                                    .color(pal.text),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(
                                    "Model terunduh akan dipindahkan otomatis & ditulis ke .conf (tab Config).",
                                )
                                .size(12.2)
                                .color(pal.muted),
                            );
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let input_w = (ui.available_width() - 250.0).max(180.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.model_dir_draft)
                                    .hint_text(&active_dir)
                                    .margin(egui::Margin::symmetric(10.0, 5.0))
                                    .desired_width(input_w),
                            );
                            if ghost_button(ui, &pal, "Browse").clicked() {
                                let init = if self.model_dir_draft.trim().is_empty() {
                                    active_dir.clone()
                                } else {
                                    self.model_dir_draft.clone()
                                };
                                if let Some(picked) =
                                    crate::infra::os_open::browse_folder_native(&init)
                                {
                                    self.model_dir_draft = picked;
                                }
                            }
                            if primary_button(ui, &pal, "Simpan & Pindahkan", 156.0).clicked() {
                                acts.push(Act::MoveModelsDir(idx, self.model_dir_draft.clone()));
                            }
                        });
                    });
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Model library")
                                .size(14.5)
                                .strong()
                                .color(pal.text),
                        );
                        let sub = if s.id == "llamacpp" {
                            format!(
                                "Otomatis mendeteksi file .gguf di {}. Klik Mark untuk memverifikasi atau mengunduh otomatis.",
                                active_dir
                            )
                        } else {
                            format!(
                                "Otomatis mendeteksi model di {}. Klik Mark untuk memverifikasi atau menjalankan `ollama pull`.",
                                active_dir
                            )
                        };
                        ui.label(RichText::new(sub).size(12.4).color(pal.muted));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ghost_button(ui, &pal, "Scan Models").clicked() {
                            self.sync_models_from_disk();
                            self.toast("Folder models dipindai ulang");
                        }
                        ui.add_space(6.0);
                        let here = s.models.iter().filter(|m| m.installed).count();
                        pill(
                            ui,
                            &format!("{} of {} marked", here, s.models.len()),
                            pal.accent,
                        );
                    });
                });
                ui.add_space(6.0);

                let list_h = (ui.available_height() - 4.0).max(180.0);
                egui::ScrollArea::vertical()
                    .id_salt(("ai_models_scroll", idx))
                    .max_height(list_h)
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::AlwaysVisible,
                    )
                    .show(ui, |ui| {
                        let card_w = (ui.available_width() - 12.0).max(240.0);
                        for (mi, m) in s.models.iter().enumerate() {
                            egui::Frame::none()
                                .fill(pal.card)
                                .rounding(Rounding::same(9.0))
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                                .show(ui, |ui| {
                                    ui.set_width(card_w - 24.0);
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(m.name.as_str())
                                                        .size(13.8)
                                                        .strong()
                                                        .color(pal.text),
                                                );
                                                ui.add_space(4.0);
                                                pill(ui, m.quant.as_str(), pal.muted);
                                                ui.add_space(2.0);
                                                pill(ui, m.size.as_str(), pal.card2);
                                            });
                                            ui.label(
                                                RichText::new(m.note.as_str())
                                                    .size(12.2)
                                                    .color(pal.muted),
                                            );
                                        });
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if m.pulling {
                                                    ui.add(
                                                        egui::ProgressBar::new(m.progress)
                                                            .desired_width(105.0)
                                                            .text(format!("{}%", m.pct())),
                                                    );
                                                } else if m.installed {
                                                    if ghost_button(ui, &pal, "Remove").clicked() {
                                                        acts.push(Act::DelModel(idx, mi));
                                                    }
                                                    ui.add_space(2.0);
                                                    pill(ui, "marked", pal.ok);
                                                } else if primary_button(ui, &pal, "Mark", 82.0)
                                                    .clicked()
                                                {
                                                    acts.push(Act::PullModel(idx, mi));
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(5.0);
                        }
                    });
            }
            _ => {}
        }

        if let Some(t) = want_tab {
            self.svc_tab = t;
            if t == 2 && self.cfg_for != Some(idx) {
                self.cfg_draft = self.services[idx].config.clone();
                self.cfg_for = Some(idx);
            } else if t == 4 {
                self.model_dir_for = None;
                self.sync_models_from_disk();
            }
        }
        for a in acts {
            self.apply(a);
        }
    }
}
