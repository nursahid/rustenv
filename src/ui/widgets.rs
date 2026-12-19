// Reusable UI widgets and helpers (Fase 2 + clippy clean).

use crate::app::{Act, Page};
use crate::icons;
use crate::model::{Group, Pal, Service, SvcLink, SvcState};
use crate::theme;
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Layout, RichText, Rounding, Sense, Stroke, Vec2,
};

pub fn service_matches_filter(s: &Service, filter: &str) -> bool {
    if filter.is_empty() {
        return true;
    }
    s.name.to_lowercase().contains(filter)
        || s.id.to_lowercase().contains(filter)
        || s.group.label().to_lowercase().contains(filter)
}

pub fn tab_button(ui: &mut egui::Ui, pal: &Pal, label: &str, active: bool) -> egui::Response {
    let color = if active { pal.text } else { pal.muted };
    ui.add(
        egui::Button::new(RichText::new(label).size(theme::TEXT_SM).color(color))
            .fill(if active {
                pal.card2
            } else {
                Color32::TRANSPARENT
            })
            .stroke(if active {
                Stroke::new(1.0_f32, pal.border)
            } else {
                Stroke::NONE
            })
            .rounding(Rounding::same(theme::RADIUS_SM))
            .min_size(Vec2::new(0.0, theme::BTN_H)),
    )
}

pub fn ghost_button(ui: &mut egui::Ui, pal: &Pal, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .size(theme::TEXT_SM - 0.5)
                .color(pal.text),
        )
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .rounding(Rounding::same(theme::RADIUS_SM))
        .min_size(Vec2::new(0.0, theme::BTN_H - 2.0)),
    )
}

pub fn ghost_button_sized(ui: &mut egui::Ui, pal: &Pal, label: &str, w: f32) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .size(theme::TEXT_SM - 0.5)
                .color(pal.text),
        )
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .rounding(Rounding::same(theme::RADIUS_SM))
        .min_size(Vec2::new(w, theme::BTN_H - 2.0)),
    )
}

pub fn primary_button(ui: &mut egui::Ui, pal: &Pal, label: &str, w: f32) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .size(13.5)
                .color(Color32::WHITE)
                .strong(),
        )
        .fill(pal.accent)
        .stroke(Stroke::NONE)
        .rounding(Rounding::same(6.0))
        .min_size(Vec2::new(w, 24.0)),
    )
}

pub fn danger_button(ui: &mut egui::Ui, pal: &Pal, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(13.5).color(pal.danger))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0_f32, pal.danger.gamma_multiply(0.5)))
            .rounding(Rounding::same(6.0))
            .min_size(Vec2::new(0.0, 24.0)),
    )
}

pub fn mini_button(ui: &mut egui::Ui, pal: &Pal, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(12.1).color(pal.muted))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .rounding(Rounding::same(6.0))
            .min_size(Vec2::new(0.0, 20.0)),
    )
}

// --- Chat page pieces -------------------------------------------------------

pub fn chat_row(
    ui: &mut egui::Ui,
    skin: &theme::ChatSkin,
    mine: bool,
    text: &str,
    meta: Option<&str>,
) {
    let avail = ui.available_width();
    let body_w = (avail - 84.0).clamp(200.0, 760.0);
    ui.horizontal_top(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
        let c = r.center();
        ui.painter().circle_filled(
            c,
            15.0,
            if mine { skin.send_bg } else { skin.panel2 },
        );
        ui.painter().text(
            c,
            Align2::CENTER_CENTER,
            if mine { "Y" } else { "AI" },
            FontId::proportional(if mine { 13.0 } else { 11.5 }),
            if mine { skin.send_fg } else { skin.accent },
        );
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.set_max_width(body_w);
            ui.label(
                RichText::new(if mine { "You" } else { "Local model" })
                    .size(theme::TEXT_XS)
                    .strong()
                    .color(if mine { skin.accent } else { skin.muted }),
            );
            ui.add_space(2.0);
            ui.label(RichText::new(text).size(15.5).color(skin.text));
            if let Some(m) = meta {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(m)
                        .size(11.5)
                        .color(skin.muted.gamma_multiply(0.85)),
                );
            }
        });
    });
}

