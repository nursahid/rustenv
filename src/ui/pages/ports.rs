// Ports page: non-blocking loopback port scanner (PF-03).

use crate::app::{Act, App};
use crate::theme;
use crate::ui::widgets::{empty_state, pill, primary_button};
use eframe::egui::{self, Align, Layout, RichText, Rounding, Stroke};

impl App {
    pub fn page_ports(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let scanning = self.port_scan_rx.is_some();
        let mut acts: Vec<Act> = Vec::new();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Ports")
                        .size(theme::TEXT_2XL)
                        .strong()
                        .color(pal.text),
                );
                ui.label(
                    RichText::new(
                        "A port is checked by connecting to 127.0.0.1 in the background. Listening means some process holds it.",
                    )
                    .size(13.5)
                    .color(pal.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if scanning {
                    ui.spinner();
                    ui.label(RichText::new("Scanning…").size(13.0).color(pal.muted));
                } else if primary_button(ui, &pal, "Scan now", 90.0).clicked() {
                    acts.push(Act::Scan);
                }
            });
        });
        ui.add_space(12.0);

        if !self.ports_scanned {
            empty_state(
                ui,
                &pal,
                "Not scanned yet",
                "Press Scan now to check the development ports on loopback.",
            );
        } else {
            let open = self.port_rows.iter().filter(|r| r.1).count();
            ui.label(
                RichText::new(format!(
                    "{} of {} ports are listening on this machine",
                    open,
                    self.port_rows.len()
                ))
                .size(14.0)
                .color(pal.muted),
            );
            ui.add_space(8.0);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (port, is_open, owner) in self.port_rows.clone() {
                        egui::Frame::none()
                            .fill(pal.card)
                            .rounding(Rounding::same(7.0))
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .inner_margin(egui::Margin::symmetric(12.0, 6.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("{:<6}", port))
                                            .monospace()
                                            .size(14.0)
                                            .color(pal.text),
                                    );
                                    if is_open {
                                        pill(ui, "listening", pal.ok);
                                    } else {
                                        pill(ui, "free", pal.muted);
                                    }
                                    ui.add_space(6.0);
                                    if !owner.is_empty() {
                                        ui.label(
                                            RichText::new(owner.as_str())
                                                .size(13.5)
                                                .color(pal.muted),
                                        );
                                    }
                                });
                            });
                        ui.add_space(4.0);
                    }
                });
        }
        for a in acts {
            self.apply(a);
        }
    }
}
