// Design tokens.
//
// The look follows the way Tailwind CSS names things: a fixed type scale, a
// 4 px spacing rhythm, one radius per kind of surface and a small set of
// semantic colours. A desktop window cannot load a CSS file, so the same
// numbers are written here and used everywhere in the app instead.

use crate::model::Pal;
use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, Rounding, Stroke, TextStyle, Vec2};

// Type scale (roughly Tailwind's text-xs … text-2xl, a little larger so the
// window stays readable on a high density screen).
pub const TEXT_XS: f32 = 12.5;
pub const TEXT_SM: f32 = 14.0;
pub const TEXT_BASE: f32 = 16.0;
pub const TEXT_LG: f32 = 18.0;
pub const TEXT_XL: f32 = 21.0;
pub const TEXT_2XL: f32 = 26.0;

// Spacing rhythm: one unit is 4 px, as in Tailwind.
pub const SP2: f32 = 8.0;
pub const SP3: f32 = 12.0;

// Radii and heights.
pub const RADIUS_SM: f32 = 8.0;
pub const RADIUS_MD: f32 = 12.0;
pub const RADIUS_PILL: f32 = 26.0;
pub const ROW_H: f32 = 40.0;
pub const BTN_H: f32 = 32.0;
pub const BAR_H: f32 = 66.0;
pub const SIDEBAR_W: f32 = 276.0;

/// The font chosen at build time (see build.rs). When the build found nothing
/// this is empty and egui's own font is kept.
const UI_FONT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ui-font.ttf"));

/// Embedded FontAwesome 6 Free Solid & Brands icon fonts for crisp UI and service logos.
const FA_SOLID_FONT: &[u8] = include_bytes!("../assets/fonts/fa-solid-900.ttf");
const FA_BRANDS_FONT: &[u8] = include_bytes!("../assets/fonts/fa-brands-400.ttf");

pub fn has_embedded_font() -> bool {
    UI_FONT.len() > 2048
}

/// Install the embedded typeface and FontAwesome Solid + Brands icon fonts.
pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    if has_embedded_font() {
        defs.font_data
            .insert("ui-sans".to_owned(), FontData::from_static(UI_FONT));
        defs.families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "ui-sans".to_owned());
    }
    defs.font_data
        .insert("fa-solid".to_owned(), FontData::from_static(FA_SOLID_FONT));
    defs.font_data
        .insert("fa-brands".to_owned(), FontData::from_static(FA_BRANDS_FONT));
    defs.families
        .entry(FontFamily::Name("fa-solid".into()))
        .or_default()
        .push("fa-solid".to_owned());
    defs.families
        .entry(FontFamily::Name("fa-brands".into()))
        .or_default()
        .push("fa-brands".to_owned());
    defs.families
        .entry(FontFamily::Proportional)
        .or_default()
        .push("fa-solid".to_owned());
    ctx.set_fonts(defs);
}

