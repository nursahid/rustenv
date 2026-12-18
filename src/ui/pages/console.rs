// Console page: Services & Running tabs grouped by sidebar category.

use crate::app::{Act, App};
use crate::model::{Group, SvcState};
use crate::theme;
use crate::ui::widgets::{
    card_rows, empty_state, ghost_button, group_name, service_matches_filter, tab_button,
    CardRowsArgs,
};
use eframe::egui::{self, Align, Layout, RichText};

impl App {
    pub fn page_console(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let running = self
            .services
            .iter()
            .filter(|s| s.state == SvcState::Running)
            .count();
        let moving = self
            .services
            .iter()
            .filter(|s| s.state.busy())
            .count();
        let total = self.services.len();
        let ind = self.setup_lang == 1;
        let tab = self.console_tab;
        let mut pick: Option<usize> = None;

        let mut acts: Vec<Act> = Vec::new();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Console")
                        .size(theme::TEXT_2XL)
                        .strong()
                        .color(pal.text),
                );
                ui.label(
                    RichText::new(format!(
                        "{} services · {} running · {} starting or stopping",
                        total, running, moving
                    ))
                    .size(14.0)
                    .color(pal.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ghost_button(ui, &pal, "Rescan ports").clicked() {
                    acts.push(Act::Scan);
                }
            });
        });
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            if tab_button(ui, &pal, if ind { "Layanan" } else { "Services" }, tab == 0).clicked() {
                pick = Some(0);
            }
            if tab_button(ui, &pal, if ind { "Berjalan" } else { "Running" }, tab == 1).clicked() {
                pick = Some(1);
            }
        });
        ui.add_space(10.0);

        let filter = self.filter.to_lowercase();
        let only_running = tab == 1;
        let list: Vec<usize> = self
            .services
            .iter()
            .enumerate()
            .filter(|(_, s)| service_matches_filter(s, &filter))
            .filter(|(_, s)| !only_running || s.state == SvcState::Running)
            .map(|(i, _)| i)
            .collect();

        if list.is_empty() {
            empty_state(
                ui,
                &pal,
                if only_running {
                    "Nothing is running"
                } else {
                    "No service matches that filter"
                },
                if only_running {
                    "Start a ready service on the Services tab and it appears here."
                } else {
                    "Clear the search box at the top right to see every service."
                },
            );
        } else {
            let avail = ui.available_width();
            let cols: usize = if avail > 980.0 {
                3
            } else if avail > 640.0 {
                2
            } else {
                1
            };
            let gap = 10.0;
            let card_w = ((avail - 16.0 - gap * (cols as f32 - 1.0)) / cols as f32).max(180.0);

            egui::ScrollArea::both()
                .id_salt("console_cards")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for &g in &Group::ALL {
                        let idxs: Vec<usize> = list
                            .iter()
                            .copied()
                            .filter(|i| self.services[*i].group == g)
                            .collect();
                        if idxs.is_empty() {
                            continue;
                        }
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(group_name(g, ind).to_uppercase())
                                    .size(10.6)
                                    .strong()
                                    .color(pal.muted),
                            );
                            ui.label(
                                RichText::new(format!("· {}", idxs.len()))
                                    .size(10.6)
                                    .color(pal.muted),
                            );
                        });
                        ui.add_space(4.0);
                        card_rows(
                            ui,
                            CardRowsArgs {
                                pal: &pal,
                                services: &self.services,
                                idxs: &idxs,
                                cols,
                                card_w,
                                gap,
                            },
                            &mut acts,
                        );
                        ui.add_space(10.0);
                    }
                });
        }

        for a in acts {
            self.apply(a);
        }
        if let Some(t) = pick {
            self.console_tab = t;
        }
    }
}
