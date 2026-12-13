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