pub fn chat_thinking_row(ui: &mut egui::Ui, skin: &theme::ChatSkin, elapsed_secs: f64) {
    let dots = match ((elapsed_secs * 2.5) as usize) % 4 {
        0 => "",
        1 => ".",
        2 => "..",
        _ => "...",
    };
    ui.horizontal_top(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
        let c = r.center();
        ui.painter().circle_filled(c, 15.0, skin.panel2);
        ui.painter().text(
            c,
            Align2::CENTER_CENTER,
            "AI",
            FontId::proportional(11.5),
            skin.accent,
        );
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.label(
                RichText::new("Local model")
                    .size(theme::TEXT_XS)
                    .strong()
                    .color(skin.muted),
            );
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    RichText::new(format!("Thinking{}  ({:.1}s)", dots, elapsed_secs.max(0.0)))
                        .size(14.0)
                        .italics()
                        .color(skin.muted),
                );
            });
        });
    });
}

pub fn chat_status(ui: &mut egui::Ui, skin: &theme::ChatSkin, text: &str, colour: Color32) {
    egui::Frame::none()
        .fill(skin.panel2)
        .rounding(Rounding::same(theme::RADIUS_SM))
        .inner_margin(egui::Margin::symmetric(9.0, 4.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 3.5, colour);
                ui.label(RichText::new(text).size(theme::TEXT_XS).color(skin.text));
            });
        });
}

pub fn chat_chip(ui: &mut egui::Ui, skin: &theme::ChatSkin, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(theme::TEXT_XS).color(skin.muted))
            .fill(skin.panel2)
            .stroke(Stroke::NONE)
            .rounding(Rounding::same(theme::RADIUS_SM))
            .min_size(Vec2::new(0.0, 26.0)),
    )
}

// --- Dialog title inks ------------------------------------------------------

pub struct TitleInk {
    pub ind: &'static str,
    pub en: &'static str,
    pub dark: (u8, u8, u8),
    pub light: (u8, u8, u8),
}

pub const TITLE_INKS: [TitleInk; 6] = [
    TitleInk {
        ind: "Terang",
        en: "Bright",
        dark: (0xf2, 0xf4, 0xf8),
        light: (0x15, 0x18, 0x1e),
    },
    TitleInk {
        ind: "Aksen",
        en: "Accent",
        dark: (0x3d, 0xd8, 0x8f),
        light: (0x0b, 0x6b, 0x43),
    },
    TitleInk {
        ind: "Kuning",
        en: "Amber",
        dark: (0xf5, 0xc2, 0x4a),
        light: (0x7e, 0x50, 0x00),
    },
    TitleInk {
        ind: "Biru",
        en: "Sky",
        dark: (0x6c, 0xb6, 0xf5),
        light: (0x0a, 0x4c, 0x80),
    },
    TitleInk {
        ind: "Ungu",
        en: "Violet",
        dark: (0xbb, 0x9c, 0xf6),
        light: (0x46, 0x28, 0x84),
    },
    TitleInk {
        ind: "Merah",
        en: "Rose",
        dark: (0xf6, 0x7c, 0x89),
        light: (0x94, 0x1c, 0x2c),
    },
];

pub fn title_ink(pal: &Pal, light: bool, choice: usize) -> Color32 {
    let i = choice.min(TITLE_INKS.len() - 1);
    if i == 0 && !light {
        return pal.text;
    }
    let (r, g, b) = if light {
        TITLE_INKS[i].light
    } else {
        TITLE_INKS[i].dark
    };
    Color32::from_rgb(r, g, b)
}

pub fn title_swatch(ui: &mut egui::Ui, ink: Color32, chosen: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
    let r = 6.0;
    ui.painter().rect_filled(rect, r, ink);
    let ring = if chosen { ink } else { ink.gamma_multiply(0.45) };
    let w = if chosen { 2.0 } else { 1.0_f32 };
    ui.painter()
        .rect_stroke(rect.shrink(0.5), r, Stroke::new(w, ring));
    resp
}

