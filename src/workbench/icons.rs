//! Small vector icons drawn with the painter (Ferrite's own shapes; no icon font is copied).

use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Files,
    Search,
    Scm,
    Debug,
    Extensions,
    Gear,
    Account,
    ChevronRight,
    ChevronDown,
    Close,
    Dot,
    Plus,
    Minus,
    Discard,
    Refresh,
    Play,
    Stop,
    StepOver,
    StepInto,
    StepOut,
    Pause,
    Trash,
    Split,
    Check,
    Error,
    Warning,
    Info,
    Bell,
    Branch,
    Sync,
    Remote,
    Maximize,
    NewFile,
    NewFolder,
    Collapse,
}

pub fn paint(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let u = s / 16.0;
    let st = Stroke::new((1.4 * u).max(1.0), color);
    let line = |a: Pos2, b: Pos2| p.line_segment([a, b], st);
    let at = |x: f32, y: f32| pos2(c.x + x * u, c.y + y * u);
    match icon {
        Icon::Files => {
            p.rect_stroke(Rect::from_min_max(at(-5.0, -6.0), at(3.0, 7.0)), 1.0, st, eframe::egui::StrokeKind::Middle);
            line(at(-2.0, -6.0), at(-2.0, -8.0));
            line(at(-2.0, -8.0), at(6.0, -8.0));
            line(at(6.0, -8.0), at(6.0, 4.0));
            line(at(6.0, 4.0), at(3.0, 4.0));
        }
        Icon::Search => {
            p.circle_stroke(at(-1.5, -1.5), 5.0 * u, st);
            line(at(2.2, 2.2), at(7.0, 7.0));
        }
        Icon::Scm | Icon::Branch => {
            p.circle_stroke(at(-4.0, -6.0), 1.8 * u, st);
            p.circle_stroke(at(-4.0, 6.0), 1.8 * u, st);
            p.circle_stroke(at(4.0, -3.0), 1.8 * u, st);
            line(at(-4.0, -4.2), at(-4.0, 4.2));
            line(at(4.0, -1.2), at(-3.0, 4.0));
        }
        Icon::Debug => {
            p.add(Shape::convex_polygon(vec![at(-5.0, -7.0), at(6.0, 0.0), at(-5.0, 7.0)], Color32::TRANSPARENT, st));
            p.circle_filled(at(3.5, 5.0), 2.8 * u, color);
        }
        Icon::Extensions => {
            let sq = |x: f32, y: f32| Rect::from_min_size(at(x, y), vec2(5.5 * u, 5.5 * u));
            for r in [sq(-7.0, -1.0), sq(-1.0, -1.0), sq(-7.0, 5.0 - 11.0 + 5.0), sq(1.0, -8.0)] {
                p.rect_stroke(r, 0.5, st, eframe::egui::StrokeKind::Middle);
            }
        }
        Icon::Gear => {
            p.circle_stroke(c, 3.0 * u, st);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let (sn, cs) = a.sin_cos();
                line(pos2(c.x + cs * 5.0 * u, c.y + sn * 5.0 * u), pos2(c.x + cs * 7.0 * u, c.y + sn * 7.0 * u));
            }
            p.circle_stroke(c, 5.2 * u, st);
        }
        Icon::Account => {
            p.circle_stroke(at(0.0, -3.0), 3.5 * u, st);
            p.add(Shape::line(vec![at(-7.0, 8.0), at(-5.0, 3.0), at(5.0, 3.0), at(7.0, 8.0)], st));
        }
        Icon::ChevronRight => {
            p.add(Shape::line(vec![at(-2.0, -4.0), at(2.0, 0.0), at(-2.0, 4.0)], st));
        }
        Icon::ChevronDown => {
            p.add(Shape::line(vec![at(-4.0, -2.0), at(0.0, 2.0), at(4.0, -2.0)], st));
        }
        Icon::Close => {
            line(at(-4.0, -4.0), at(4.0, 4.0));
            line(at(4.0, -4.0), at(-4.0, 4.0));
        }
        Icon::Dot => {
            p.circle_filled(c, 4.0 * u, color);
        }
        Icon::Plus => {
            line(at(-5.0, 0.0), at(5.0, 0.0));
            line(at(0.0, -5.0), at(0.0, 5.0));
        }
        Icon::Minus => {
            line(at(-5.0, 0.0), at(5.0, 0.0));
        }
        Icon::Discard => {
            p.add(Shape::line(vec![at(-5.0, -3.0), at(3.0, -3.0), at(6.0, 0.0), at(3.0, 5.0), at(-3.0, 5.0)], st));
            p.add(Shape::line(vec![at(-2.0, -6.0), at(-5.0, -3.0), at(-2.0, 0.0)], st));
        }
        Icon::Refresh | Icon::Sync => {
            let pts: Vec<Pos2> = (0..=20).map(|i| {
                let a = 0.6 + i as f32 / 20.0 * 5.0;
                pos2(c.x + a.cos() * 5.5 * u, c.y + a.sin() * 5.5 * u)
            }).collect();
            let end = *pts.last().unwrap();
            p.add(Shape::line(pts, st));
            line(end, pos2(end.x + 3.0 * u, end.y - 0.5 * u));
            line(end, pos2(end.x + 0.5 * u, end.y + 3.0 * u));
        }
        Icon::Play => {
            p.add(Shape::convex_polygon(vec![at(-4.0, -6.0), at(6.0, 0.0), at(-4.0, 6.0)], color, Stroke::NONE));
        }
        Icon::Stop => {
            p.rect_filled(Rect::from_center_size(c, vec2(10.0 * u, 10.0 * u)), 1.0, color);
        }
        Icon::Pause => {
            p.rect_filled(Rect::from_min_max(at(-5.0, -6.0), at(-1.5, 6.0)), 0.0, color);
            p.rect_filled(Rect::from_min_max(at(1.5, -6.0), at(5.0, 6.0)), 0.0, color);
        }
        Icon::StepOver => {
            p.add(Shape::line(vec![at(-6.0, 0.0), at(-4.0, -5.0), at(4.0, -5.0), at(6.0, 0.0)], st));
            line(at(6.0, 0.0), at(3.0, -1.0));
            p.circle_filled(at(0.0, 5.0), 2.0 * u, color);
        }
        Icon::StepInto => {
            line(at(0.0, -7.0), at(0.0, 1.0));
            p.add(Shape::line(vec![at(-3.0, -2.0), at(0.0, 1.0), at(3.0, -2.0)], st));
            p.circle_filled(at(0.0, 5.5), 2.0 * u, color);
        }
        Icon::StepOut => {
            line(at(0.0, 1.0), at(0.0, -7.0));
            p.add(Shape::line(vec![at(-3.0, -4.0), at(0.0, -7.0), at(3.0, -4.0)], st));
            p.circle_filled(at(0.0, 5.5), 2.0 * u, color);
        }
        Icon::Trash => {
            p.rect_stroke(Rect::from_min_max(at(-4.0, -4.0), at(4.0, 7.0)), 1.0, st, eframe::egui::StrokeKind::Middle);
            line(at(-6.0, -4.0), at(6.0, -4.0));
            line(at(-2.0, -6.0), at(2.0, -6.0));
        }
        Icon::Split => {
            p.rect_stroke(Rect::from_min_max(at(-7.0, -6.0), at(7.0, 6.0)), 1.0, st, eframe::egui::StrokeKind::Middle);
            line(at(0.0, -6.0), at(0.0, 6.0));
        }
        Icon::Check => {
            p.add(Shape::line(vec![at(-6.0, 0.0), at(-2.0, 4.0), at(6.0, -5.0)], st));
        }
        Icon::Error => {
            p.circle_stroke(c, 6.0 * u, st);
            line(at(-3.0, -3.0), at(3.0, 3.0));
            line(at(3.0, -3.0), at(-3.0, 3.0));
        }
        Icon::Warning => {
            p.add(Shape::convex_polygon(vec![at(0.0, -7.0), at(7.0, 6.0), at(-7.0, 6.0)], Color32::TRANSPARENT, st));
            line(at(0.0, -3.0), at(0.0, 2.0));
            p.circle_filled(at(0.0, 4.0), 0.8 * u, color);
        }
        Icon::Info => {
            p.circle_stroke(c, 6.0 * u, st);
            line(at(0.0, -1.0), at(0.0, 4.0));
            p.circle_filled(at(0.0, -3.5), 0.8 * u, color);
        }
        Icon::Bell => {
            p.add(Shape::line(vec![at(-6.0, 4.0), at(-4.0, 2.0), at(-4.0, -3.0), at(0.0, -6.0), at(4.0, -3.0), at(4.0, 2.0), at(6.0, 4.0), at(-6.0, 4.0)], st));
            line(at(-1.5, 6.0), at(1.5, 6.0));
        }
        Icon::Remote => {
            p.add(Shape::line(vec![at(-6.0, -1.0), at(-2.0, -5.0)], st));
            p.add(Shape::line(vec![at(-6.0, -1.0), at(-2.0, 3.0)], st));
            p.add(Shape::line(vec![at(6.0, 1.0), at(2.0, -3.0)], st));
            p.add(Shape::line(vec![at(6.0, 1.0), at(2.0, 5.0)], st));
        }
        Icon::Maximize => {
            p.add(Shape::line(vec![at(-5.0, 3.0), at(0.0, -2.0), at(5.0, 3.0)], st));
        }
        Icon::NewFile => {
            p.rect_stroke(Rect::from_min_max(at(-5.0, -7.0), at(3.0, 7.0)), 1.0, st, eframe::egui::StrokeKind::Middle);
            line(at(4.0, 3.0), at(8.0, 3.0));
            line(at(6.0, 1.0), at(6.0, 5.0));
        }
        Icon::NewFolder => {
            p.add(Shape::line(vec![at(-7.0, -5.0), at(-2.0, -5.0), at(0.0, -3.0), at(6.0, -3.0), at(6.0, 1.0)], st));
            p.add(Shape::line(vec![at(-7.0, -5.0), at(-7.0, 6.0), at(2.0, 6.0)], st));
            line(at(4.0, 4.0), at(8.0, 4.0));
            line(at(6.0, 2.0), at(6.0, 6.0));
        }
        Icon::Collapse => {
            p.rect_stroke(Rect::from_min_max(at(-6.0, -6.0), at(6.0, 6.0)), 1.0, st, eframe::egui::StrokeKind::Middle);
            line(at(-3.0, 0.0), at(3.0, 0.0));
        }
    }
}

