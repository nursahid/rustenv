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

        let ind = self.setup_lang == 1;
        if self.sites.is_empty() {
            empty_state(
                ui,
                &pal,
                "No sites yet",
                "Add a site to generate a virtual host configuration for a folder.",
            );
        } else {
            let avail_w = ui.available_width().max(320.0);
            let min_table_w = 740.0_f32;
            let table_w = avail_w.max(min_table_w);
            let inner_pad = 24.0_f32;
            let col_gap = 8.0_f32;
            let w_on = 34.0_f32;
            let w_port = 52.0_f32;
            let w_srv = 64.0_f32;
            let w_ssl = 54.0_f32;
            let w_act = 236.0_f32;
            let fixed_sum = w_on + w_port + w_srv + w_ssl + w_act + col_gap * 6.0 + inner_pad;
            let flex = (table_w - fixed_sum).max(220.0);
            let w_domain = (flex * 0.44).max(130.0);
            let w_root = (flex - w_domain).max(90.0);
            let sites_snap = self.sites.clone();

            egui::ScrollArea::horizontal()
                .id_salt("sites_table_hscroll")
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    egui::Frame::none()
                        .fill(pal.card)
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .inner_margin(egui::Margin::ZERO)
                        .show(ui, |ui| {
                            ui.set_width(table_w);
                            ui.spacing_mut().item_spacing.y = 0.0;

                            // Table header bar
                            egui::Frame::none()
                                .fill(pal.card2)
                                .rounding(Rounding {
                                    nw: 10.0,
                                    ne: 10.0,
                                    sw: 0.0,
                                    se: 0.0,
                                })
                                .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                                .show(ui, |ui| {
                                    ui.set_width(table_w - inner_pad);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = col_gap;
                                        let hdr = |ui: &mut egui::Ui, w: f32, text: &str| {
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(w, 16.0),
                                                Layout::left_to_right(Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(text)
                                                            .size(10.0)
                                                            .color(pal.muted)
                                                            .strong(),
                                                    );
                                                },
                                            );
                                        };
                                        hdr(ui, w_on, "ON");
                                        hdr(ui, w_domain, "DOMAIN");
                                        hdr(ui, w_root, "ROOT DIRECTORY");
                                        hdr(ui, w_port, "PORT");
                                        hdr(ui, w_srv, "SERVER");
                                        hdr(ui, w_ssl, "SSL");
                                        hdr(ui, w_act, if ind { "AKSI" } else { "ACTIONS" });
                                    });
                                });

                            // Header divider
                            let (div_rect, _) =
                                ui.allocate_exact_size(Vec2::new(table_w, 1.0), Sense::hover());
                            ui.painter().rect_filled(div_rect, 0.0, pal.border);

                            // Table body rows
                            egui::ScrollArea::vertical()
                                .id_salt("sites_table_vscroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    for (i, s) in sites_snap.into_iter().enumerate() {
                                        let row_bg = if i % 2 == 1 {
                                            pal.card2.gamma_multiply(0.35)
                                        } else {
                                            pal.card
                                        };
                                        egui::Frame::none()
                                            .fill(row_bg)
                                            .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                                            .show(ui, |ui| {
                                                ui.set_width(table_w - inner_pad);
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = col_gap;
                                                    let row_h = 28.0_f32;

                                                    // ON
                                                    ui.allocate_ui_with_layout(
                                                        Vec2::new(w_on, row_h),
                                                        Layout::left_to_right(Align::Center),
                                                        |ui| {
                                                            let mut on = s.enabled;
                                                            if ui.checkbox(&mut on, "").changed() {
                                                                acts.push(Act::ToggleSite(i));
                                                            }
                                                        },
                                                    );

                                                    // DOMAIN + remark pill
                                                    ui.allocate_ui_with_layout(
                                                        Vec2::new(w_domain, row_h),
                                                        Layout::left_to_right(Align::Center),
                                                        |ui| {
                                                            ui.spacing_mut().item_spacing.x = 6.0;
                                                            let lbl = egui::Label::new(
                                                                RichText::new(s.domain.as_str())
                                                                    .size(14.0)
                                                                    .strong()
                                                                    .color(if s.enabled {
                                                                        pal.text
                                                                    } else {
                                                                        pal.muted
                                                                    }),
                                                            )
                                                            .truncate();
                                                            ui.add(lbl).on_hover_text(&s.domain);
                                                            if !s.remark.is_empty() {
                                                                pill(ui, &s.remark, pal.muted);
                                                            }
                                                        },
                                                    );

                                                    // ROOT DIRECTORY
                                                    ui.allocate_ui_with_layout(
                                                        Vec2::new(w_root, row_h),
                                                        Layout::left_to_right(Align::Center),
                                                        |ui| {
                                                            let lbl = egui::Label::new(
                                                                RichText::new(s.root.as_str())
                                                                    .size(12.8)
                                                                    .color(pal.muted),
                                                            )
                                                            .truncate();
                                                            ui.add(lbl).on_hover_text(&s.root);
                                                        },
                                                    );

                                                    // PORT
                                                    ui.allocate_ui_with_layout(
                                                        Vec2::new(w_port, row_h),
                                                        Layout::left_to_right(Align::Center),
                                                        |ui| {
                                                            ui.label(
                                                                RichText::new(s.port.to_string())
                                                                    .size(13.0)
                                                                    .color(pal.muted),
                                                            );
                                                        },
                                                    );

                                                    // SERVER
                                                    ui.allocate_ui_with_layout(
                                                        Vec2::new(w_srv, row_h),
                                                        Layout::left_to_right(Align::Center),
                                                        |ui| {
                                                            ui.label(
                                                                RichText::new(s.server.as_str())
                                                                    .size(13.0)
                                                                    .color(pal.muted),
                                                            );
                                                        },
                                                    );

                                                    // SSL
                                                    ui.allocate_ui_with_layout(
                                                        Vec2::new(w_ssl, row_h),
                                                        Layout::left_to_right(Align::Center),
                                                        |ui| {
                                                            ui.label(
                                                                RichText::new(if s.ssl {
                                                                    "https"
                                                                } else {
                                                                    "http"
                                                                })
                                                                .size(13.0)
                                                                .color(if s.ssl {
                                                                    pal.ok
                                                                } else {
                                                                    pal.muted
                                                                }),
                                                            );
                                                        },
                                                    );

                                                    // AKSI / ACTIONS
                                                    ui.allocate_ui_with_layout(
                                                        Vec2::new(w_act, row_h),
                                                        Layout::left_to_right(Align::Center),
                                                        |ui| {
                                                            ui.spacing_mut().item_spacing.x = 5.0;
                                                            if ghost_button(ui, &pal, "Config")
                                                                .clicked()
                                                            {
                                                                acts.push(Act::OpenSiteConfig(i));
                                                            }
                                                            if ghost_button(ui, &pal, "Edit")
                                                                .clicked()
                                                            {
                                                                self.site_edit = Some(i);
                                                                self.site_draft.domain =
                                                                    s.domain.clone();
                                                                self.site_draft.root =
                                                                    s.root.clone();
                                                                self.site_draft.port =
                                                                    s.port.to_string();
                                                                self.site_draft.server = if s
                                                                    .server
                                                                    .eq_ignore_ascii_case("apache")
                                                                {
                                                                    1
                                                                } else if s
                                                                    .server
                                                                    .eq_ignore_ascii_case("caddy")
                                                                {
                                                                    2
                                                                } else {
                                                                    0
                                                                };
                                                                self.site_draft.ssl = s.ssl;
                                                                self.site_draft.framework = 0;
                                                                self.site_modal = true;
                                                            }
                                                            if ghost_button(ui, &pal, "Open")
                                                                .clicked()
                                                            {
                                                                acts.push(Act::OpenSite(i));
                                                            }
                                                            if danger_button(ui, &pal, "Delete")
                                                                .clicked()
                                                            {
                                                                acts.push(Act::DelSite(i));
                                                            }
                                                        },
                                                    );
                                                });
                                            });

                                        // Row divider
                                        let (rdiv, _) = ui.allocate_exact_size(
                                            Vec2::new(table_w, 1.0),
                                            Sense::hover(),
                                        );
                                        ui.painter().rect_filled(
                                            rdiv,
                                            0.0,
                                            pal.border.gamma_multiply(0.55),
                                        );
                                    }
                                });
                        });
                });
        }
        for a in acts {
            self.apply(a);
        }
    }
}
