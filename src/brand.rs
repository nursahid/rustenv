// The RustEnv mark.
//
// One shape is used three ways: drawn live in the window, rasterised into the
// icon files, and written out as an SVG. Everything is generated here so the
// project carries no third party logo.

use crate::model::Pal;
use egui::{pos2, Color32, Painter, Rect, Stroke};

const TOP: (u8, u8, u8) = (0x7c, 0x6c, 0xff);
const BOTTOM: (u8, u8, u8) = (0x44, 0x2c, 0xc4);
const INK: (u8, u8, u8) = (0xf7, 0xf8, 0xff);

// The glyph in the middle, as two strokes in a -1..1 box: a prompt chevron and
// the line you type on.
const CHEVRON: [(f32, f32); 3] = [(-0.40, -0.36), (-0.02, 0.0), (-0.40, 0.36)];
const BAR: [(f32, f32); 2] = [(-0.02, 0.56), (0.52, 0.56)];
const STROKE_W: f32 = 0.18;

fn rgba(t: (u8, u8, u8)) -> Color32 {
    Color32::from_rgb(t.0, t.1, t.2)
}

/// Draw the mark into a square rect.
pub fn mark(p: &Painter, rect: Rect, _pal: &Pal) {
    let side = rect.width().min(rect.height());
    let radius = egui::Rounding::same(side * 0.30);

    p.rect_filled(rect, radius, rgba(BOTTOM));
    // a lighter band across the top half stands in for the gradient
    let top = Rect::from_min_size(rect.min, egui::vec2(rect.width(), rect.height() * 0.52));
    p.rect_filled(
        top,
        egui::Rounding {
            nw: side * 0.30,
            ne: side * 0.30,
            sw: 0.0,
            se: 0.0,
        },
        rgba(TOP),
    );

    let c = rect.center();
    let half = side * 0.5;
    let w = (STROKE_W * half).max(1.4);
    let ink = Stroke::new(w, rgba(INK));
    let at = |x: f32, y: f32| pos2(c.x + x * half, c.y + y * half);
    p.line_segment([at(CHEVRON[0].0, CHEVRON[0].1), at(CHEVRON[1].0, CHEVRON[1].1)], ink);
    p.line_segment([at(CHEVRON[1].0, CHEVRON[1].1), at(CHEVRON[2].0, CHEVRON[2].1)], ink);
    p.line_segment([at(BAR[0].0, BAR[0].1), at(BAR[1].0, BAR[1].1)], ink);
}

// ---------------------------------------------------------------------------
// Rasterising
// ---------------------------------------------------------------------------

fn round_box_dist(x: f32, y: f32, half: f32, radius: f32) -> f32 {
    let qx = x.abs() - (half - radius);
    let qy = y.abs() - (half - radius);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - radius
}

fn seg_dist(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let vx = b.0 - a.0;
    let vy = b.1 - a.1;
    let wx = x - a.0;
    let wy = y - a.1;
    let len2 = vx * vx + vy * vy;
    let t = if len2 <= f32::EPSILON {
        0.0
    } else {
        ((wx * vx + wy * vy) / len2).clamp(0.0, 1.0)
    };
    let dx = wx - vx * t;
    let dy = wy - vy * t;
    (dx * dx + dy * dy).sqrt()
}

/// Render the mark at `size` by `size` pixels as straight RGBA.
pub fn raster(size: u32) -> Vec<u8> {
    let n = size as f32;
    let half = n * 0.5;
    let mut px = vec![0u8; (size * size * 4) as usize];

    for j in 0..size {
        for i in 0..size {
            // sample at the pixel centre, in the -1..1 space of the glyph
            let sx = (i as f32 + 0.5 - half) / half;
            let sy = (j as f32 + 0.5 - half) / half;

            let d_box = round_box_dist(sx, sy, 1.0, 0.34);
            let a_box = (0.5 - d_box * half).clamp(0.0, 1.0);
            if a_box <= 0.001 {
                continue;
            }

            // vertical gradient
            let t = ((sy + 1.0) * 0.5).clamp(0.0, 1.0);
            let mut r = TOP.0 as f32 + (BOTTOM.0 as f32 - TOP.0 as f32) * t;
            let mut g = TOP.1 as f32 + (BOTTOM.1 as f32 - TOP.1 as f32) * t;
            let mut b = TOP.2 as f32 + (BOTTOM.2 as f32 - TOP.2 as f32) * t;

            let d_glyph = seg_dist(sx, sy, CHEVRON[0], CHEVRON[1])
                .min(seg_dist(sx, sy, CHEVRON[1], CHEVRON[2]))
                .min(seg_dist(sx, sy, BAR[0], BAR[1]))
                - STROKE_W * 0.5;
            let a_glyph = (0.5 - d_glyph * half).clamp(0.0, 1.0);
            if a_glyph > 0.001 {
                r += (INK.0 as f32 - r) * a_glyph;
                g += (INK.1 as f32 - g) * a_glyph;
                b += (INK.2 as f32 - b) * a_glyph;
            }

            let o = ((j * size + i) * 4) as usize;
            px[o] = r as u8;
            px[o + 1] = g as u8;
            px[o + 2] = b as u8;
            px[o + 3] = (a_box * 255.0) as u8;
        }
    }
    px
}