/// A small colored file badge by language (in place of an icon theme).
pub fn file_color(name: &str) -> Color32 {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "rs" => Color32::from_rgb(0xde, 0x8a, 0x5a),
        "ts" | "tsx" => Color32::from_rgb(0x51, 0x9a, 0xba),
        "js" | "jsx" | "mjs" => Color32::from_rgb(0xcb, 0xcb, 0x41),
        "py" => Color32::from_rgb(0x51, 0x9a, 0xba),
        "json" | "jsonc" => Color32::from_rgb(0xcb, 0xcb, 0x41),
        "md" => Color32::from_rgb(0x51, 0x9a, 0xba),
        "toml" | "yaml" | "yml" | "ini" => Color32::from_rgb(0x6d, 0x80, 0x86),
        "html" | "xml" => Color32::from_rgb(0xe3, 0x79, 0x33),
        "css" | "scss" => Color32::from_rgb(0x51, 0x9a, 0xba),
        "go" => Color32::from_rgb(0x51, 0x9a, 0xba),
        "c" | "h" | "cpp" | "hpp" | "cc" => Color32::from_rgb(0xa0, 0x74, 0xc4),
        "lock" => Color32::from_rgb(0x8d, 0xc1, 0x49),
        _ => Color32::from_rgb(0x8c, 0x8c, 0x8c),
    }
}
