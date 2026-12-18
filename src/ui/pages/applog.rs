// App log page with real Info/Warn/Error coloring (LB-02).

use crate::app::{App, LogLevel};
use crate::theme;
use crate::ui::widgets::ghost_button;
use eframe::egui::{self, Align, Layout, RichText, Rounding, Stroke};

impl App {
    pub fn page_applog(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let mut clear = false;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("App log")
                        .size(theme::TEXT_2XL)
                        .strong()
                        .color(pal.text),
                );
                ui.label(
                    RichText::new("What the panel did, newest last.")
                        .size(13.5)
                        .color(pal.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ghost_button(ui, &pal, "Clear").clicked() {
                    clear = true;
                }
            });
        });
        if clear {
            self.app_log.clear();
        }
        ui.add_space(12.0);
        egui::Frame::none()
            .fill(pal.bg)
            .rounding(Rounding::same(8.0))
            .stroke(Stroke::new(1.0_f32, pal.border))
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for l in &self.app_log {
                            let color = match l.level {
                                LogLevel::Error => pal.danger,
                                LogLevel::Warn => pal.warn,
                                LogLevel::Info => pal.muted,
                            };
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(l.time.as_str())
                                        .monospace()
                                        .size(13.1)
                                        .color(pal.muted),
                                );
                                ui.label(
                                    RichText::new(l.text.as_str())
                                        .monospace()
                                        .size(13.1)
                                        .color(color),
                                );
                            });
                        }
                    });
            });
    }
}
