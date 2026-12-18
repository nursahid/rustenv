// Cron page: local-time scheduled jobs with cached next_after (PF-02, BL-08).

use crate::app::{Act, App};
use crate::model::{now_secs, stamp, CronSpec};
use crate::theme;
use crate::ui::widgets::{danger_button, empty_state, primary_button};
use eframe::egui::{self, Align, Layout, RichText, Rounding, Stroke};

impl App {
    fn cached_next_run(&mut self, expr: &str, enabled: bool, now_min: i64) -> String {
        if !enabled {
            return "-".to_string();
        }
        let key = (expr.to_string(), now_min);
        if let Some(hit) = self.cron_next_cache.get(&key) {
            return hit.clone();
        }
        // Keep cache bounded to current minute.
        if self.cron_next_cache.len() > 64 {
            self.cron_next_cache.retain(|(_, m), _| *m == now_min);
        }
        let val = match CronSpec::parse(expr) {
            Ok(spec) => spec
                .next_after(now_min)
                .map(stamp)
                .unwrap_or_else(|| "never".to_string()),
            Err(_) => "invalid".to_string(),
        };
        self.cron_next_cache.insert(key, val.clone());
        val
    }

    pub fn page_cron(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let mut acts: Vec<Act> = Vec::new();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Cron")
                        .size(theme::TEXT_2XL)
                        .strong()
                        .color(pal.text),
                );
                ui.label(
                    RichText::new(
                        "Scheduled commands in local time: minute hour day month weekday.",
                    )
                    .size(13.5)
                    .color(pal.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary_button(ui, &pal, "New job", 90.0).clicked() {
                    self.cron_modal = true;
                    self.cron_error = None;
                }
            });
        });
        ui.add_space(12.0);

        if self.cron.is_empty() {
            empty_state(
                ui,
                &pal,
                "No scheduled jobs",
                "A job runs a command on a local-time schedule while RustEnv is open.",
            );
        } else {
            let now_min = now_secs() / 60;
            let jobs = self.cron.clone();
            for (i, job) in jobs.iter().enumerate() {
                let next = self.cached_next_run(&job.expr, job.enabled, now_min);
                egui::Frame::none()
                    .fill(pal.card)
                    .rounding(Rounding::same(8.0))
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let mut on = job.enabled;
                            if ui.checkbox(&mut on, "").changed() {
                                acts.push(Act::ToggleCron(i));
                            }
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(job.name.as_str())
                                        .size(14.8)
                                        .strong()
                                        .color(pal.text),
                                );
                                ui.label(
                                    RichText::new(job.command.as_str())
                                        .monospace()
                                        .size(13.1)
                                        .color(pal.muted),
                                );
                                if let Some(err) = &job.last_error {
                                    ui.label(
                                        RichText::new(format!("last error: {}", err))
                                            .size(12.0)
                                            .color(pal.danger),
                                    );
                                }
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if danger_button(ui, &pal, "Delete").clicked() {
                                    acts.push(Act::DelCron(i));
                                }
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(format!("next {}", next))
                                        .size(13.1)
                                        .color(pal.muted),
                                );
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(job.expr.as_str())
                                        .monospace()
                                        .size(13.5)
                                        .color(pal.warn),
                                );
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