pub fn modal_header(ui: &mut egui::Ui, pal: &Pal, ink: Color32, title: &str) -> bool {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::hover());
    let text_pos = egui::pos2(rect.left().round(), (rect.center().y - 1.0).round());
    ui.painter().text(
        text_pos,
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(theme::TEXT_LG),
        ink,
    );
    let cross = egui::Rect::from_center_size(
        egui::pos2(rect.right() - 11.0, rect.center().y),
        Vec2::splat(22.0),
    );
    let hit = ui.interact(cross, ui.id().with("modal-close"), Sense::click());
    let cross_ink = if hit.hovered() { ink } else { pal.muted };
    ui.painter().line_segment(
        [
            cross.left_top() + Vec2::splat(7.0),
            cross.right_bottom() - Vec2::splat(7.0),
        ],
        Stroke::new(1.6_f32, cross_ink),
    );
    ui.painter().line_segment(
        [
            cross.right_top() + Vec2::new(-7.0, 7.0),
            cross.left_bottom() + Vec2::new(7.0, -7.0),
        ],
        Stroke::new(1.6_f32, cross_ink),
    );
    let line_y = (rect.bottom() + 3.0).round();
    ui.painter().line_segment(
        [egui::pos2(rect.left(), line_y), egui::pos2(rect.right(), line_y)],
        Stroke::new(1.0_f32, pal.border),
    );
    ui.add_space(9.0);
    hit.clicked()
}

pub fn pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::none()
        .fill(color.gamma_multiply(0.16))
        .rounding(Rounding::same(9.0))
        .inner_margin(egui::Margin::symmetric(7.0, 2.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(12.1).color(color).strong());
        });
}

pub fn tag(ui: &mut egui::Ui, text: &str, colour: Color32) {
    egui::Frame::none()
        .fill(colour.gamma_multiply(0.15))
        .rounding(Rounding::same(7.0))
        .inner_margin(egui::Margin::symmetric(7.0, 2.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.8).strong().color(colour));
        });
}

pub struct CardBodyArgs<'a> {
    pub pal: &'a Pal,
    pub w: f32,
    pub kind: icons::Kind,
    pub accent: Color32,
    pub badge: &'a str,
    pub title: &'a str,
    pub body: &'a str,
    pub action: &'a str,
}

pub fn card_body(ui: &mut egui::Ui, a: CardBodyArgs<'_>) -> bool {
    let mut pressed = false;
    ui.allocate_ui_with_layout(
        Vec2::new(a.w, 140.0),
        Layout::top_down(Align::Min),
        |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                ui.painter().rect_filled(r, 8.0, a.accent.gamma_multiply(0.18));
                icons::paint(ui.painter(), r.shrink(6.0), a.kind, a.accent);
                ui.add_space(8.0);
                ui.label(RichText::new(a.title).size(14.4).strong().color(a.pal.text));
            });
            ui.add_space(3.0);
            tag(ui, a.badge, a.accent);
            ui.add_space(5.0);
            ui.label(RichText::new(a.body).size(12.6).color(a.pal.muted));
            ui.add_space(6.0);
            if ghost_button_sized(ui, a.pal, a.action, a.w).clicked() {
                pressed = true;
            }
        },
    );
    pressed
}

pub fn mode_chip(ui: &mut egui::Ui, pal: &Pal, label: &str, on: bool) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .size(12.0)
                .color(if on { Color32::WHITE } else { pal.muted }),
        )
        .fill(if on { pal.accent } else { pal.card2 })
        .stroke(Stroke::new(1.0_f32, if on { pal.accent } else { pal.border }))
        .rounding(Rounding::same(7.0))
        .min_size(Vec2::new(0.0, 24.0)),
    )
}

pub fn helper_accent(pal: &Pal, idx: usize) -> Color32 {
    match idx {
        0 => Color32::from_rgb(0x4c, 0xc4, 0xf0),
        1 => Color32::from_rgb(0xf0, 0x9d, 0x4c),
        2 => Color32::from_rgb(0x4c, 0xd0, 0xa8),
        3 => Color32::from_rgb(0xa8, 0x8c, 0xf0),
        4 => Color32::from_rgb(0xf0, 0xd0, 0x4c),
        5 => Color32::from_rgb(0xf0, 0x6c, 0x9c),
        _ => pal.danger,
    }
}

pub fn state_color(pal: &Pal, s: SvcState) -> Color32 {
    match s {
        SvcState::Running => pal.ok,
        SvcState::Starting | SvcState::Stopping => pal.warn,
        SvcState::Stopped => pal.muted,
    }
}

