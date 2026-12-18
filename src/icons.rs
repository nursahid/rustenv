// Pictograms.
//
// A desktop window cannot load an icon web font, so the shapes an icon font
// would supply are drawn here as small vector strokes instead. They stay sharp
// at any size and follow the accent colour of whatever they sit on.

use crate::model::Group;
use egui::{pos2, Color32, Painter, Pos2, Rect, Shape, Stroke};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Globe,
    Database,
    Code,
    Stack,
    Search,
    Folder,
    Mail,
    Bucket,
    Link,
    Grid,
    Cube,
    Spark,
    Chip,
    Gear,
    Wrench,
}

pub fn for_group(group: Group) -> Kind {
    match group {
        Group::Web => Kind::Globe,
        Group::Db => Kind::Database,
        Group::Lang => Kind::Code,
        Group::Cache => Kind::Stack,
        Group::Search => Kind::Search,
        Group::Dns => Kind::Globe,
        Group::Ftp => Kind::Folder,
        Group::Mail => Kind::Mail,
        Group::Storage => Kind::Bucket,
        Group::Tunnel => Kind::Link,
        Group::Governance => Kind::Grid,
        Group::Container => Kind::Cube,
        Group::AiCode => Kind::Spark,
        Group::Ai => Kind::Chip,
        Group::Other => Kind::Gear,
    }
}

fn at(c: Pos2, r: f32, x: f32, y: f32) -> Pos2 {
    pos2(c.x + x * r, c.y + y * r)
}

