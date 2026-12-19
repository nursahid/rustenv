// Top bar, sidebar, and toast overlay.

use crate::app::{Act, App, Page};
use crate::brand;
use crate::icons;
use crate::model::{Group, SvcLink, SvcState};
use crate::theme;
use crate::ui::widgets::{
    ghost_button, group_header, group_name, mini_button, nav_row, nav_row_service,
    service_matches_filter, tab_button,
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
                        if self.updater.downloading {
                            ui.add_space(6.0);
                            ui.spinner().on_hover_text(if ind {
                                "Mengunduh pembaruan di latar belakang…"
                            } else {
                                "Downloading update in background…"
                            });
                        } else if let Some(path) = self.updater.downloaded_path.clone() {
                            ui.add_space(6.0);
                            let ver = self
                                .updater
                                .available
                                .as_ref()
                                .map(|i| i.version.as_str())
                                .unwrap_or("new");
                            if crate::ui::widgets::primary_button(
                                ui,
                                &pal,
                                &format!("Install v{}", ver),
                                98.0,
                            )
                            .clicked()
                            {
                                match crate::infra::updater::launch_installer(&path) {
                                    Ok(()) => self.toast(&format!("Launching installer v{}", ver)),
                                    Err(e) => self.toast(&e),
                                }
                            }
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
                                .margin(egui::Margin::symmetric(10.0, 6.0))
                                .desired_width(170.0),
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
                            let running_count = self
                                .services
                                .iter()
                                .filter(|s| {
                                    s.group == g
                                        && s.link == SvcLink::Detail
                                        && s.state == SvcState::Running
                                })
                                .count();
                            let open = if !filter.is_empty() {
                                true
                            } else {
                                self.nav_open[gi]
                            };
                            if group_header(
                                ui,
                                &pal,
                                group_name(g, ind),
                                open,
                                count,
                                running_count,
                            )
                            .clicked()
                            {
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
                                if nav_row_service(ui, &pal, s, active, dot).clicked()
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
        let now = self.now;
        let ttl = 4.0_f64;
        self.toasts.retain(|t| now - t.created_at <= ttl);
        if self.toasts.is_empty() {
            self.toast = None;
            return;
        }

        let mut dismiss_idx: Option<usize> = None;
        egui::Area::new(egui::Id::new("toastr_stack"))
            .anchor(egui::Align2::RIGHT_TOP, Vec2::new(-18.0, theme::BAR_H + 12.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.set_width(340.0);
                for (idx, item) in self.toasts.iter().enumerate().rev() {
                    let elapsed = (now - item.created_at).clamp(0.0, ttl);
                    let remaining = (1.0 - (elapsed / ttl) as f32).clamp(0.0, 1.0);
                    let (accent, icon, bg_tint) = match item.kind {
                        crate::app::ToastKind::Success => (
                            egui::Color32::from_rgb(0x10, 0xb9, 0x81), // Tailwind emerald-500
                            "✓",
                            if self.light {
                                egui::Color32::from_rgb(0xec, 0xfd, 0xf5)
                            } else {
                                egui::Color32::from_rgb(0x0c, 0x26, 0x1e)
                            },
                        ),
                        crate::app::ToastKind::Info => (
                            egui::Color32::from_rgb(0x38, 0xbd, 0xf8), // Tailwind sky-400
                            "ℹ",
                            if self.light {
                                egui::Color32::from_rgb(0xf0, 0xf9, 0xff)
                            } else {
                                egui::Color32::from_rgb(0x0f, 0x21, 0x33)
                            },
                        ),
                        crate::app::ToastKind::Warning => (
                            egui::Color32::from_rgb(0xf5, 0x9e, 0x0b), // Tailwind amber-500
                            "⚠",
                            if self.light {
                                egui::Color32::from_rgb(0xff, 0xfb, 0xeb)
                            } else {
                                egui::Color32::from_rgb(0x2a, 0x1f, 0x0d)
                            },
                        ),
                        crate::app::ToastKind::Error => (
                            egui::Color32::from_rgb(0xf4, 0x3f, 0x5e), // Tailwind rose-500
                            "✕",
                            if self.light {
                                egui::Color32::from_rgb(0xff, 0xf1, 0xf2)
                            } else {
                                egui::Color32::from_rgb(0x2d, 0x11, 0x18)
                            },
                        ),
                    };

                    let resp = egui::Frame::none()
                        .fill(bg_tint)
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.2_f32, accent.gamma_multiply(0.75)))
                        .shadow(egui::epaint::Shadow {
                            offset: Vec2::new(0.0, 4.0),
                            blur: 14.0,
                            spread: 0.0,
                            color: egui::Color32::from_black_alpha(70),
                        })
                        .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                        .show(ui, |ui| {
                            ui.set_width(316.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(icon).size(15.0).strong().color(accent));
                                ui.add_space(4.0);
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(item.title.as_str())
                                            .size(12.5)
                                            .strong()
                                            .color(accent),
                                    );
                                    ui.label(
                                        RichText::new(item.text.as_str())
                                            .size(13.0)
                                            .color(pal.text),
                                    );
                                });
                            });
                            ui.add_space(5.0);
                            let (bar_rect, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 3.0),
                                Sense::hover(),
                            );
                            ui.painter().rect_filled(
                                bar_rect,
                                Rounding::same(2.0),
                                accent.gamma_multiply(0.22),
                            );
                            let fill_rect = egui::Rect::from_min_size(
                                bar_rect.min,
                                Vec2::new(bar_rect.width() * remaining, bar_rect.height()),
                            );
                            ui.painter()
                                .rect_filled(fill_rect, Rounding::same(2.0), accent);
                        })
                        .response;

                    if resp.interact(Sense::click()).clicked() {
                        dismiss_idx = Some(idx);
                    }
                    ui.add_space(8.0);
                }
            });

        if let Some(i) = dismiss_idx {
            if i < self.toasts.len() {
                self.toasts.remove(i);
            }
        }
    }
}