pub fn group_header(
    ui: &mut egui::Ui,
    pal: &Pal,
    label: &str,
    open: bool,
    count: usize,
    running: usize,
) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
    let chev = if open { "\u{f078}" } else { "\u{f054}" };
    ui.painter().text(
        rect.min + Vec2::new(4.0, 13.0),
        Align2::LEFT_CENTER,
        chev,
        FontId::new(10.0, egui::FontFamily::Name("fa-solid".into())),
        if running > 0 { pal.ok } else { pal.muted },
    );
    ui.painter().text(
        rect.min + Vec2::new(18.0, 13.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.5),
        if running > 0 { pal.text } else { pal.muted },
    );
    if running > 0 {
        let count_text = format!("{}/{}", running, count);
        ui.painter().circle_filled(
            egui::pos2(rect.max.x - 36.0, rect.center().y),
            3.8,
            pal.ok,
        );
        ui.painter().text(
            rect.max - Vec2::new(4.0, 13.0),
            Align2::RIGHT_CENTER,
            count_text,
            FontId::proportional(11.5),
            pal.ok,
        );
    } else if count > 0 {
        ui.painter().text(
            rect.max - Vec2::new(4.0, 13.0),
            Align2::RIGHT_CENTER,
            count.to_string(),
            FontId::proportional(11.5),
            pal.muted.gamma_multiply(0.8),
        );
    }
    resp
}

pub fn nav_row(
    ui: &mut egui::Ui,
    pal: &Pal,
    kind: icons::Kind,
    accent: Color32,
    label: &str,
    active: bool,
    dot: Option<Color32>,
) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, theme::ROW_H), Sense::click());
    let bg = if active {
        pal.accent_soft
    } else if resp.hovered() {
        pal.card2
    } else {
        Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(rect, Rounding::same(theme::RADIUS_SM), bg);
    let icon = egui::Rect::from_min_size(
        egui::pos2(rect.min.x + 9.0, rect.center().y - 12.0),
        Vec2::splat(24.0),
    );
    ui.painter()
        .rect_filled(icon, Rounding::same(7.0), accent.gamma_multiply(0.20));
    icons::paint(ui.painter(), icon.shrink(4.5), kind, accent);
    ui.painter().text(
        rect.min + Vec2::new(43.0, rect.height() * 0.5),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(theme::TEXT_BASE),
        pal.text,
    );
    if let Some(c) = dot {
        ui.painter()
            .circle_filled(egui::pos2(rect.max.x - 10.0, rect.center().y), 3.5, c);
    }
    resp
}

pub fn nav_row_service(
    ui: &mut egui::Ui,
    pal: &Pal,
    s: &Service,
    active: bool,
    dot: Option<Color32>,
) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, theme::ROW_H), Sense::click());
    let is_running = dot == Some(pal.ok);
    let bg = if active {
        pal.accent_soft
    } else if resp.hovered() {
        pal.card2
    } else if is_running {
        pal.ok.gamma_multiply(0.08)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(rect, Rounding::same(theme::RADIUS_SM), bg);
    if is_running {
        let bar = egui::Rect::from_min_size(
            egui::pos2(rect.min.x + 1.0, rect.min.y + 6.0),
            Vec2::new(3.0, rect.height() - 12.0),
        );
        ui.painter().rect_filled(bar, Rounding::same(2.0), pal.ok);
    }
    let icon = egui::Rect::from_min_size(
        egui::pos2(rect.min.x + 9.0, rect.center().y - 12.0),
        Vec2::splat(24.0),
    );
    ui.painter()
        .rect_filled(icon, Rounding::same(7.0), s.accent.gamma_multiply(0.20));
    icons::paint_service(ui.painter(), icon.shrink(3.5), &s.id, s.group, s.accent);
    ui.painter().text(
        rect.min + Vec2::new(43.0, rect.height() * 0.5),
        Align2::LEFT_CENTER,
        s.name.as_str(),
        FontId::proportional(theme::TEXT_BASE),
        pal.text,
    );
    if let Some(c) = dot {
        let center = egui::pos2(rect.max.x - 10.0, rect.center().y);
        ui.painter().circle_filled(center, 7.0, c.gamma_multiply(0.22));
        ui.painter().circle_filled(center, 4.2, c);
    }
    resp
}