pub fn apply(ctx: &egui::Context, pal: &Pal, light: bool) {
    let theme_pref = if light {
        egui::ThemePreference::Light
    } else {
        egui::ThemePreference::Dark
    };
    let theme_slot = if light {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    };
    ctx.set_theme(theme_pref);

    let mut style = (*ctx.style_of(theme_slot)).clone();
    style.visuals = if light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };

    style.spacing.item_spacing = Vec2::new(SP2 + 2.0, SP2 + 1.0);
    style.spacing.button_padding = Vec2::new(SP3 + 2.0, 7.0);
    style.spacing.interact_size = Vec2::new(44.0, BTN_H + 2.0);
    style.spacing.window_margin = egui::Margin {
        left: 18.0,
        right: 18.0,
        top: 14.0,
        bottom: 18.0,
    };
    style.spacing.menu_margin = egui::Margin::same(8.0);

    // Always-visible, chunky scroll bars: a long page must never look cut off.
    let mut scroll = egui::style::ScrollStyle::solid();
    scroll.bar_width = 10.0;
    scroll.handle_min_length = 30.0;
    scroll.bar_inner_margin = 4.0;
    scroll.bar_outer_margin = 2.0;
    style.spacing.scroll = scroll;

    style.visuals.panel_fill = pal.bg;
    style.visuals.window_fill = pal.panel;
    style.visuals.window_stroke = Stroke::new(1.0_f32, pal.border);
    style.visuals.extreme_bg_color = pal.bg;
    style.visuals.faint_bg_color = pal.card2;
    style.visuals.override_text_color = Some(pal.text);
    style.visuals.hyperlink_color = pal.accent;

    let w = &mut style.visuals.widgets;
    w.noninteractive.bg_fill = pal.card;
    w.noninteractive.weak_bg_fill = pal.card;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.text);
    w.noninteractive.rounding = Rounding::same(RADIUS_SM);

    w.inactive.bg_fill = pal.card2;
    w.inactive.weak_bg_fill = pal.card2;
    w.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    w.inactive.fg_stroke = Stroke::new(1.0_f32, pal.text);
    w.inactive.rounding = Rounding::same(RADIUS_SM);

    w.hovered.bg_fill = pal.card2;
    w.hovered.weak_bg_fill = pal.border;
    w.hovered.bg_stroke = Stroke::new(1.0_f32, pal.accent.gamma_multiply(0.7));
    w.hovered.fg_stroke = Stroke::new(1.0_f32, pal.text);
    w.hovered.rounding = Rounding::same(RADIUS_SM);

    w.active.bg_fill = pal.accent;
    w.active.weak_bg_fill = pal.accent;
    w.active.bg_stroke = Stroke::new(1.0_f32, pal.accent);
    w.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    w.active.rounding = Rounding::same(RADIUS_SM);

    w.open.bg_fill = pal.card2;
    w.open.weak_bg_fill = pal.card2;
    w.open.bg_stroke = Stroke::new(1.0_f32, pal.accent.gamma_multiply(0.6));
    w.open.fg_stroke = Stroke::new(1.0_f32, pal.text);
    w.open.rounding = Rounding::same(RADIUS_SM);

    style.visuals.selection.bg_fill = pal.accent.gamma_multiply(0.45);
    style.visuals.selection.stroke = Stroke::new(1.0_f32, pal.text);
    style.visuals.window_rounding = Rounding::same(RADIUS_MD);
    style.visuals.menu_rounding = Rounding::same(RADIUS_SM);
    style.visuals.window_shadow = egui::epaint::Shadow {
        offset: Vec2::new(0.0, 6.0),
        blur: 18.0,
        spread: 0.0,
        color: Color32::from_black_alpha(60),
    };
    style.visuals.popup_shadow = style.visuals.window_shadow;

    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(TEXT_XS));
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(TEXT_BASE));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(TEXT_SM + 0.5));
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::proportional(TEXT_XL));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::monospace(TEXT_SM - 0.5));

    ctx.set_style_of(theme_slot, style);
}

/// The chat surface has its own colours, taken from the chat design this
/// rebuild was asked to follow: a quiet green-tinted dark room with one vivid
/// green for the sender and the send button. Everything else in the app keeps
/// the panel palette, so the two never mix on one screen.
#[derive(Clone, Copy)]
pub struct ChatSkin {
    pub bg: Color32,
    pub panel: Color32,
    pub panel2: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub send_bg: Color32,
    pub send_fg: Color32,
    pub warn: Color32,
}

impl ChatSkin {
    pub const fn dark() -> Self {
        Self {
            bg: Color32::from_rgb(0x0f, 0x14, 0x12),
            panel: Color32::from_rgb(0x16, 0x1d, 0x1a),
            panel2: Color32::from_rgb(0x1d, 0x26, 0x22),
            line: Color32::from_rgb(0x2a, 0x35, 0x30),
            text: Color32::from_rgb(0xe6, 0xec, 0xe9),
            muted: Color32::from_rgb(0x8f, 0xa1, 0x99),
            accent: Color32::from_rgb(0x22, 0xc5, 0x5e),
            send_bg: Color32::from_rgb(0x16, 0x65, 0x34),
            send_fg: Color32::from_rgb(0xf2, 0xff, 0xf6),
            warn: Color32::from_rgb(0xf5, 0x9e, 0x0b),
        }
    }

    pub const fn light() -> Self {
        Self {
            bg: Color32::from_rgb(0xf5, 0xf8, 0xf6),
            panel: Color32::from_rgb(0xff, 0xff, 0xff),
            panel2: Color32::from_rgb(0xec, 0xf2, 0xee),
            line: Color32::from_rgb(0xd6, 0xde, 0xd9),
            text: Color32::from_rgb(0x10, 0x20, 0x1a),
            muted: Color32::from_rgb(0x5c, 0x6b, 0x64),
            accent: Color32::from_rgb(0x16, 0xa3, 0x4a),
            send_bg: Color32::from_rgb(0x16, 0xa3, 0x4a),
            send_fg: Color32::from_rgb(0xff, 0xff, 0xff),
            warn: Color32::from_rgb(0xb4, 0x6f, 0x00),
        }
    }
}
