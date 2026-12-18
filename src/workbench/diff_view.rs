//! Side-by-side diff of a file: the committed (or staged) version on the left, the current
//! one on the right, aligned row by row with removed and added lines tinted.

use super::style;
use super::Workbench;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke};
use rustide_syntax::TokenCache;
use rustide_text::diff::{diff_lines, Hunk};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Same,
    Removed,
    Added,
    Changed,
}

/// One aligned row: a line of the old side, of the new side, or both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub old: Option<usize>,
    pub new: Option<usize>,
    pub kind: RowKind,
}

/// Lines up both sides: changed lines pair up, the rest of a hunk fills one side only.
pub fn align(old_len: usize, new_len: usize, hunks: &[Hunk]) -> Vec<Row> {
    let mut rows = Vec::with_capacity(old_len.max(new_len));
    let (mut o, mut n) = (0, 0);
    for h in hunks {
        while o < h.old_start && n < h.new_start {
            rows.push(Row { old: Some(o), new: Some(n), kind: RowKind::Same });
            o += 1;
            n += 1;
        }
        let pair = h.old_len.min(h.new_len);
        for k in 0..pair {
            rows.push(Row { old: Some(h.old_start + k), new: Some(h.new_start + k), kind: RowKind::Changed });
        }
        for k in pair..h.old_len {
            rows.push(Row { old: Some(h.old_start + k), new: None, kind: RowKind::Removed });
        }
        for k in pair..h.new_len {
            rows.push(Row { old: None, new: Some(h.new_start + k), kind: RowKind::Added });
        }
        o = h.old_start + h.old_len;
        n = h.new_start + h.new_len;
    }
    while o < old_len && n < new_len {
        rows.push(Row { old: Some(o), new: Some(n), kind: RowKind::Same });
        o += 1;
        n += 1;
    }
    rows
}

pub struct DiffTab {
    pub path: PathBuf,
    pub title: String,
    pub left_label: String,
    pub right_label: String,
    pub old: Vec<String>,
    pub new: Vec<String>,
    pub rows: Vec<Row>,
    /// Indices into `rows` where each change block starts, for next/previous.
    pub changes: Vec<usize>,
    pub scroll: f32,
    old_tokens: TokenCache,
    new_tokens: TokenCache,
}

impl DiffTab {
    pub fn new(path: PathBuf, language: &str, old: &str, new: &str, left_label: &str, right_label: &str) -> DiffTab {
        let old: Vec<String> = old.replace("\r\n", "\n").lines().map(String::from).collect();
        let new: Vec<String> = new.replace("\r\n", "\n").lines().map(String::from).collect();
        let a: Vec<&str> = old.iter().map(|s| s.as_str()).collect();
        let b: Vec<&str> = new.iter().map(|s| s.as_str()).collect();
        let hunks = diff_lines(&a, &b);
        let rows = align(old.len(), new.len(), &hunks);
        let changes =
            rows.iter().enumerate().filter(|(i, r)| r.kind != RowKind::Same && (*i == 0 || rows[i - 1].kind == RowKind::Same)).map(|(i, _)| i).collect();
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        DiffTab {
            title: format!("{name} (alterações)"),
            path,
            left_label: left_label.into(),
            right_label: right_label.into(),
            old,
            new,
            rows,
            changes,
            scroll: -1.0,
            old_tokens: TokenCache::new(language),
            new_tokens: TokenCache::new(language),
        }
    }

    pub fn added_removed(&self) -> (usize, usize) {
        let add = self.rows.iter().filter(|r| matches!(r.kind, RowKind::Added | RowKind::Changed)).count();
        let del = self.rows.iter().filter(|r| matches!(r.kind, RowKind::Removed | RowKind::Changed)).count();
        (add, del)
    }
}