pub fn stat_card(ui: &mut egui::Ui, pal: &Pal, label: &str, value: &str, color: Color32) {
    stat_card_w(ui, pal, label, value, color, 0.0);
}

pub fn stat_card_w(
    ui: &mut egui::Ui,
    pal: &Pal,
    label: &str,
    value: &str,
    color: Color32,
    min_w: f32,
) {
    egui::Frame::none()
        .fill(pal.card)
        .rounding(Rounding::same(9.0))
        .stroke(Stroke::new(1.0_f32, pal.border))
        .inner_margin(egui::Margin::symmetric(14.0, 10.0))
        .show(ui, |ui| {
            if min_w > 0.0 {
                ui.set_min_width((min_w - 28.0).max(80.0));
            }
            ui.vertical(|ui| {
                ui.label(RichText::new(value).size(21.5).strong().color(color));
                ui.label(RichText::new(label).size(12.1).color(pal.muted));
            });
        });
    ui.add_space(6.0);
}

pub struct CardRowsArgs<'a> {
    pub pal: &'a Pal,
    pub services: &'a [Service],
    pub idxs: &'a [usize],
    pub cols: usize,
    pub card_w: f32,
    pub gap: f32,
}

pub fn card_rows(ui: &mut egui::Ui, a: CardRowsArgs<'_>, acts: &mut Vec<Act>) {
    let mut row: Vec<usize> = Vec::new();
    for &i in a.idxs {
        row.push(i);
        if row.len() == a.cols {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = a.gap;
                for idx in row.drain(..) {
                    service_card(ui, a.pal, &a.services[idx], idx, a.card_w, acts);
                }
            });
            ui.add_space(8.0);
        }
    }
    if !row.is_empty() {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = a.gap;
            for idx in row.drain(..) {
                service_card(ui, a.pal, &a.services[idx], idx, a.card_w, acts);
            }
        });
    }
}

pub struct StartupGroupCardArgs<'a> {
    pub pal: &'a Pal,
    pub ind: bool,
    pub name: &'a str,
    pub chip_names: &'a [String],
    pub installing_chips: &'a [(String, String, Option<f32>)],
    pub live: usize,
    pub idx: usize,
    pub width: f32,
}

pub enum GroupCardAction {
    Start(usize),
    Edit(usize),
    Remove(usize),
}

pub fn startup_group_card(
    ui: &mut egui::Ui,
    a: StartupGroupCardArgs<'_>,
) -> Option<GroupCardAction> {
    let mut action = None;
    let is_installing = !a.installing_chips.is_empty();
    let border_col = if is_installing { a.pal.warn } else { a.pal.border };
    egui::Frame::none()
        .fill(a.pal.card)
        .rounding(Rounding::same(10.0))
        .stroke(Stroke::new(if is_installing { 1.4_f32 } else { 1.0_f32 }, border_col))
        .inner_margin(egui::Margin::symmetric(13.0, 11.0))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(a.width, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(a.name).size(15.4).strong().color(a.pal.text));
                        ui.add_space(6.0);
                        if is_installing {
                            ui.spinner();
                            pill(
                                ui,
                                if a.ind { "Memasang…" } else { "Installing…" },
                                a.pal.warn,
                            );
                        } else {
                            pill(
                                ui,
                                &format!("{} {}", a.live, if a.ind { "jalan" } else { "live" }),
                                if a.live > 0 { a.pal.ok } else { a.pal.muted },
                            );
                        }
                    });
                    ui.label(
                        RichText::new(format!(
                            "{} {}",
                            a.chip_names.len(),
                            if a.ind { "layanan" } else { "services" }
                        ))
                        .size(12.4)
                        .color(a.pal.muted),
                    );
                    ui.add_space(6.0);
                    if a.chip_names.is_empty() {
                        ui.label(
                            RichText::new(if a.ind {
                                "belum ada layanan"
                            } else {
                                "no services yet"
                            })
                            .size(12.2)
                            .color(a.pal.muted),
                        );
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            for n in a.chip_names {
                                let busy = a.installing_chips.iter().any(|(nm, _, _)| nm == n);
                                if busy {
                                    pill(ui, &format!("↓ {}", n), a.pal.warn);
                                } else {
                                    pill(ui, n, a.pal.accent);
                                }
                            }
                        });
                    }
                    if is_installing {
                        ui.add_space(8.0);
                        for (nm, status, pct) in a.installing_chips {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("{}: {}", nm, status))
                                        .size(11.6)
                                        .color(a.pal.warn),
                                );
                            });
                            let progress = pct.unwrap_or(0.35).clamp(0.04, 1.0);
                            ui.add(
                                egui::ProgressBar::new(progress)
                                    .desired_height(5.0)
                                    .animate(true)
                                    .fill(a.pal.warn),
                            );
                            ui.add_space(3.0);
                        }
                    }
                    ui.add_space(9.0);
                    ui.horizontal(|ui| {
                        let start_lbl = if is_installing {
                            if a.ind { "Memasang…" } else { "Installing…" }
                        } else if a.ind {
                            "Jalankan"
                        } else {
                            "Start all"
                        };
                        if primary_button(ui, a.pal, start_lbl, 94.0).clicked() && !is_installing {
                            action = Some(GroupCardAction::Start(a.idx));
                        }
                        if ghost_button(ui, a.pal, if a.ind { "Ubah" } else { "Edit" }).clicked() {
                            action = Some(GroupCardAction::Edit(a.idx));
                        }
                        if ghost_button(ui, a.pal, if a.ind { "Hapus" } else { "Remove" })
                            .clicked()
                        {
                            action = Some(GroupCardAction::Remove(a.idx));
                        }
                    });
                },
            );
        });
    action
}

