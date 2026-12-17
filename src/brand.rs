//! The Open RustIDE mark, drawn from one geometry so the window icon, the title bar and the
//! exported icon files always match. Follows the Open World logo recipe (Open-Build
//! `brand/BRAND.md`): a cream rounded square, one dark symbol, one cyan detail, flat.
//!
//! Symbol: a pair of code angle brackets with a cyan text cursor between them.

/// Canvas the geometry is written in (the recipe's 512 px square).
pub const CANVAS: f32 = 512.0;
/// Corner radius of the square on the canvas (112 of 512, per the recipe).
pub const CORNER: f32 = 112.0;
/// Stroke width of every line on the canvas.
pub const STROKE: f32 = 46.0;

pub const CREAM: [u8; 3] = [0xf9, 0xf8, 0xf4];
pub const INK: [u8; 3] = [0x1b, 0x1f, 0x27];
pub const CYAN: [u8; 3] = [0x00, 0xe5, 0xff];

/// The dark strokes: the two angle brackets, as polylines with round caps and joins.
pub const BRACKETS: [[(f32, f32); 3]; 2] = [[(186.0, 160.0), (96.0, 256.0), (186.0, 352.0)], [(326.0, 160.0), (416.0, 256.0), (326.0, 352.0)]];
/// The cyan cursor: one vertical segment with round caps.
pub const CURSOR: [(f32, f32); 2] = [(256.0, 176.0), (256.0, 336.0)];

fn dist_to_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let (wx, wy) = (p.0 - a.0, p.1 - a.1);
    let t = ((wx * vx + wy * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
    let (dx, dy) = (wx - t * vx, wy - t * vy);
    (dx * dx + dy * dy).sqrt()
}

/// Signed distance to the rounded square (negative inside).
fn dist_to_square(p: (f32, f32)) -> f32 {
    let h = CANVAS / 2.0;
    let qx = (p.0 - h).abs() - (h - CORNER);
    let qy = (p.1 - h).abs() - (h - CORNER);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - CORNER
}

fn coverage(signed: f32, aa: f32) -> f32 {
    (0.5 - signed / aa).clamp(0.0, 1.0)
}

/// Renders the mark as straight (not premultiplied) RGBA, `size` × `size` pixels.
pub fn icon_rgba(size: u32) -> Vec<u8> {
    let scale = CANVAS / size as f32;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let p = ((x as f32 + 0.5) * scale, (y as f32 + 0.5) * scale);
            let square = coverage(dist_to_square(p), scale);
            let ink = BRACKETS.iter().flat_map(|l| l.windows(2)).map(|s| dist_to_segment(p, s[0], s[1])).fold(f32::MAX, f32::min);
            let ink = coverage(ink - STROKE / 2.0, scale);
            let cyan = coverage(dist_to_segment(p, CURSOR[0], CURSOR[1]) - STROKE / 2.0, scale);
            let mut rgb = [0f32; 3];
            for (i, c) in rgb.iter_mut().enumerate() {
                let base = CREAM[i] as f32;
                let with_ink = base + (INK[i] as f32 - base) * ink;
                *c = with_ink + (CYAN[i] as f32 - with_ink) * cyan;
            }
            out.extend_from_slice(&[rgb[0].round() as u8, rgb[1].round() as u8, rgb[2].round() as u8, (square * 255.0).round() as u8]);
        }
    }
    out
}

/// Writes `open-rustide.png` (512 px) and `open-rustide.ico` (16 to 256 px) into `dir`.
pub fn export(dir: &std::path::Path) -> Result<(), String> {
    use image::codecs::ico::{IcoEncoder, IcoFrame};
    use image::ExtendedColorType;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    image::save_buffer(dir.join("open-rustide.png"), &icon_rgba(512), 512, 512, ExtendedColorType::Rgba8).map_err(|e| e.to_string())?;
    let frames = [16u32, 24, 32, 48, 64, 128, 256]
        .iter()
        .map(|&s| IcoFrame::as_png(&icon_rgba(s), s, s, ExtendedColorType::Rgba8).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    let file = std::fs::File::create(dir.join("open-rustide.ico")).map_err(|e| e.to_string())?;
    IcoEncoder::new(file).encode_images(&frames).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(img: &[u8], size: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * size + x) * 4) as usize;
        [img[i], img[i + 1], img[i + 2], img[i + 3]]
    }

    #[test]
    fn corners_are_transparent_and_center_is_cyan() {
        let s = 64;
        let img = icon_rgba(s);
        assert_eq!(img.len(), (s * s * 4) as usize);
        assert_eq!(px(&img, s, 0, 0)[3], 0);
        assert_eq!(px(&img, s, s - 1, s - 1)[3], 0);
        assert_eq!(px(&img, s, s / 2, s / 2), [CYAN[0], CYAN[1], CYAN[2], 255]);
    }

    #[test]
    fn bracket_tip_is_ink_and_background_is_cream() {
        let s = 64;
        let img = icon_rgba(s);
        // Left bracket tip at (96, 256) on the canvas.
        assert_eq!(px(&img, s, 12, 32), [INK[0], INK[1], INK[2], 255]);
        // Between bracket and cursor, above the brackets' middle.
        assert_eq!(px(&img, s, 32, 12), [CREAM[0], CREAM[1], CREAM[2], 255]);
    }
}