/// Draws the diff tab `id` into `rect`.
pub fn diff_editor(wb: &mut Workbench, ui: &mut egui::Ui, rect: Rect, id: u64) {
    let pal = wb.pal.clone();
    let lh = wb.line_height;
    let cw = wb.char_width;
    let font = FontId::monospace(wb.font_size);
    let theme = wb.theme.clone();
    let mut open_at: Option<usize> = None;
    let Some(dt) = wb.diffs.get_mut(&id) else { return };
    ui.painter().rect_filled(rect, 0.0, pal.editor_bg);

    // Header: side labels, counts, previous/next change and open file.
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), 30.0));
    let half = rect.width() / 2.0;
    let (add, del) = dt.added_removed();
    let p = ui.painter_at(head);
    p.text(pos2(head.min.x + 14.0, head.center().y), Align2::LEFT_CENTER, &dt.left_label, FontId::proportional(12.0), pal.desc);
    p.text(pos2(head.min.x + half + 14.0, head.center().y), Align2::LEFT_CENTER, &dt.right_label, FontId::proportional(12.0), pal.desc);
    let counts = format!("+{add}  −{del}");
    p.text(pos2(head.max.x - 220.0, head.center().y), Align2::RIGHT_CENTER, counts, style::semibold(12.0), pal.desc);
    let body = Rect::from_min_max(pos2(rect.min.x, head.max.y), rect.max);
    let first_visible = (dt.scroll / lh).floor() as usize;
    let mut jump: Option<usize> = None;
    let btn = |ui: &mut egui::Ui, r: Rect, label: &str, tip: &str| -> bool {
        let resp = ui.interact(r, egui::Id::new(("diff-btn", label)), Sense::click()).on_hover_text(tip);
        if resp.hovered() {
            ui.painter().rect_filled(r, 6.0, pal.list_hover);
        }
        ui.painter().text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(13.0), pal.fg);
        resp.clicked()
    };
    let y = head.center().y;
    if btn(ui, Rect::from_center_size(pos2(head.max.x - 196.0, y), vec2(26.0, 24.0)), "↑", "Alteração anterior") {
        jump = dt.changes.iter().rev().find(|&&c| c < first_visible).copied().or(dt.changes.last().copied());
    }
    if btn(ui, Rect::from_center_size(pos2(head.max.x - 166.0, y), vec2(26.0, 24.0)), "↓", "Próxima alteração") {
        jump = dt.changes.iter().find(|&&c| c > first_visible + 2).copied().or(dt.changes.first().copied());
    }
    if btn(ui, Rect::from_center_size(pos2(head.max.x - 80.0, y), vec2(130.0, 24.0)), "Abrir arquivo", "Abrir o arquivo no editor") {
        let row = dt.rows.get(first_visible.min(dt.rows.len().saturating_sub(1))).copied();
        open_at = Some(row.and_then(|r| r.new).unwrap_or(0));
    }
    ui.painter().hline(rect.x_range(), head.max.y - 0.5, Stroke::new(1.0_f32, pal.card_border));
    // Opens on the first change.
    if dt.scroll < 0.0 {
        jump = Some(dt.changes.first().copied().unwrap_or(0));
    }
    if let Some(j) = jump {
        dt.scroll = (j as f32 * lh - lh * 3.0).max(0.0);
    }

    // Scrolling.
    let resp = ui.interact(body, egui::Id::new(("diff", id)), Sense::click_and_drag());
    if resp.hovered() {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        dt.scroll -= dy;
    }
    let max_scroll = (dt.rows.len() as f32 * lh - body.height() + lh * 4.0).max(0.0);
    dt.scroll = dt.scroll.clamp(0.0, max_scroll);

    let painter = ui.painter_at(body);
    let first = (dt.scroll / lh).floor() as usize;
    let last = (first + (body.height() / lh).ceil() as usize + 1).min(dt.rows.len());
    let num_w = cw * 5.0 + 12.0;
    // Opaque tints mixed into the editor background, so they read the same in both themes.
    let mix = |c: Color32, t: f32| {
        let b = pal.editor_bg;
        let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
        Color32::from_rgb(m(b.r(), c.r()), m(b.g(), c.g()), m(b.b(), c.b()))
    };
    let red = mix(Color32::from_rgb(0xf8, 0x51, 0x49), 0.16);
    let green = mix(Color32::from_rgb(0x3f, 0xb9, 0x50), 0.14);
    let (old_n, new_n) = (dt.old.len(), dt.new.len());
    for (k, row) in dt.rows[first..last].iter().enumerate() {
        let y = body.min.y + (first + k) as f32 * lh - dt.scroll;
        for side in 0..2 {
            let x0 = body.min.x + side as f32 * half;
            let cell = Rect::from_min_size(pos2(x0, y), vec2(half, lh));
            let (line, tint) = if side == 0 {
                (row.old, matches!(row.kind, RowKind::Removed | RowKind::Changed).then_some(red))
            } else {
                (row.new, matches!(row.kind, RowKind::Added | RowKind::Changed).then_some(green))
            };
            let Some(l) = line else {
                // The other side has lines here: hatch-like empty fill.
                painter.rect_filled(cell, 0.0, pal.line_highlight.gamma_multiply(0.6));
                continue;
            };
            if let Some(t) = tint {
                painter.rect_filled(cell, 0.0, t);
            }
            painter.text(pos2(x0 + num_w - 8.0, y + lh / 2.0), Align2::RIGHT_CENTER, (l + 1).to_string(), font.clone(), pal.line_num);
            if tint.is_some() {
                let sign = if side == 0 { "−" } else { "+" };
                painter.text(pos2(x0 + num_w + 2.0, y + lh / 2.0), Align2::LEFT_CENTER, sign, font.clone(), pal.desc);
            }
            let (lines, tokens, count) = if side == 0 { (&dt.old, &mut dt.old_tokens, old_n) } else { (&dt.new, &mut dt.new_tokens, new_n) };
            let text = lines[l].replace('\t', "    ");
            let toks = tokens.tokens(l, count, &|i| lines[i].clone()).to_vec();
            let mut colors = vec![pal.editor_fg; text.chars().count()];
            for t in &toks {
                let c = theme.token_style(t.scope).and_then(|r| r.foreground.map(style::c)).unwrap_or(pal.editor_fg);
                let (a, b) = (t.start.min(colors.len()), t.end.min(colors.len()));
                if a < b {
                    colors[a..b].fill(c);
                }
            }
            let mut job = egui::text::LayoutJob::default();
            let chars: Vec<char> = text.chars().collect();
            let mut i = 0;
            while i < chars.len() {
                let mut j = i;
                while j < chars.len() && colors[j] == colors[i] {
                    j += 1;
                }
                job.append(&chars[i..j].iter().collect::<String>(), 0.0, egui::TextFormat::simple(font.clone(), colors[i]));
                i = j;
            }
            let g = ui.fonts(|f| f.layout_job(job));
            let clip = painter.with_clip_rect(Rect::from_min_max(pos2(x0 + num_w + 16.0, y), pos2(x0 + half - 4.0, y + lh)).intersect(body));
            clip.galley(pos2(x0 + num_w + 18.0, y + (lh - g.size().y) / 2.0), g, pal.editor_fg);
        }
    }
    painter.vline(body.min.x + half, body.y_range(), Stroke::new(1.0_f32, pal.card_border));
    if dt.rows.is_empty() {
        painter.text(body.center(), Align2::CENTER_CENTER, "Sem diferenças.", FontId::proportional(14.0), pal.desc);
    }
    if let Some(line) = open_at {
        let path = dt.path.clone();
        wb.open_path(&path, Some(rustide_text::Position::new(line, 0)), false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aligns_changes() {
        let old = ["a", "b", "c", "d"];
        let new = ["a", "B", "c", "x", "d", "e"];
        let rows = align(old.len(), new.len(), &diff_lines(&old, &new));
        let kinds: Vec<RowKind> = rows.iter().map(|r| r.kind).collect();
        assert_eq!(kinds, vec![RowKind::Same, RowKind::Changed, RowKind::Same, RowKind::Added, RowKind::Same, RowKind::Added]);
        assert_eq!(rows[3], Row { old: None, new: Some(3), kind: RowKind::Added });
        // Every line of both sides shows exactly once.
        assert_eq!(rows.iter().filter(|r| r.old.is_some()).count(), old.len());
        assert_eq!(rows.iter().filter(|r| r.new.is_some()).count(), new.len());
    }
}
