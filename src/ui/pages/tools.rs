// Tools page: real system actions (DL-03), binary audit, and 7 text workbench helpers.

use crate::app::{Act, App, Page};
use crate::bins;
use crate::icons;
use crate::infra::installer;
use crate::theme;
use crate::ui::widgets::{
    card_body, ghost_button_sized, helper_accent, mini_button, mode_chip, primary_button, tag,
    CardBodyArgs,
};
use crate::workbench;
use eframe::egui::{self, RichText, Rounding, Sense, Stroke, Vec2};

impl App {
    pub fn page_tools(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let mut acts: Vec<Act> = Vec::new();
        ui.vertical(|ui| {
            ui.label(
                RichText::new("Tools")
                    .size(theme::TEXT_2XL)
                    .strong()
                    .color(pal.text),
            );
            ui.label(
                RichText::new("System folders, binary status, and offline developer helpers.")
                    .size(14.0)
                    .color(pal.muted),
            );
        });
        ui.add_space(12.0);

        let tiles: [(&str, &str, &str, icons::Kind, &str); 7] = [
            (
                "Hosts folder",
                "Open the OS hosts folder so you can edit domain mappings as administrator.",
                "Reveal",
                icons::Kind::Globe,
                "SYSTEM",
            ),
            (
                "Data folder",
                "Open RustEnv's data folder holding configs, logs, vhosts and service bins.",
                "Reveal",
                icons::Kind::Folder,
                "SYSTEM",
            ),
            (
                "Log viewer",
                "One timeline of everything the panel and its services did.",
                "Open",
                icons::Kind::Stack,
                "LOGS",
            ),
            (
                "Settings backup",
                "Copy settings.ini to settings.ini.bak beside it before making risky changes.",
                "Back up",
                icons::Kind::Bucket,
                "BACKUP",
            ),
            (
                "Certificates folder",
                "Open binary/certs where you can store local TLS certificates for HTTPS sites.",
                "Reveal",
                icons::Kind::Grid,
                "CERTS",
            ),
            (
                "Port checker",
                "See which loopback ports are listening right now.",
                "Scan",
                icons::Kind::Link,
                "PORTS",
            ),
            (
                "Panel preview",
                "Serve the embedded preview page and brand icons on loopback only.",
                "Serve",
                icons::Kind::Code,
                "PREVIEW",
            ),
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

        let mut tool = self.tools_tool.min(workbench::LIST.len() - 1);
        let mut mode = self.tools_mode.min(workbench::LIST[tool].modes.len() - 1);
        let mut input = std::mem::take(&mut self.tools_input);
        let mut output = std::mem::take(&mut self.tools_output);
        let mut run_now = false;

        if self.now - self.bins_cached_at >= 2.0 || self.bin_states.len() != self.services.len() {
            self.bin_states = bins::scan(&self.services);
            self.bins_cached_at = self.now;
        }
        let bin_chips: Vec<(usize, String, String, bins::State, bool)> = self
            .services
            .iter()
            .enumerate()
            .zip(self.bin_states.iter().copied())
            .map(|((idx, s), st)| {
                (
                    idx,
                    s.id.clone(),
                    s.name.clone(),
                    st,
                    self.installing.contains(&s.id),
                )
            })
            .collect();
        let (ready, launcher_only, missing, _pages) = bins::tally(&self.bin_states);

        egui::ScrollArea::both()
            .id_salt("tools_page")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (row_idx, chunk) in tiles.chunks(cols).enumerate() {
                    ui.horizontal_top(|ui| {
                        for (col_idx, &(title, body, action, kind, badge)) in chunk.iter().enumerate() {
                            let idx = row_idx * cols + col_idx;
                            egui::Frame::none()
                                .fill(pal.card)
                                .rounding(Rounding::same(10.0))
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .inner_margin(egui::Margin::symmetric(13.0, 11.0))
                                .show(ui, |ui| {
                                    if card_body(
                                        ui,
                                        CardBodyArgs {
                                            pal: &pal,
                                            w: w - 26.0,
                                            kind,
                                            accent: pal.accent,
                                            badge,
                                            title,
                                            body,
                                            action,
                                        },
                                    ) {
                                        match idx {
                                            0 => acts.push(Act::RevealHosts),
                                            1 => acts.push(Act::RevealDataDir),
                                            2 => acts.push(Act::Go(Page::AppLog)),
                                            3 => acts.push(Act::BackupConfig),
                                            4 => acts.push(Act::RevealCertsDir),
                                            5 => acts.push(Act::Go(Page::Ports)),
                                            _ => acts.push(Act::ServePage),
                                        }
                                    }
                                });
                            ui.add_space(gap);
                        }
                    });
                    ui.add_space(8.0);
                }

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
                    RichText::new(format!(
                        "Binaries folder: {} — click any missing service below to install its package automatically.",
                        self.setup_bins_dir
                    ))
                    .size(12.9)
                    .color(pal.muted),
                );
                ui.add_space(7.0);
                ui.horizontal_wrapped(|ui| {
                    for (idx, id, name, st, busy) in &bin_chips {
                        if *busy {
                            tag(ui, &format!("{} · installing…", name), pal.accent);
                        } else if matches!(st, bins::State::Missing | bins::State::Launcher)
                            && installer::source_for(id).is_some()
                        {
                            let col = if *st == bins::State::Launcher {
                                pal.warn
                            } else {
                                pal.danger
                            };
                            let btn = egui::Button::new(
                                RichText::new(format!("+ {} · install", name))
                                    .size(11.0)
                                    .strong()
                                    .color(col),
                            )
                            .fill(col.gamma_multiply(0.14))
                            .stroke(Stroke::new(1.0_f32, col.gamma_multiply(0.45)))
                            .rounding(Rounding::same(7.0));
                            let tip = format!(
                                "Install {} ({})",
                                name,
                                installer::source_label(id)
                            );
                            if ui.add(btn).on_hover_text(tip).clicked() {
                                acts.push(Act::InstallBinary(*idx));
                            }
                        } else {
                            let col = match st {
                                bins::State::Ready => pal.ok,
                                bins::State::Launcher => pal.warn,
                                bins::State::Missing => pal.danger,
                                bins::State::Page => pal.muted,
                            };
                            tag(ui, &format!("{} · {}", name, st.word()), col);
                        }
                        ui.add_space(4.0);
                    }
                });
                ui.add_space(8.0);
                if ghost_button_sized(ui, &pal, "Prepare every bin folder", 220.0).clicked() {
                    acts.push(Act::PrepareBins);
                }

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

                for (row_idx, chunk) in workbench::LIST.chunks(cols).enumerate() {
                    ui.horizontal_top(|ui| {
                        for (col_idx, t) in chunk.iter().enumerate() {
                            let idx = row_idx * cols + col_idx;
                            let accent = helper_accent(&pal, idx);
                            if card_body(
                                ui,
                                CardBodyArgs {
                                    pal: &pal,
                                    w: w - 26.0,
                                    kind: helper_icons[idx],
                                    accent,
                                    badge: t.badge,
                                    title: t.name,
                                    body: t.what,
                                    action: if tool == idx { "Selected" } else { "Use it" },
                                },
                            ) {
                                tool = idx;
                                mode = 0;
                                output.clear();
                            }
                            ui.add_space(gap);
                        }
                    });
                    ui.add_space(8.0);
                }

                let current = &workbench::LIST[tool];
                let accent = helper_accent(&pal, tool);
                egui::Frame::none()
                    .fill(pal.card)
                    .rounding(Rounding::same(12.0))
                    .stroke(Stroke::new(1.0_f32, accent.gamma_multiply(0.55)))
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
                                .margin(egui::Margin::symmetric(10.0, 8.0))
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
                                        RichText::new(
                                            "Nothing yet: paste something above and press Run.",
                                        )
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
}
