// AI Chat page with provider & model selector and full conversation history (BL-11 / Fase 3 #6).

use crate::app::{Act, App};
use crate::model::SvcState;
use crate::theme;
use crate::ui::widgets::{chat_chip, chat_row, chat_status, chat_thinking_row};
use eframe::egui::{self, Align, Layout, RichText, Rounding, Stroke, Vec2};

impl App {
    pub fn page_aichat(&mut self, ui: &mut egui::Ui) {
        let skin = if self.light {
            theme::ChatSkin::light()
        } else {
            theme::ChatSkin::dark()
        };
        let mut acts: Vec<Act> = Vec::new();
        let mut settings_dirty = false;

        let providers: Vec<(String, String, u16, bool, Vec<String>)> = self
            .services
            .iter()
            .filter(|s| s.port != 0 && !s.models.is_empty())
            .map(|s| {
                (
                    s.id.clone(),
                    s.name.clone(),
                    s.port,
                    s.state == SvcState::Running,
                    s.models.iter().map(|m| m.name.clone()).collect(),
                )
            })
            .collect();

        let active_provider = providers
            .iter()
            .find(|(id, ..)| id == &self.chat_provider)
            .or_else(|| providers.first())
            .cloned();

        let room = ui.max_rect();
        ui.painter()
            .rect_filled(room, Rounding::same(theme::RADIUS_MD), skin.bg);

        egui::Frame::none()
            .fill(skin.panel)
            .stroke(Stroke::new(1.0_f32, skin.line))
            .rounding(Rounding {
                nw: theme::RADIUS_MD,
                ne: theme::RADIUS_MD,
                sw: 0.0,
                se: 0.0,
            })
            .inner_margin(egui::Margin::symmetric(18.0, 12.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("AI Chat")
                                .size(theme::TEXT_XL)
                                .strong()
                                .color(skin.text),
                        );
                        ui.label(
                            RichText::new(
                                "Ask a model on this computer (full conversation context sent).",
                            )
                            .size(theme::TEXT_XS)
                            .color(skin.muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if chat_chip(ui, &skin, "Clear").clicked() {
                            acts.push(Act::ClearChat);
                        }
                        ui.add_space(6.0);
                        if let Some((_, name, port, running, _)) = &active_provider {
                            let label = if *running {
                                format!("{} :{}", name, port)
                            } else {
                                format!("{} :{} (stopped)", name, port)
                            };
                            chat_status(
                                ui,
                                &skin,
                                &label,
                                if *running { skin.accent } else { skin.warn },
                            );
                        } else {
                            chat_status(ui, &skin, "no provider", skin.warn);
                        }
                    });
                });
            });

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(
                RichText::new("Provider:")
                    .size(theme::TEXT_XS)
                    .color(skin.muted),
            );
            let prov_before = self.chat_provider.clone();
            let cur_prov_name = active_provider
                .as_ref()
                .map(|(_, n, ..)| n.as_str())
                .unwrap_or("None");
            egui::ComboBox::from_id_salt("chat_provider_pick")
                .selected_text(cur_prov_name)
                .width(120.0)
                .show_ui(ui, |ui| {
                    for (id, name, port, _, _) in &providers {
                        ui.selectable_value(
                            &mut self.chat_provider,
                            id.clone(),
                            format!("{} (:{})", name, port),
                        );
                    }
                });
            if self.chat_provider != prov_before {
                if let Some((_, _, _, _, models)) =
                    providers.iter().find(|(id, ..)| id == &self.chat_provider)
                {
                    if let Some(first) = models.first() {
                        self.chat_model = first.clone();
                    }
                }
                settings_dirty = true;
            }

            ui.add_space(10.0);
            ui.label(RichText::new("Model:").size(theme::TEXT_XS).color(skin.muted));
            let model_before = self.chat_model.clone();
            let models_list: Vec<String> = active_provider
                .as_ref()
                .map(|(_, _, _, _, ms)| ms.clone())
                .unwrap_or_default();
            egui::ComboBox::from_id_salt("chat_model_pick")
                .selected_text(if self.chat_model.is_empty() {
                    "(select model)"
                } else {
                    self.chat_model.as_str()
                })
                .width(240.0)
                .show_ui(ui, |ui| {
                    for m in &models_list {
                        ui.selectable_value(&mut self.chat_model, m.clone(), m.as_str());
                    }
                });
            if self.chat_model != model_before {
                settings_dirty = true;
            }
        });
        ui.add_space(8.0);

        let composer_h = 96.0;
        let transcript_h = (ui.available_height() - composer_h).max(150.0);
        let mut input = self.chat_input.clone();
        let mut send = false;
        egui::Frame::none()
            .inner_margin(egui::Margin::symmetric(24.0, 0.0))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("chat_log")
                    .max_height(transcript_h)
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        if self.chat.is_empty() {
                            ui.add_space(46.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new("Nothing here yet")
                                        .size(theme::TEXT_LG)
                                        .color(skin.text),
                                );
                                ui.add_space(2.0);
                                ui.label(
                                    RichText::new(
                                        "Start a local model server (Ollama or llama.cpp), pick a model above, then ask something.",
                                    )
                                    .size(theme::TEXT_XS)
                                    .color(skin.muted),
                                );
                            });
                            ui.add_space(24.0);
                        }
                        let last_idx = self.chat.len().saturating_sub(1);
                        for (idx, (mine, text, meta)) in self.chat.iter().enumerate() {
                            if self.chat_busy
                                && self.chat_streaming_started
                                && idx == last_idx
                                && !*mine
                            {
                                let live_text = format!("{}▍", text);
                                chat_row(ui, &skin, false, &live_text, None);
                            } else {
                                chat_row(ui, &skin, *mine, text, meta.as_deref());
                            }
                            ui.add_space(14.0);
                        }
                        if self.chat_busy && !self.chat_streaming_started {
                            chat_thinking_row(ui, &skin, self.now - self.chat_started_at);
                            ui.add_space(14.0);
                        }
                    });
                ui.add_space(10.0);

                egui::Frame::none()
                    .fill(skin.panel)
                    .rounding(Rounding::same(theme::RADIUS_PILL))
                    .stroke(Stroke::new(1.0_f32, skin.line))
                    .inner_margin(egui::Margin::symmetric(14.0, 7.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("›")
                                    .size(theme::TEXT_LG)
                                    .color(skin.muted.gamma_multiply(0.7)),
                            );
                            let width = (ui.available_width() - 62.0).max(120.0);
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut input)
                                    .hint_text("Message the model on this computer …")
                                    .desired_width(width)
                                    .font(egui::TextStyle::Body)
                                    .frame(false)
                                    .text_color(skin.text),
                            );
                            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                send = true;
                            }
                            let btn = ui.add_enabled(
                                !self.chat_busy,
                                egui::Button::new(
                                    RichText::new("↑").size(theme::TEXT_LG).color(skin.send_fg),
                                )
                                .fill(if self.chat_busy {
                                    skin.panel2
                                } else {
                                    skin.send_bg
                                })
                                .rounding(Rounding::same(19.0))
                                .min_size(Vec2::splat(38.0)),
                            );
                            if btn.clicked() {
                                send = true;
                            }
                        });
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Enter sends  ·  the answer comes from the model on this computer",
                        )
                        .size(theme::TEXT_XS)
                        .color(skin.muted.gamma_multiply(0.85)),
                    );
                });
            });
        self.chat_input = input;
        if settings_dirty {
            self.save_settings();
        }
        if send {
            acts.push(Act::SendChat);
        }
        for a in acts {
            self.apply(a);
        }
    }
}