pub fn service_card(
    ui: &mut egui::Ui,
    pal: &Pal,
    s: &Service,
    idx: usize,
    width: f32,
    acts: &mut Vec<Act>,
) {
    let color = state_color(pal, s.state);
    let inner_w = (width - 26.0).max(180.0);
    let wide_row = inner_w >= 430.0;
    egui::Frame::none()
        .fill(pal.card)
        .rounding(Rounding::same(10.0))
        .stroke(Stroke::new(1.0_f32, pal.border))
        .inner_margin(egui::Margin::symmetric(12.0, 10.0))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(inner_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(inner_w);
                    let sub = if s.link == SvcLink::Detail {
                        format!("{} · {}", s.version(), s.port_label())
                    } else {
                        format!("{} · panel page", s.version())
                    };
                    if wide_row {
                        ui.horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                            ui.painter().rect_filled(
                                rect,
                                Rounding::same(9.0),
                                s.accent.gamma_multiply(0.20),
                            );
                            icons::paint_service(
                                ui.painter(),
                                rect.shrink(6.0),
                                &s.id,
                                s.group,
                                s.accent,
                            );
                            ui.add_space(2.0);
                            ui.vertical(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(s.name.as_str())
                                            .size(15.0)
                                            .strong()
                                            .color(pal.text),
                                    )
                                    .truncate(),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&sub).size(12.2).color(pal.muted),
                                    )
                                    .truncate(),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if s.link != SvcLink::Detail {
                                    if primary_button(ui, pal, "Open", 58.0).clicked() {
                                        acts.push(Act::Go(match s.link {
                                            SvcLink::Chat => Page::AiChat,
                                            SvcLink::Detail => Page::Service(idx),
                                        }));
                                    }
                                    pill(ui, "page", pal.muted);
                                } else {
                                    if ghost_button(ui, pal, "Log").clicked() {
                                        acts.push(Act::GoTab(idx, 3));
                                    }
                                    if ghost_button(ui, pal, "Config").clicked() {
                                        acts.push(Act::GoTab(idx, 2));
                                    }
                                    match s.state {
                                        SvcState::Running => {
                                            if danger_button(ui, pal, "Stop").clicked() {
                                                acts.push(Act::Stop(idx));
                                            }
                                        }
                                        SvcState::Stopped => {
                                            if primary_button(ui, pal, "Start", 56.0).clicked() {
                                                acts.push(Act::Start(idx));
                                            }
                                        }
                                        _ => {
                                            ui.spinner();
                                        }
                                    }
                                    pill(ui, s.state.label(), color);
                                }
                            });
                        });
                    } else {
                        ui.horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                            ui.painter().rect_filled(
                                rect,
                                Rounding::same(9.0),
                                s.accent.gamma_multiply(0.20),
                            );
                            icons::paint_service(
                                ui.painter(),
                                rect.shrink(6.0),
                                &s.id,
                                s.group,
                                s.accent,
                            );
                            ui.add_space(2.0);
                            ui.vertical(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(s.name.as_str())
                                            .size(14.5)
                                            .strong()
                                            .color(pal.text),
                                    )
                                    .truncate(),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&sub).size(12.0).color(pal.muted),
                                    )
                                    .truncate(),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if s.link == SvcLink::Detail {
                                    pill(ui, s.state.label(), color);
                                } else {
                                    pill(ui, "page", pal.muted);
                                }
                            });
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if s.link != SvcLink::Detail {
                                if primary_button(ui, pal, "Open", 58.0).clicked() {
                                    acts.push(Act::Go(match s.link {
                                        SvcLink::Chat => Page::AiChat,
                                        SvcLink::Detail => Page::Service(idx),
                                    }));
                                }
                                return;
                            }
                            match s.state {
                                SvcState::Running => {
                                    if danger_button(ui, pal, "Stop").clicked() {
                                        acts.push(Act::Stop(idx));
                                    }
                                }
                                SvcState::Stopped => {
                                    if primary_button(ui, pal, "Start", 56.0).clicked() {
                                        acts.push(Act::Start(idx));
                                    }
                                }
                                _ => {
                                    ui.spinner();
                                }
                            }
                            if ghost_button(ui, pal, "Config").clicked() {
                                acts.push(Act::GoTab(idx, 2));
                            }
                            if ghost_button(ui, pal, "Log").clicked() {
                                acts.push(Act::GoTab(idx, 3));
                            }
                        });
                    }
                },
            );
        });
}

