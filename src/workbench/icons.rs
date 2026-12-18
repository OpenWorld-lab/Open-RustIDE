//! Small vector icons drawn with the painter (Open RustIDE's own shapes; no icon font is copied).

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
    Sync,
    Remote,
    Maximize,
    NewFile,
    NewFolder,
    Collapse,
    ArrowLeft,
    ArrowRight,
    PanelBottom,
    PanelLeft,
    SymFunction,
    SymType,
    SymModule,
    SymConstant,
    SymHeading,
}

/// The Lucide icon drawn for each UI icon.
fn lucide(icon: Icon) -> Option<&'static str> {
    Some(match icon {
        Icon::Files => "files",
        Icon::Search => "search",
        Icon::Scm => "git-branch",
        Icon::Debug => "bug-play",
        Icon::Extensions => "blocks",
        Icon::Gear => "settings",
        Icon::Account => "circle-user",
        Icon::ChevronRight => "chevron-right",
        Icon::ChevronDown => "chevron-down",
        Icon::Close => "x",
        Icon::Dot => "circle-small",
        Icon::Plus => "plus",
        Icon::Minus => "minus",
        Icon::Discard => "undo-2",
        Icon::Refresh => "refresh-cw",
        Icon::Play => "play",
        Icon::Stop => "square",
        Icon::StepOver => "redo-dot",
        Icon::StepInto => "arrow-down-to-dot",
        Icon::StepOut => "arrow-up-from-dot",
        Icon::Pause => "pause",
        Icon::Trash => "trash-2",
        Icon::Split => "columns-2",
        Icon::Check => "check",
        Icon::Error => "circle-x",
        Icon::Warning => "triangle-alert",
        Icon::Info => "info",
        Icon::Sync => "refresh-ccw",
        Icon::Remote => "unplug",
        Icon::Maximize => "maximize-2",
        Icon::NewFile => "file-plus",
        Icon::NewFolder => "folder-plus",
        Icon::Collapse => "copy-minus",
        Icon::ArrowLeft => "arrow-left",
        Icon::ArrowRight => "arrow-right",
        Icon::PanelBottom => "panel-bottom",
        Icon::PanelLeft => "panel-left",
        Icon::SymFunction => "square-function",
        Icon::SymType => "box",
        Icon::SymModule => "braces",
        Icon::SymConstant => "variable",
        Icon::SymHeading => "hash",
    })
}

macro_rules! ui_icons {
    ($($n:literal),* $(,)?) => {
        static UI_ICONS: &[(&str, &[u8])] = &[$(($n, include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icons/ui/", $n, ".svg")))),*];
    };
}
ui_icons!(
    "files",
    "search",
    "git-branch",
    "bug-play",
    "blocks",
    "settings",
    "circle-user",
    "chevron-right",
    "chevron-down",
    "x",
    "circle-small",
    "plus",
    "minus",
    "undo-2",
    "refresh-cw",
    "play",
    "square",
    "redo-dot",
    "arrow-down-to-dot",
    "arrow-up-from-dot",
    "pause",
    "trash-2",
    "columns-2",
    "check",
    "circle-x",
    "triangle-alert",
    "info",
    "refresh-ccw",
    "unplug",
    "maximize-2",
    "file-plus",
    "folder-plus",
    "copy-minus",
    "arrow-left",
    "arrow-right",
    "panel-bottom",
    "panel-left",
    "square-function",
    "box",
    "braces",
    "variable",
    "hash",
);

thread_local! {
    /// Rasterized icons by (key, pixel size). Textures are white for UI icons and tinted when drawn.
    static TEXTURES: std::cell::RefCell<std::collections::HashMap<(String, u32), Option<eframe::egui::TextureHandle>>> = Default::default();
}

/// Turns an SVG into pixels with resvg. UI icons are recolored white (tinted when drawn) and
/// drawn with a slightly thinner stroke, which reads better at 14 to 24 px.
fn rasterize(bytes: &[u8], px: u32, ui_icon: bool) -> Option<eframe::egui::ColorImage> {
    let data: Vec<u8> = if ui_icon {
        String::from_utf8_lossy(bytes).replace("currentColor", "#ffffff").replace("stroke-width=\"2\"", "stroke-width=\"1.75\"").into_bytes()
    } else {
        bytes.to_vec()
    };
    let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default()).ok()?;
    let mut pm = resvg::tiny_skia::Pixmap::new(px, px)?;
    let s = tree.size();
    let k = px as f32 / s.width().max(s.height());
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(k, k), &mut pm.as_mut());
    Some(eframe::egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], pm.data()))
}

