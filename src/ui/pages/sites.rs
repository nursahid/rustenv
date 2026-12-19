// Sites page + rustadmin.test card (DL-02, BL-05).

use crate::app::{Act, App, Page};
use crate::model::Pal;
use crate::theme;
use crate::ui::widgets::{empty_state, ghost_button, pill, primary_button};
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
            let min_table_w = 820.0_f32;
            let table_w = avail_w.max(min_table_w);
            let w_on = 46.0_f32;
            let w_port = 60.0_f32;
            let w_srv = 74.0_f32;
            let w_ssl = 62.0_f32;
            let w_act = 196.0_f32;
            let fixed_sum = w_on + w_port + w_srv + w_ssl + w_act;
            let flex = (table_w - fixed_sum).max(260.0);
            let w_domain = (flex * 0.44).max(160.0);
            let w_root = (flex - w_domain).max(100.0);

            let cols: [f32; 7] = [w_on, w_domain, w_root, w_port, w_srv, w_ssl, w_act];
            let mut col_x = [0.0_f32; 7];
            let mut acc = 0.0_f32;
            for c in 0..7 {
                col_x[c] = acc;
                acc += cols[c];
            }
            let headers = [
                "ON",
                "DOMAIN",
                "ROOT DIRECTORY",
                "PORT",
                "SERVER",
                "SSL",
                if ind { "AKSI" } else { "ACTIONS" },
            ];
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
                            ui.spacing_mut().item_spacing = Vec2::ZERO;

                            // <thead> row with exact column rects
                            let head_h = 36.0_f32;
                            let (head_rect, _) =
                                ui.allocate_exact_size(Vec2::new(table_w, head_h), Sense::hover());
                            ui.painter().rect_filled(
                                head_rect,
                                Rounding {
                                    nw: 10.0,
                                    ne: 10.0,
                                    sw: 0.0,
                                    se: 0.0,
                                },
                                pal.card2,
                            );
                            ui.painter().line_segment(
                                [
                                    egui::pos2(head_rect.min.x, head_rect.max.y),
                                    egui::pos2(head_rect.max.x, head_rect.max.y),
                                ],
                                Stroke::new(1.0_f32, pal.border),
                            );
                            for c in 0..7 {
                                if c > 0 {
                                    let vx = head_rect.min.x + col_x[c];
                                    ui.painter().line_segment(
                                        [
                                            egui::pos2(vx, head_rect.min.y),
                                            egui::pos2(vx, head_rect.max.y),
                                        ],
                                        Stroke::new(1.0_f32, pal.border.gamma_multiply(0.45)),
                                    );
                                }
                                let cell_rect = egui::Rect::from_min_size(
                                    egui::pos2(head_rect.min.x + col_x[c], head_rect.min.y),
                                    Vec2::new(cols[c], head_h),
                                )
                                .shrink2(Vec2::new(10.0, 0.0));
                                let mut cell = ui.new_child(
                                    egui::UiBuilder::new()
                                        .max_rect(cell_rect)
                                        .layout(Layout::left_to_right(Align::Center)),
                                );
                                cell.set_clip_rect(cell_rect);
                                cell.label(
                                    RichText::new(headers[c])
                                        .size(10.5)
                                        .color(pal.muted)
                                        .strong(),
                                );
                            }

                            // <tbody> rows inside vertical scroll
                            egui::ScrollArea::vertical()
                                .id_salt("sites_table_vscroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                                    let row_h = 44.0_f32;
                                    for (i, s) in sites_snap.into_iter().enumerate() {
                                        let (row_rect, row_resp) = ui.allocate_exact_size(
                                            Vec2::new(table_w, row_h),
                                            Sense::hover(),
                                        );
                                        let bg = if row_resp.hovered() {
                                            pal.card2.gamma_multiply(0.65)
                                        } else if i % 2 == 1 {
                                            pal.card2.gamma_multiply(0.28)
                                        } else {
                                            pal.card
                                        };
                                        ui.painter().rect_filled(row_rect, 0.0, bg);
                                        ui.painter().line_segment(
                                            [
                                                egui::pos2(row_rect.min.x, row_rect.max.y),
                                                egui::pos2(row_rect.max.x, row_rect.max.y),
                                            ],
                                            Stroke::new(1.0_f32, pal.border.gamma_multiply(0.55)),
                                        );

                                        for &cx in col_x.iter().skip(1) {
                                            let vx = row_rect.min.x + cx;
                                            ui.painter().line_segment(
                                                [
                                                    egui::pos2(vx, row_rect.min.y),
                                                    egui::pos2(vx, row_rect.max.y),
                                                ],
                                                Stroke::new(
                                                    1.0_f32,
                                                    pal.border.gamma_multiply(0.30),
                                                ),
                                            );
                                        }

                                        let make_cell = |c: usize| {
                                            egui::Rect::from_min_size(
                                                egui::pos2(
                                                    row_rect.min.x + col_x[c],
                                                    row_rect.min.y,
                                                ),
                                                Vec2::new(cols[c], row_h),
                                            )
                                            .shrink2(Vec2::new(10.0, 0.0))
                                        };

                                        // Col 0: ON
                                        {
                                            let r = make_cell(0);
                                            let mut cell = ui.new_child(
                                                egui::UiBuilder::new()
                                                    .max_rect(r)
                                                    .layout(Layout::left_to_right(Align::Center)),
                                            );
                                            cell.set_clip_rect(r);
                                            let mut on = s.enabled;
                                            if cell.checkbox(&mut on, "").changed() {
                                                acts.push(Act::ToggleSite(i));
                                            }
                                        }

                                        // Col 1: DOMAIN + remark pill
                                        {
                                            let r = make_cell(1);
                                            let mut cell = ui.new_child(
                                                egui::UiBuilder::new()
                                                    .max_rect(r)
                                                    .layout(Layout::left_to_right(Align::Center)),
                                            );
                                            cell.set_clip_rect(r);
                                            cell.spacing_mut().item_spacing.x = 6.0;
                                            if !s.remark.is_empty() {
                                                pill(&mut cell, &s.remark, pal.muted);
                                            }
                                            cell.add(
                                                egui::Label::new(
                                                    RichText::new(s.domain.as_str())
                                                        .size(13.8)
                                                        .strong()
                                                        .color(if s.enabled {
                                                            pal.text
                                                        } else {
                                                            pal.muted
                                                        }),
                                                )
                                                .truncate(),
                                            )
                                            .on_hover_text(&s.domain);
                                        }

                                        // Col 2: ROOT DIRECTORY
                                        {
                                            let r = make_cell(2);
                                            let mut cell = ui.new_child(
                                                egui::UiBuilder::new()
                                                    .max_rect(r)
                                                    .layout(Layout::left_to_right(Align::Center)),
                                            );
                                            cell.set_clip_rect(r);
                                            cell.add(
                                                egui::Label::new(
                                                    RichText::new(s.root.as_str())
                                                        .size(12.6)
                                                        .color(pal.muted),
                                                )
                                                .truncate(),
                                            )
                                            .on_hover_text(&s.root);
                                        }

                                        // Col 3: PORT
                                        {
                                            let r = make_cell(3);
                                            let mut cell = ui.new_child(
                                                egui::UiBuilder::new()
                                                    .max_rect(r)
                                                    .layout(Layout::left_to_right(Align::Center)),
                                            );
                                            cell.set_clip_rect(r);
                                            cell.label(
                                                RichText::new(s.port.to_string())
                                                    .size(13.0)
                                                    .color(pal.muted),
                                            );
                                        }

                                        // Col 4: SERVER
                                        {
                                            let r = make_cell(4);
                                            let mut cell = ui.new_child(
                                                egui::UiBuilder::new()
                                                    .max_rect(r)
                                                    .layout(Layout::left_to_right(Align::Center)),
                                            );
                                            cell.set_clip_rect(r);
                                            cell.label(
                                                RichText::new(s.server.as_str())
                                                    .size(13.0)
                                                    .color(pal.muted),
                                            );
                                        }

                                        // Col 5: SSL
                                        {
                                            let r = make_cell(5);
                                            let mut cell = ui.new_child(
                                                egui::UiBuilder::new()
                                                    .max_rect(r)
                                                    .layout(Layout::left_to_right(Align::Center)),
                                            );
                                            cell.set_clip_rect(r);
                                            cell.label(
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
                                        }

                                        // Col 6: AKSI / ACTIONS (5 FontAwesome icon buttons)
                                        {
                                            let r = make_cell(6);
                                            let mut cell = ui.new_child(
                                                egui::UiBuilder::new()
                                                    .max_rect(r)
                                                    .layout(Layout::left_to_right(Align::Center)),
                                            );
                                            cell.set_clip_rect(r);
                                            cell.spacing_mut().item_spacing.x = 5.0;
                                            cell.spacing_mut().button_padding =
                                                Vec2::new(4.0, 3.0);
                                            let fa_icon_btn = |ui: &mut egui::Ui,
                                                               glyph: &str,
                                                               color: egui::Color32,
                                                               border: egui::Color32,
                                                               fill: egui::Color32,
                                                               tip: &str| {
                                                ui.add(
                                                    egui::Button::new(
                                                        RichText::new(glyph)
                                                            .font(FontId::new(
                                                                12.0,
                                                                egui::FontFamily::Name(
                                                                    "fa-solid".into(),
                                                                ),
                                                            ))
                                                            .color(color),
                                                    )
                                                    .fill(fill)
                                                    .stroke(Stroke::new(1.0_f32, border))
                                                    .rounding(Rounding::same(6.0))
                                                    .min_size(Vec2::new(28.0, 26.0)),
                                                )
                                                .on_hover_text(tip)
                                            };
                                            if fa_icon_btn(
                                                &mut cell,
                                                "\u{f013}",
                                                pal.text,
                                                pal.border,
                                                pal.card2,
                                                if ind {
                                                    "Editor konfigurasi vhost internal"
                                                } else {
                                                    "Internal vhost config editor"
                                                },
                                            )
                                            .clicked()
                                            {
                                                acts.push(Act::OpenSiteConfig(i));
                                            }
                                            if self.auto_cfg_busy == Some(i) {
                                                cell.spinner();
                                            } else if fa_icon_btn(
                                                &mut cell,
                                                "\u{f0d0}",
                                                pal.warn,
                                                pal.warn.gamma_multiply(0.55),
                                                pal.warn.gamma_multiply(0.14),
                                                if ind {
                                                    "Auto Config (deteksi PHP/Node/Rust/Python + bantuan AI llama.cpp)"
                                                } else {
                                                    "Auto Config (detect PHP/Node/Rust/Python + llama.cpp AI)"
                                                },
                                            )
                                            .clicked()
                                            {
                                                acts.push(Act::AutoConfigSite(i));
                                            }
                                            if fa_icon_btn(
                                                &mut cell,
                                                "\u{f044}",
                                                pal.text,
                                                pal.border,
                                                pal.card2,
                                                if ind { "Edit situs" } else { "Edit site" },
                                            )
                                            .clicked()
                                            {
                                                self.site_edit = Some(i);
                                                self.site_draft.domain = s.domain.clone();
                                                self.site_draft.root = s.root.clone();
                                                self.site_draft.port = s.port.to_string();
                                                self.site_draft.server =
                                                    if s.server.eq_ignore_ascii_case("apache") {
                                                        1
                                                    } else if s.server.eq_ignore_ascii_case("caddy")
                                                    {
                                                        2
                                                    } else {
                                                        0
                                                    };
                                                self.site_draft.ssl = s.ssl;
                                                self.site_draft.framework = 0;
                                                self.site_modal = true;
                                            }
                                            if fa_icon_btn(
                                                &mut cell,
                                                "\u{f35d}",
                                                pal.accent,
                                                pal.accent.gamma_multiply(0.5),
                                                pal.accent.gamma_multiply(0.12),
                                                if ind {
                                                    "Buka di browser"
                                                } else {
                                                    "Open in browser"
                                                },
                                            )
                                            .clicked()
                                            {
                                                acts.push(Act::OpenSite(i));
                                            }
                                            if fa_icon_btn(
                                                &mut cell,
                                                "\u{f1f8}",
                                                pal.danger,
                                                pal.danger.gamma_multiply(0.60),
                                                pal.danger.gamma_multiply(0.16),
                                                if ind { "Hapus situs" } else { "Delete site" },
                                            )
                                            .clicked()
                                            {
                                                acts.push(Act::DelSite(i));
                                            }
                                        }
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