pub fn kv(ui: &mut egui::Ui, pal: &Pal, key: &str, value: &str) {
    ui.label(RichText::new(key).size(13.1).color(pal.muted));
    ui.label(RichText::new(value).size(13.5).color(pal.text));
}

pub fn admin_field(ui: &mut egui::Ui, pal: &Pal, label: &str, value: &mut String, password: bool) {
    field_label(ui, pal, label);
    let mut te = egui::TextEdit::singleline(value)
        .margin(egui::Margin::symmetric(10.0, 6.0))
        .desired_width(f32::INFINITY);
    if password {
        te = te.password(true);
    }
    ui.add(te);
    ui.add_space(5.0);
}

pub fn admin_grid(
    ui: &mut egui::Ui,
    pal: &Pal,
    id: &str,
    columns: &[String],
    rows: &[Vec<String>],
) {
    if columns.is_empty() {
        return;
    }
    egui::Grid::new(id)
        .num_columns(columns.len())
        .spacing([18.0, 5.0])
        .show(ui, |ui| {
            for c in columns {
                ui.label(RichText::new(c).size(11.4).strong().color(pal.muted));
            }
            ui.end_row();
            for r in rows {
                for cell in r.iter() {
                    let short: String = if cell.chars().count() > 28 {
                        let mut s: String = cell.chars().take(28).collect();
                        s.push('…');
                        s
                    } else {
                        cell.clone()
                    };
                    ui.label(RichText::new(short).size(12.7).color(pal.text));
                }
                ui.end_row();
            }
            if rows.is_empty() {
                ui.label(RichText::new("no rows").size(12.4).color(pal.muted));
                ui.end_row();
            }
        });
}

pub fn field_label(ui: &mut egui::Ui, pal: &Pal, text: &str) {
    ui.label(RichText::new(text).size(12.6).color(pal.muted).strong());
}

pub fn group_name(g: Group, ind: bool) -> &'static str {
    if !ind {
        return g.label();
    }
    match g {
        Group::Web => "Web Server",
        Group::Db => "Server Database",
        Group::Lang => "Bahasa & Runtime",
        Group::Cache => "Cache & Antrean Pesan",
        Group::Search => "Mesin Pencari",
        Group::Dns => "Server DNS",
        Group::Ftp => "Server FTP",
        Group::Mail => "Server Email",
        Group::Storage => "Penyimpanan Objek",
        Group::Tunnel => "Terowongan Jaringan",
        Group::Governance => "Tata Kelola Layanan",
        Group::Container => "Runtime Kontainer",
        Group::AiCode => "AI Coding",
        Group::Ai => "AI",
        Group::Other => "Lainnya",
    }
}