/// Draws an SVG icon centred in `rect`, rasterized once per size. False if it could not be drawn.
fn draw_svg(p: &Painter, rect: Rect, key: &str, bytes: &[u8], tint: Color32, ui_icon: bool) -> bool {
    let ppp = p.ctx().pixels_per_point();
    let side = rect.width().min(rect.height());
    let px = (side * ppp).round().max(4.0) as u32;
    let tex = TEXTURES.with(|t| {
        t.borrow_mut()
            .entry((key.to_string(), px))
            .or_insert_with(|| {
                rasterize(bytes, px, ui_icon).map(|img| p.ctx().load_texture(format!("icon-{key}-{px}"), img, eframe::egui::TextureOptions::LINEAR))
            })
            .clone()
    });
    let Some(tex) = tex else { return false };
    let s = px as f32 / ppp;
    // Snap to whole pixels so thin strokes stay sharp.
    let min = pos2((rect.center().x - s / 2.0) * ppp, (rect.center().y - s / 2.0) * ppp);
    let min = pos2(min.x.round() / ppp, min.y.round() / ppp);
    p.image(tex.id(), Rect::from_min_size(min, vec2(s, s)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
    true
}

pub fn paint(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    if let Some(name) = lucide(icon) {
        if let Some((_, bytes)) = UI_ICONS.iter().find(|(n, _)| *n == name) {
            if draw_svg(p, rect, name, bytes, color, true) {
                return;
            }
        }
    }
    paint_drawn(p, rect, icon, color);
}

/// Hand-drawn fallback, used only if an SVG fails to load.
fn paint_drawn(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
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
        Icon::Scm => {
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
            let pts: Vec<Pos2> = (0..=20)
                .map(|i| {
                    let a = 0.6 + i as f32 / 20.0 * 5.0;
                    pos2(c.x + a.cos() * 5.5 * u, c.y + a.sin() * 5.5 * u)
                })
                .collect();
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
        Icon::SymFunction | Icon::SymType | Icon::SymModule | Icon::SymConstant | Icon::SymHeading => {
            p.rect_stroke(Rect::from_min_max(at(-5.0, -5.0), at(5.0, 5.0)), 2.0, st, eframe::egui::StrokeKind::Middle);
        }
        Icon::PanelBottom | Icon::PanelLeft => {
            p.rect_stroke(Rect::from_min_max(at(-7.0, -6.0), at(7.0, 6.0)), 1.5, st, eframe::egui::StrokeKind::Middle);
            if icon == Icon::PanelBottom {
                line(at(-7.0, 2.0), at(7.0, 2.0));
            } else {
                line(at(-2.0, -6.0), at(-2.0, 6.0));
            }
        }
        Icon::ArrowLeft | Icon::ArrowRight => {
            let k = if icon == Icon::ArrowLeft { 1.0 } else { -1.0 };
            line(at(6.0 * k, 0.0), at(-6.0 * k, 0.0));
            line(at(-6.0 * k, 0.0), at(-k, -5.0));
            line(at(-6.0 * k, 0.0), at(-k, 5.0));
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
        "rs" => Color32::from_rgb(0x8e, 0xa0, 0xa8),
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

/// Name to icon lookups from the Material Icon Theme manifest (assets/icons/files/map.txt).
struct FileIconMap {
    ext: std::collections::HashMap<&'static str, &'static str>,
    names: std::collections::HashMap<&'static str, &'static str>,
    dirs: std::collections::HashMap<&'static str, &'static str>,
    dirs_open: std::collections::HashMap<&'static str, &'static str>,
    bytes: std::collections::HashMap<&'static str, &'static [u8]>,
}

fn file_icon_map() -> &'static FileIconMap {
    static MAP: std::sync::OnceLock<FileIconMap> = std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        let src: &'static str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icons/files/map.txt"));
        let mut m = FileIconMap {
            ext: Default::default(),
            names: Default::default(),
            dirs: Default::default(),
            dirs_open: Default::default(),
            bytes: super::file_icons_gen::FILE_ICONS.iter().copied().collect(),
        };
        for l in src.lines() {
            let mut it = l.splitn(3, ' ');
            let (Some(k), Some(key), Some(icon)) = (it.next(), it.next(), it.next()) else { continue };
            match k {
                "e" => m.ext.insert(key, icon),
                "n" => m.names.insert(key, icon),
                "d" => m.dirs.insert(key, icon),
                "o" => m.dirs_open.insert(key, icon),
                _ => None,
            };
        }
        m
    })
}

/// The Material icon for a file name: exact names first, then the longest known extension.
pub fn file_icon_name(name: &str) -> &'static str {
    let m = file_icon_map();
    let lower = name.to_lowercase();
    if let Some(i) = m.names.get(lower.as_str()) {
        return i;
    }
    for (i, _) in lower.match_indices('.') {
        if let Some(icon) = m.ext.get(&lower[i + 1..]) {
            return icon;
        }
    }
    "file"
}

/// Paints a file's icon centred on `c`, `size` px square.
pub fn file_icon(p: &Painter, c: Pos2, name: &str, size: f32) {
    let icon = file_icon_name(name);
    let m = file_icon_map();
    let rect = Rect::from_center_size(c, vec2(size, size));
    let bytes = m.bytes.get(icon).or_else(|| m.bytes.get("file"));
    if !bytes.map(|b| draw_svg(p, rect, icon, b, Color32::WHITE, false)).unwrap_or(false) {
        p.circle_filled(c, 3.5, file_color(name));
    }
}

/// Paints a folder's icon (open or closed) centred on `c`.
pub fn folder_icon(p: &Painter, c: Pos2, name: &str, open: bool, size: f32) {
    let m = file_icon_map();
    let lower = name.to_lowercase();
    let icon = if open { m.dirs_open.get(lower.as_str()).copied().unwrap_or("folder-open") } else { m.dirs.get(lower.as_str()).copied().unwrap_or("folder") };
    if let Some(b) = m.bytes.get(icon) {
        draw_svg(p, Rect::from_center_size(c, vec2(size, size)), icon, b, Color32::WHITE, false);
    }
}
