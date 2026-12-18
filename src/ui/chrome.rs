// Top bar, sidebar, and toast overlay.

use crate::app::{Act, App, Page};
use crate::brand;
use crate::icons;
use crate::model::{Group, SvcLink, SvcState};
use crate::theme;
use crate::ui::widgets::{
    ghost_button, group_header, group_name, mini_button, nav_row, service_matches_filter,
    tab_button,
};
use eframe::egui::{self, Align, Layout, RichText, Rounding, Sense, Stroke, Vec2};

impl App {
    pub fn top_bar(&mut self, ctx: &egui::Context) {
        let pal = self.pal;
        egui::TopBottomPanel::top("top")
            .exact_height(theme::BAR_H)
            .frame(
                egui::Frame::none()
                    .fill(pal.panel)
                    .inner_margin(egui::Margin::symmetric(16.0, 0.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                    brand::mark(ui.painter(), rect, &pal);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("RustEnv")
                                .size(theme::TEXT_LG)
                                .strong()
                                .color(pal.text),
                        );
                        ui.label(
                            RichText::new("local dev environment")
                                .size(theme::TEXT_XS - 0.5)
                                .color(pal.muted),
                        );
                    });
                    ui.add_space(20.0);

                    let ind = self.setup_lang == 1;
                    let tabs: [(&str, &str, Page); 7] = [
                        ("Home", "Beranda", Page::Home),
                        ("Console", "Konsol", Page::Console),
                        ("Sites", "Situs", Page::Sites),
                        ("Ports", "Port", Page::Ports),
                        ("Cron", "Cron", Page::Cron),
                        ("Log", "Log", Page::AppLog),
                        ("Settings", "Setelan", Page::Setup),
                    ];
                    let mut go: Option<Page> = None;
                    for (en, id, page) in tabs {
                        let label = if ind { id } else { en };
                        let active = match (&self.page, &page) {
                            (Page::Service(_), Page::Console) => true,
                            (a, b) => a == b,
                        };
                        if tab_button(ui, &pal, label, active).clicked() {
                            go = Some(page);
                        }
                    }
                    if let Some(p) = go {
                        self.apply(Act::Go(p));
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let label = if self.light {
                            if ind { "Gelap" } else { "Dark" }
                        } else if ind {
                            "Terang"
                        } else {
                            "Light"
                        };
                        if ghost_button(ui, &pal, label).clicked() {
                            self.light = !self.light;
                            self.set_theme(ctx);
                        }
                        ui.add_space(8.0);
                        let mut f = self.filter.clone();
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut f)
                                .hint_text(if ind {
                                    "Cari layanan"
                                } else {
                                    "Search services"
                                })
                                .desired_width(150.0),
                        );
                        if resp.changed() {
                            self.filter = f;
                        }
                    });
                });
            });
    }

    pub fn sidebar(&mut self, ctx: &egui::Context) {
        let pal = self.pal;
        egui::SidePanel::left("side")
            .exact_width(theme::SIDEBAR_W)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(pal.panel)
                    .inner_margin(egui::Margin::symmetric(10.0, 10.0)),
            )
            .show(ctx, |ui| {
                let ind = self.setup_lang == 1;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if ind { "LAYANAN" } else { "SERVICES" })
                            .size(13.5)
                            .color(pal.muted)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if mini_button(ui, &pal, if ind { "henti" } else { "stop" }).clicked() {
                            self.apply(Act::StopAll);
                        }
                        if mini_button(ui, &pal, if ind { "mulai" } else { "start" }).clicked() {
                            self.apply(Act::StartAll);
                        }
                    });
                });
                ui.add_space(3.0);

                let filter = self.filter.to_lowercase();
                let page = self.page.clone();
                let mut acts: Vec<Act> = Vec::new();
                let list_h = (ui.available_height() - 124.0).max(120.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .max_height(list_h)
                    .show(ui, |ui| {
                        for (gi, &g) in Group::ALL.iter().enumerate() {
                            let count = self
                                .services
                                .iter()
                                .filter(|s| s.group == g && service_matches_filter(s, &filter))
                                .count();
                            if count == 0 && !filter.is_empty() {
                                continue;
                            }
                            let open = if !filter.is_empty() {
                                true
                            } else {
                                self.nav_open[gi]
                            };
                            if group_header(ui, &pal, group_name(g, ind), open, count).clicked() {
                                if open {
                                    self.nav_open[gi] = false;
                                } else {
                                    // Accordion auto-close: opening one group closes all others.
                                    self.nav_open = [false; 15];
                                    self.nav_open[gi] = true;
                                }
                                continue;
                            }
                            if !open {
                                continue;
                            }
                            for (i, s) in self.services.iter().enumerate() {
                                if s.group != g || !service_matches_filter(s, &filter) {
                                    continue;
                                }
                                let target = match s.link {
                                    SvcLink::Detail => Page::Service(i),
                                    SvcLink::Chat => Page::AiChat,
                                };
                                let active = page == target;
                                let dot = if s.link == SvcLink::Detail {
                                    match s.state {
                                        SvcState::Running => Some(pal.ok),
                                        SvcState::Starting | SvcState::Stopping => Some(pal.warn),
                                        SvcState::Stopped => None,
                                    }
                                } else {
                                    None
                                };
                                if nav_row(
                                    ui,
                                    &pal,
                                    icons::for_group(s.group),
                                    s.accent,
                                    s.name.as_str(),
                                    active,
                                    dot,
                                )
                                .clicked()
                                {
                                    acts.push(Act::Go(target));
                                }
                            }
                        }
                    });
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);
                if nav_row(
                    ui,
                    &pal,
                    icons::Kind::Wrench,
                    pal.text,
                    if ind { "Perkakas" } else { "Tools" },
                    page == Page::Tools,
                    None,
                )
                .clicked()
                {
                    acts.push(Act::Go(Page::Tools));
                }
                ui.add_space(2.0);
                if nav_row(
                    ui,
                    &pal,
                    icons::Kind::Gear,
                    pal.text,
                    if ind { "Setelan" } else { "Settings" },
                    page == Page::Setup,
                    None,
                )
                .clicked()
                {
                    acts.push(Act::Go(Page::Setup));
                }
                for a in acts {
                    self.apply(a);
                }
            });
    }

    pub fn toast_overlay(&mut self, ctx: &egui::Context) {
        let pal = self.pal;
        if let Some((text, at)) = self.toast.clone() {
            if self.now - at > 3.2 {
                self.toast = None;
                return;
            }
            egui::Area::new(egui::Id::new("toast"))
                .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-18.0, -40.0))
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(pal.card2)
                        .rounding(Rounding::same(8.0))
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .inner_margin(egui::Margin::symmetric(14.0, 8.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(text).size(13.5).color(pal.text));
                        });
                });
        }
    }
}