pub fn dir_status(path: &str, ind: bool) -> (String, bool) {
    let p = path.trim();
    if p.is_empty() {
        return (
            if ind {
                "Belum ada folder yang dipilih.".to_string()
            } else {
                "No folder chosen yet.".to_string()
            },
            false,
        );
    }
    match std::fs::read_dir(p) {
        Ok(it) => {
            let mut dirs = 0usize;
            let mut files = 0usize;
            for e in it.flatten() {
                if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    dirs += 1;
                } else {
                    files += 1;
                }
            }
            if ind {
                (format!("Terbaca: {} folder, {} berkas.", dirs, files), true)
            } else {
                (format!("Readable: {} folders, {} files.", dirs, files), true)
            }
        }
        Err(_) => (
            if ind {
                "Folder ini belum ada atau tidak bisa dibuka.".to_string()
            } else {
                "That folder does not exist yet, or cannot be opened.".to_string()
            },
            false,
        ),
    }
}

pub fn donate_card(
    ui: &mut egui::Ui,
    pal: &Pal,
    ind: bool,
    name: &str,
    number: &str,
    holder: &str,
    copied: &mut Option<String>,
) {
    setup_card(ui, pal, name, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                field_label(
                    ui,
                    pal,
                    if ind { "Nomor rekening" } else { "Account number" },
                );
                ui.label(
                    RichText::new(number)
                        .size(17.0)
                        .strong()
                        .color(pal.text),
                );
            });
            ui.add_space(28.0);
            ui.vertical(|ui| {
                field_label(ui, pal, if ind { "Atas nama" } else { "Account holder" });
                ui.label(RichText::new(holder).size(15.5).color(pal.text));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ghost_button(ui, pal, if ind { "Salin" } else { "Copy" }).clicked() {
                    *copied = Some(number.to_string());
                }
            });
        });
    });
}

pub fn read_dirs(path: &str) -> Result<Vec<String>, String> {
    let p = path.trim();
    if p.is_empty() {
        return Err("empty path".to_string());
    }
    let mut out: Vec<String> = Vec::new();
    for e in std::fs::read_dir(p).map_err(|e| e.to_string())? {
        let Ok(e) = e else { continue };
        if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            out.push(e.file_name().to_string_lossy().to_string());
        }
    }
    out.sort_by_key(|a| a.to_lowercase());
    Ok(out)
}

pub fn join_path(base: &str, name: &str) -> String {
    std::path::Path::new(base.trim())
        .join(name)
        .to_string_lossy()
        .to_string()
}

pub fn parent_path(p: &str) -> Option<String> {
    let path = std::path::Path::new(p.trim());
    path.parent()
        .map(|x| x.to_string_lossy().to_string())
        .filter(|s| !s.is_empty() && s != p.trim())
}

pub fn empty_state(ui: &mut egui::Ui, pal: &Pal, title: &str, sub: &str) {
    egui::Frame::none()
        .fill(pal.card)
        .rounding(Rounding::same(10.0))
        .stroke(Stroke::new(1.0_f32, pal.border))
        .inner_margin(egui::Margin::symmetric(16.0, 24.0))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(title).size(15.5).strong().color(pal.text));
                ui.label(RichText::new(sub).size(13.5).color(pal.muted));
            });
        });
}

pub fn setup_card(ui: &mut egui::Ui, pal: &Pal, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    let full_w = (ui.available_width() - 32.0).max(200.0);
    egui::Frame::none()
        .fill(pal.card)
        .rounding(Rounding::same(10.0))
        .stroke(Stroke::new(1.0_f32, pal.border))
        .inner_margin(egui::Margin::symmetric(14.0, 12.0))
        .show(ui, |ui| {
            ui.set_min_width(full_w);
            ui.label(RichText::new(title).size(14.8).strong().color(pal.text));
            ui.add_space(6.0);
            body(ui);
        });
    ui.add_space(8.0);
}