pub fn paint(p: &Painter, rect: Rect, kind: Kind, color: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.5;
    let sw = (r * 0.16).max(1.1);
    let s = Stroke::new(sw, color);

    match kind {
        Kind::Globe => {
            p.circle_stroke(c, r * 0.82, s);
            p.line_segment([at(c, r, -0.82, 0.0), at(c, r, 0.82, 0.0)], s);
            p.line_segment([at(c, r, 0.0, -0.82), at(c, r, 0.0, 0.82)], s);
        }
        Kind::Database => {
            let w = r * 0.78;
            for (i, y) in [-0.5f32, 0.0, 0.5].iter().enumerate() {
                let rr = Rect::from_center_size(at(c, r, 0.0, *y), egui::Vec2::new(w * 2.0, r * 0.42));
                if i == 0 {
                    p.rect_filled(rr, egui::Rounding::same(3.0), color.gamma_multiply(0.35));
                }
                p.rect_stroke(rr, egui::Rounding::same(3.0), s);
            }
        }
        Kind::Code => {
            p.line_segment([at(c, r, -0.55, -0.45), at(c, r, -0.1, 0.0)], s);
            p.line_segment([at(c, r, -0.1, 0.0), at(c, r, -0.55, 0.45)], s);
            p.line_segment([at(c, r, 0.18, -0.5), at(c, r, 0.62, 0.0)], s);
            p.line_segment([at(c, r, 0.62, 0.0), at(c, r, 0.18, 0.5)], s);
        }
        Kind::Stack => {
            for (i, y) in [-0.52f32, 0.0, 0.52].iter().enumerate() {
                let w = 0.86 - i as f32 * 0.12;
                let rr = Rect::from_center_size(at(c, r, 0.0, *y), egui::Vec2::new(r * 2.0 * w, r * 0.34));
                p.rect_stroke(rr, egui::Rounding::same(4.0), s);
            }
        }
        Kind::Search => {
            p.circle_stroke(at(c, r, -0.15, -0.15), r * 0.55, s);
            p.line_segment([at(c, r, 0.28, 0.28), at(c, r, 0.78, 0.78)], s);
        }
        Kind::Folder => {
            let rr = Rect::from_min_max(at(c, r, -0.8, -0.42), at(c, r, 0.8, 0.6));
            p.rect_stroke(rr, egui::Rounding::same(3.0), s);
            p.line_segment([at(c, r, -0.8, -0.42), at(c, r, -0.8, -0.7)], s);
            p.line_segment([at(c, r, -0.8, -0.7), at(c, r, -0.25, -0.7)], s);
            p.line_segment([at(c, r, -0.25, -0.7), at(c, r, -0.1, -0.42)], s);
        }
        Kind::Mail => {
            let rr = Rect::from_min_max(at(c, r, -0.8, -0.52), at(c, r, 0.8, 0.52));
            p.rect_stroke(rr, egui::Rounding::same(3.0), s);
            p.line_segment([at(c, r, -0.8, -0.52), at(c, r, 0.0, 0.08)], s);
            p.line_segment([at(c, r, 0.8, -0.52), at(c, r, 0.0, 0.08)], s);
        }
        Kind::Bucket => {
            p.add(Shape::closed_line(
                vec![
                    at(c, r, -0.72, -0.6),
                    at(c, r, 0.72, -0.6),
                    at(c, r, 0.5, 0.62),
                    at(c, r, -0.5, 0.62),
                ],
                s,
            ));
            p.line_segment([at(c, r, -0.72, -0.6), at(c, r, 0.72, -0.6)], s);
        }
        Kind::Link => {
            p.circle_stroke(at(c, r, -0.45, 0.0), r * 0.32, s);
            p.circle_stroke(at(c, r, 0.45, 0.0), r * 0.32, s);
            p.line_segment([at(c, r, -0.13, 0.0), at(c, r, 0.13, 0.0)], s);
        }
        Kind::Grid => {
            for (x, y) in [(-0.42f32, -0.42f32), (0.42, -0.42), (-0.42, 0.42), (0.42, 0.42)] {
                let rr = Rect::from_center_size(at(c, r, x, y), egui::Vec2::splat(r * 0.62));
                p.rect_stroke(rr, egui::Rounding::same(2.0), s);
            }
        }
        Kind::Cube => {
            p.add(Shape::closed_line(
                vec![
                    at(c, r, 0.0, -0.78),
                    at(c, r, 0.72, -0.38),
                    at(c, r, 0.72, 0.38),
                    at(c, r, 0.0, 0.78),
                    at(c, r, -0.72, 0.38),
                    at(c, r, -0.72, -0.38),
                ],
                s,
            ));
            p.line_segment([at(c, r, 0.0, -0.78), at(c, r, 0.0, 0.0)], s);
            p.line_segment([at(c, r, 0.0, 0.0), at(c, r, -0.72, -0.38)], s);
            p.line_segment([at(c, r, 0.0, 0.0), at(c, r, 0.72, -0.38)], s);
        }
        Kind::Spark => {
            p.add(Shape::convex_polygon(
                vec![
                    at(c, r, 0.0, -0.85),
                    at(c, r, 0.22, -0.22),
                    at(c, r, 0.85, 0.0),
                    at(c, r, 0.22, 0.22),
                    at(c, r, 0.0, 0.85),
                    at(c, r, -0.22, 0.22),
                    at(c, r, -0.85, 0.0),
                    at(c, r, -0.22, -0.22),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Kind::Chip => {
            let rr = Rect::from_center_size(c, egui::Vec2::splat(r * 1.15));
            p.rect_stroke(rr, egui::Rounding::same(3.0), s);
            let inner = Rect::from_center_size(c, egui::Vec2::splat(r * 0.5));
            p.rect_stroke(inner, egui::Rounding::same(2.0), s);
            for k in [-0.6f32, 0.0, 0.6] {
                p.line_segment([at(c, r, k, -0.58), at(c, r, k, -0.9)], s);
                p.line_segment([at(c, r, k, 0.58), at(c, r, k, 0.9)], s);
            }
        }
        Kind::Gear => {
            p.circle_stroke(c, r * 0.45, s);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let (sin, cos) = a.sin_cos();
                p.line_segment(
                    [at(c, r, cos * 0.6, sin * 0.6), at(c, r, cos * 0.9, sin * 0.9)],
                    s,
                );
            }
        }
        Kind::Wrench => {
            // an open-ended spanner: a handle rising to a jaw with a notch
            p.add(Shape::closed_line(
                vec![
                    at(c, r, -0.82, 0.52),
                    at(c, r, 0.02, -0.28),
                    at(c, r, -0.20, -0.50),
                    at(c, r, 0.26, -0.86),
                    at(c, r, 0.86, -0.26),
                    at(c, r, 0.50, 0.20),
                    at(c, r, 0.28, -0.02),
                    at(c, r, -0.56, 0.82),
                ],
                s,
            ));
        }
    }
}

/// Paint the dedicated brand/service icon using embedded FontAwesome 6 Brands,
/// FontAwesome 6 Solid, or custom geometric vector marks (Nginx, Caddy, Ollama, llama.cpp).
pub fn paint_service(p: &Painter, rect: Rect, svc_id: &str, group: Group, color: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.5;
    let sw = (r * 0.16).max(1.2);
    let s = Stroke::new(sw, color);

    // 1. Custom vector marks for flagship services without a FontAwesome Brands glyph.
    match svc_id {
        "nginx" => {
            // Iconic Nginx hexagon + N
            p.add(Shape::closed_line(
                vec![
                    at(c, r, 0.0, -0.88),
                    at(c, r, 0.78, -0.44),
                    at(c, r, 0.78, 0.44),
                    at(c, r, 0.0, 0.88),
                    at(c, r, -0.78, 0.44),
                    at(c, r, -0.78, -0.44),
                ],
                s,
            ));
            p.line_segment([at(c, r, -0.34, 0.42), at(c, r, -0.34, -0.42)], s);
            p.line_segment([at(c, r, -0.34, -0.42), at(c, r, 0.34, 0.42)], s);
            p.line_segment([at(c, r, 0.34, 0.42), at(c, r, 0.34, -0.42)], s);
            return;
        }
        "caddy" => {
            // Iconic Caddy HTTPS lock-shield
            let body = Rect::from_min_max(at(c, r, -0.58, -0.08), at(c, r, 0.58, 0.72));
            p.rect_stroke(body, egui::Rounding::same(2.5), s);
            p.line_segment([at(c, r, -0.34, -0.08), at(c, r, -0.34, -0.48)], s);
            p.line_segment([at(c, r, 0.34, -0.08), at(c, r, 0.34, -0.48)], s);
            p.line_segment([at(c, r, -0.34, -0.48), at(c, r, 0.34, -0.48)], s);
            p.circle_filled(at(c, r, 0.0, 0.32), r * 0.14, color);
            return;
        }
        "ollama" => {
            // Minimalist Ollama llama ears + head mark
            p.circle_stroke(at(c, r, 0.0, 0.2), r * 0.52, s);
            p.line_segment([at(c, r, -0.34, -0.18), at(c, r, -0.42, -0.82)], s);
            p.line_segment([at(c, r, -0.42, -0.82), at(c, r, -0.12, -0.28)], s);
            p.line_segment([at(c, r, 0.34, -0.18), at(c, r, 0.42, -0.82)], s);
            p.line_segment([at(c, r, 0.42, -0.82), at(c, r, 0.12, -0.28)], s);
            p.circle_filled(at(c, r, -0.18, 0.16), r * 0.1, color);
            p.circle_filled(at(c, r, 0.18, 0.16), r * 0.1, color);
            return;
        }
        "llamacpp" => {
            // Minimalist llama.cpp neural-node triangle + pulse
            p.circle_filled(at(c, r, 0.0, -0.62), r * 0.18, color);
            p.circle_filled(at(c, r, -0.6, 0.52), r * 0.18, color);
            p.circle_filled(at(c, r, 0.6, 0.52), r * 0.18, color);
            p.line_segment([at(c, r, 0.0, -0.62), at(c, r, -0.6, 0.52)], s);
            p.line_segment([at(c, r, 0.0, -0.62), at(c, r, 0.6, 0.52)], s);
            p.line_segment([at(c, r, -0.6, 0.52), at(c, r, 0.6, 0.52)], s);
            return;
        }
        _ => {}
    }

    // 2. FontAwesome 6 Free Brands glyphs (`fa-brands-400.ttf`).
    let brand_glyph: Option<&str> = match svc_id {
        "php" => Some("\u{f457}"),        // fa-php
        "node" => Some("\u{f3d3}"),       // fa-node-js
        "python" => Some("\u{f3e2}"),     // fa-python
        "golang" => Some("\u{e40f}"),     // fa-golang
        "java" => Some("\u{f4e4}"),       // fa-java
        "rust" => Some("\u{e07a}"),       // fa-rust
        "flutter" => Some("\u{e694}"),    // fa-flutter
        "git" => Some("\u{f841}"),        // fa-git-alt
        "podman" => Some("\u{f395}"),     // fa-docker
        "cloudflared" => Some("\u{e07d}"),// fa-cloudflare
        "dotnet" => Some("\u{f3ca}"),     // fa-microsoft
        "copilotcli" => Some("\u{f09b}"), // fa-github
        _ => None,
    };
    if let Some(glyph) = brand_glyph {
        let size = (rect.height() * 0.88).max(12.0);
        p.text(
            c,
            egui::Align2::CENTER_CENTER,
            glyph,
            egui::FontId::new(size, egui::FontFamily::Name("fa-brands".into())),
            color,
        );
        return;
    }

    // 3. FontAwesome 6 Free Solid glyphs (`fa-solid-900.ttf`) per service.
    let solid_glyph: Option<&str> = match svc_id {
        "apache" => Some("\u{f52d}"),        // fa-feather-pointed
        "frankenphp" | "bun" => Some("\u{f0e7}"), // fa-bolt
        "mysql" | "mariadb" | "postgresql" | "clickhouse" => Some("\u{f1c0}"), // fa-database
        "mongodb" => Some("\u{f06c}"),       // fa-leaf
        "ruby" => Some("\u{f3a5}"),          // fa-gem
        "deno" => Some("\u{f121}"),          // fa-code
        "gradle" => Some("\u{f1b2}"),        // fa-cube
        "redis" => Some("\u{f5fd}"),         // fa-layer-group
        "memcached" => Some("\u{f538}"),     // fa-memory
        "rabbitmq" => Some("\u{f0e8}"),      // fa-sitemap
        "elasticsearch" | "meilisearch" | "typesense" | "zincsearch" => Some("\u{f002}"), // fa-magnifying-glass
        "dns" => Some("\u{f0ac}"),           // fa-globe
        "ftpsrv" => Some("\u{f07c}"),        // fa-folder-open
        "mailpit" => Some("\u{f0e0}"),       // fa-envelope
        "minio" => Some("\u{f1b3}"),         // fa-cubes
        "consul" => Some("\u{f6ff}"),        // fa-network-wired
        "n8n" => Some("\u{f126}"),           // fa-code-branch
        "aichat" => Some("\u{f4ad}"),        // fa-comment-dots
        "claudecode" | "opencode" | "codex" => Some("\u{f120}"), // fa-terminal
        "antigravity" | "hermes" | "openclaw" => Some("\u{f544}"), // fa-robot
        _ => None,
    };
    if let Some(glyph) = solid_glyph {
        let size = (rect.height() * 0.84).max(12.0);
        p.text(
            c,
            egui::Align2::CENTER_CENTER,
            glyph,
            egui::FontId::new(size, egui::FontFamily::Name("fa-solid".into())),
            color,
        );
        return;
    }

    paint(p, rect, for_group(group), color);
}