fn png_bytes(size: u32) -> Result<Vec<u8>, String> {
    use image::codecs::png::PngEncoder;
    use image::ImageEncoder;
    let data = raster(size);
    let mut out = Vec::new();
    PngEncoder::new(&mut out)
        .write_image(&data, size, size, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

/// Build a Windows icon file out of PNG pictures, one per size.
fn ico_bytes(sizes: &[u32]) -> Result<Vec<u8>, String> {
    let pictures: Vec<(u32, Vec<u8>)> = sizes
        .iter()
        .map(|s| png_bytes(*s).map(|b| (*s, b)))
        .collect::<Result<_, _>>()?;

    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // a picture, not a cursor
    out.extend_from_slice(&(pictures.len() as u16).to_le_bytes());

    let mut offset = 6 + 16 * pictures.len() as u32;
    for (size, bytes) in &pictures {
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        out.push(dim); // width
        out.push(dim); // height
        out.push(0); // no palette
        out.push(0); // reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // colours planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += bytes.len() as u32;
    }
    for (_, bytes) in &pictures {
        out.extend_from_slice(bytes);
    }
    Ok(out)
}

fn svg_text() -> String {
    let mut s = String::new();
    s.push_str(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\" width=\"512\" height=\"512\">\n",
    );
    s.push_str("  <defs><linearGradient id=\"g\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\">\n");
    s.push_str("    <stop offset=\"0\" stop-color=\"#7c6cff\"/>\n");
    s.push_str("    <stop offset=\"1\" stop-color=\"#442cc4\"/>\n");
    s.push_str("  </linearGradient></defs>\n");
    s.push_str("  <rect x=\"0\" y=\"0\" width=\"512\" height=\"512\" rx=\"160\" fill=\"url(#g)\"/>\n");
    s.push_str("  <g fill=\"none\" stroke=\"#f7f8ff\" stroke-width=\"46\" stroke-linecap=\"round\" stroke-linejoin=\"round\">\n");
    s.push_str("    <path d=\"M154 164 L250 256 L154 348\"/>\n");
    s.push_str("    <path d=\"M250 399 L389 399\"/>\n");
    s.push_str("  </g>\n");
    s.push_str("</svg>\n");
    s
}

/// Write the icon set into `dir` and return what was written.
pub fn write_assets(dir: &std::path::Path) -> Result<Vec<String>, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut made: Vec<String> = Vec::new();

    let files: [(&str, Vec<u8>); 3] = [
        ("logo.png", png_bytes(512)?),
        ("icon.png", png_bytes(256)?),
        ("favicon.png", png_bytes(32)?),
    ];
    for (name, bytes) in files {
        let path = dir.join(name);
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {}", name, e))?;
        made.push(name.to_string());
    }

    let app_icon = ico_bytes(&[16, 32, 48, 64, 128, 256])?;
    std::fs::write(dir.join("icon.ico"), app_icon).map_err(|e| e.to_string())?;
    made.push("icon.ico".to_string());

    let fav = ico_bytes(&[16, 32, 48])?;
    std::fs::write(dir.join("favicon.ico"), fav).map_err(|e| e.to_string())?;
    made.push("favicon.ico".to_string());

    std::fs::write(dir.join("logo.svg"), svg_text()).map_err(|e| e.to_string())?;
    made.push("logo.svg".to_string());

    Ok(made)
}
