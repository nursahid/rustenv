// Sites page + rustadmin.test card (DL-02, BL-05).

use crate::app::{Act, App, Page};
use crate::model::Pal;
use crate::theme;
use crate::ui::widgets::{danger_button, empty_state, ghost_button, pill, primary_button};
use eframe::egui::{self, Align, Align2, FontId, Layout, RichText, Rounding, Sense, Stroke, Vec2};

impl App {
    pub fn rustadmin_card(&mut self, ui: &mut egui::Ui, pal: &Pal) {
        let mut open_rustminer = false;
        let mut open_console = false;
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
            .stroke(Stroke::new(1.0_f32, pal.border))
            .inner_margin(egui::Margin::symmetric(14.0, 11.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                    ui.painter()
                        .rect_filled(rect, Rounding::same(9.0), pal.card2);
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
                            RichText::new("Rustminer - Database Management")
                                .size(16.5)
                                .strong()
                                .color(pal.text),
                        );
                        ui.label(
                            RichText::new(
                                "Native database manager · SQLite, MySQL, MariaDB and PostgreSQL · opens in a new window",
                            )
                            .size(12.6)
                            .color(pal.muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary_button(ui, pal, "Open", 92.0).clicked() {
                            open_rustminer = true;
                        }
                        if ghost_button(ui, pal, "Console").clicked() {
                            open_console = true;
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

        if open_rustminer {
            match self.rustminer.launch() {
                Ok(()) => self.toast("Rustminer opened in a new window"),
                Err(e) => self.toast(&e),
            }
        } else if open_console {
            self.admin_provider = 0;
            self.page = Page::RustAdmin;
        }
    }

    pub fn page_sites(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let mut acts: Vec<Act> = Vec::new();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Sites")
                        .size(theme::TEXT_2XL)
                        .strong()
                        .color(pal.text),
                );
                ui.label(
                    RichText::new(
                        "A site is a domain, a root folder and a web server. Adding one writes its vhost file (edit your OS hosts file as administrator if needed).",
                    )
                    .size(13.5)
                    .color(pal.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary_button(ui, &pal, "Add site", 90.0).clicked() {
                    self.site_edit = None;
                    self.site_draft.domain.clear();
                    self.site_draft.root =
                        format!("{}/", self.setup_root.trim_end_matches(['/', '\\']));
                    self.site_draft.port = "80".to_string();
                    self.site_draft.server = 0;
                    self.site_draft.ssl = false;
                    self.site_draft.framework = 0;
                    self.site_modal = true;
                }
                if ghost_button(ui, &pal, "Sync hosts")
                    .on_hover_text(
                        "Write enabled site domains (127.0.0.1) to Windows hosts file (prompts for Admin)",
                    )
                    .clicked()
                {
                    acts.push(Act::SyncHosts);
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
                "Add a site to generate a virtual host configuration for a folder.",
            );
        } else {
            egui::Frame::none()
                .fill(pal.card)
                .rounding(Rounding::same(9.0))
                .stroke(Stroke::new(1.0_f32, pal.border))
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

            for (i, s) in self.sites.clone().into_iter().enumerate() {
                egui::Frame::none()
                    .fill(pal.card)
                    .rounding(Rounding::same(8.0))
                    .stroke(Stroke::new(1.0_f32, pal.border))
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
                            if !s.remark.is_empty() {
                                pill(ui, &s.remark, pal.muted);
                            }
                            ui.add_space(14.0);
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
                                    acts.push(Act::OpenSite(i));
                                }
                                if ghost_button(ui, &pal, "Edit").clicked() {
                                    self.site_edit = Some(i);
                                    self.site_draft.domain = s.domain.clone();
                                    self.site_draft.root = s.root.clone();
                                    self.site_draft.port = s.port.to_string();
                                    self.site_draft.server = if s.server.eq_ignore_ascii_case("apache") {
                                        1
                                    } else if s.server.eq_ignore_ascii_case("caddy") {
                                        2
                                    } else {
                                        0
                                    };
                                    self.site_draft.ssl = s.ssl;
                                    self.site_draft.framework = 0;
                                    self.site_modal = true;
                                }
                                if ghost_button(ui, &pal, "Config").clicked() {
                                    acts.push(Act::OpenSiteConfig(i));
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
}
