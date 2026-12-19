//! Editor groups and the code editor view (VS Code `editorGroupView.ts`, `tabsTitleControl`,
//! `breadcrumbs`, and the editor's view parts: line numbers, glyph margin, decorations,
//! view lines, selections, cursors, minimap, scrollbar, find widget, suggest widget, hover).

use super::icons::{self, Icon};
use super::style::{self};
use super::{Action, Focus, Tab, Workbench};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Event, FontId, Key, Rect, Sense, Stroke};
use rustide_lsp::{CompletionItem, Severity as DSev};
use rustide_text::find::{find_all, FindOptions};
use rustide_text::{Position, Selection};
use std::time::{Duration, Instant};

pub fn editor_id() -> egui::Id {
    egui::Id::new("rustide-editor")
}

#[derive(Default)]
pub struct FindState {
    pub visible: bool,
    pub replace_visible: bool,
    pub opts: FindOptions,
    pub replace: String,
    pub matches: Vec<(usize, usize)>,
    pub current: Option<usize>,
    pub input_focused: bool,
    pub focus_request: bool,
    key: (u64, u64, String, bool, bool, bool),
}

pub struct Completion {
    pub doc: u64,
    pub items: Vec<CompletionItem>,
    pub selected: usize,
    pub anchor: Position,
    pub screen: egui::Pos2,
}

pub struct Hover {
    pub doc: u64,
    pub text: String,
    pub at: egui::Pos2,
    pub pos: Position,
}

/// Draws one editor group: tabs, breadcrumbs and the active editor.
pub fn group_ui(wb: &mut Workbench, ui: &mut egui::Ui, gi: usize) {
    let rect = ui.max_rect();
    let pal = wb.pal.clone();
    let tabs_rect = Rect::from_min_size(rect.min, vec2(rect.width(), style::TAB_HEIGHT));
    ui.painter().rect_filled(tabs_rect, 0.0, pal.tabs_bg);
    tabs_ui(wb, ui, gi, tabs_rect);
    ui.painter().hline(tabs_rect.x_range(), tabs_rect.max.y - 0.5, Stroke::new(1.0_f32, pal.card_border));
    let tab = wb.groups[gi].active_tab().cloned();
    let mut body = Rect::from_min_max(pos2(rect.min.x, tabs_rect.max.y), rect.max);
    match tab {
        Some(Tab::Doc(id)) => {
            let bc = Rect::from_min_size(body.min, vec2(body.width(), style::BREADCRUMBS_HEIGHT));
            breadcrumbs(wb, ui, bc, id);
            body.min.y = bc.max.y;
            doc_editor(wb, ui, body, id, gi);
        }
        Some(Tab::Settings) => super::settings_view::settings_editor(wb, ui, body),
        Some(Tab::Keybindings) => super::settings_view::keybindings_editor(wb, ui, body),
        Some(Tab::Welcome) => super::settings_view::welcome(wb, ui, body),
        Some(Tab::Extension(ext)) => super::settings_view::extension_details(wb, ui, body, &ext),
        Some(Tab::Diff(id)) => super::diff_view::diff_editor(wb, ui, body, id),
        None => super::settings_view::empty_group(wb, ui, body),
    }
}

fn tab_title(wb: &Workbench, t: &Tab) -> (String, bool, Color32) {
    match t {
        Tab::Doc(id) => match wb.docs.get(id) {
            Some(d) => (d.title(), d.is_dirty(), icons::file_color(&d.title())),
            None => ("?".into(), false, wb.pal.desc),
        },
        Tab::Diff(id) => (wb.diffs.get(id).map(|d| d.title.clone()).unwrap_or_default(), false, wb.pal.desc),
        Tab::Settings => ("Configurações".into(), false, wb.pal.desc),
        Tab::Keybindings => ("Atalhos de teclado".into(), false, wb.pal.desc),
        Tab::Welcome => ("Boas-vindas".into(), false, wb.pal.list_highlight),
        Tab::Extension(e) => {
            (format!("Extensão: {}", wb.extensions.iter().find(|x| &x.id == e).map(|x| x.display_name.clone()).unwrap_or(e.clone())), false, wb.pal.desc)
        }
    }
}

fn tabs_ui(wb: &mut Workbench, ui: &mut egui::Ui, gi: usize, rect: Rect) {
    let pal = wb.pal.clone();
    let font = FontId::proportional(style::UI_FONT);
    let mut x = rect.min.x + 6.0;
    let mut close: Option<usize> = None;
    let mut activate: Option<usize> = None;
    let mut pin: Option<usize> = None;
    let actions_w = 56.0;
    let n = wb.groups[gi].tabs.len();
    for ti in 0..n {
        let tab = wb.groups[gi].tabs[ti].clone();
        let (title, dirty, color) = tab_title(wb, &tab);
        let is_preview = wb.groups[gi].preview == Some(ti);
        let active = wb.groups[gi].active == ti;
        let group_active = wb.active_group == gi;
        let galley = ui.painter().layout_no_wrap(title.clone(), font.clone(), pal.fg);
        let w = (galley.size().x + 30.0 + 30.0).max(90.0);
        if x + w > rect.max.x - actions_w {
            break;
        }
        let r = Rect::from_min_size(pos2(x, rect.min.y), vec2(w, rect.height()));
        let resp = ui.interact(r, egui::Id::new(("tab", gi, ti)), Sense::click_and_drag());
        // Tabs are pills: the active one raised, the others only on hover.
        let pill = r.shrink2(vec2(2.0, 7.0));
        if active {
            let fill = if group_active { pal.tab_active_bg } else { pal.tab_active_bg.gamma_multiply(0.6) };
            ui.painter().rect_filled(pill, style::RADIUS_BUTTON, fill);
        } else if resp.hovered() {
            ui.painter().rect_filled(pill, style::RADIUS_BUTTON, pal.list_hover.gamma_multiply(0.7));
        }
        // File-type icon (a dot for pages that are not files).
        if let Tab::Diff(id) = &tab {
            let name = wb.diffs.get(id).and_then(|d| d.path.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            icons::file_icon(ui.painter(), pos2(r.min.x + 16.0, r.center().y), &name, 16.0);
        } else if let Tab::Doc(_) = tab {
            icons::file_icon(ui.painter(), pos2(r.min.x + 16.0, r.center().y), &title, 16.0);
        } else {
            ui.painter().circle_filled(pos2(r.min.x + 16.0, r.center().y), 3.5, color);
        }
        let fg = if active { pal.tab_active_fg } else { pal.tab_inactive_fg };
        let text_pos = pos2(r.min.x + 29.0, r.center().y - galley.size().y / 2.0);
        if is_preview {
            let mut job = egui::text::LayoutJob::simple_singleline(title, font.clone(), fg);
            job.sections[0].format.italics = true;
            let g = ui.fonts(|f| f.layout_job(job));
            ui.painter().galley(text_pos, g, fg);
        } else {
            ui.painter().galley(text_pos, galley, fg);
        }
        let cr = Rect::from_center_size(pos2(r.max.x - 17.0, r.center().y), vec2(18.0, 18.0));
        let cresp = ui.interact(cr, egui::Id::new(("tab-close", gi, ti)), Sense::click());
        if cresp.hovered() {
            ui.painter().rect_filled(cr, 5.0, pal.surface);
        }
        if cresp.hovered() || (!dirty && (resp.hovered() || active)) {
            icons::paint(ui.painter(), cr.shrink(4.0), Icon::Close, fg);
        } else if dirty {
            icons::paint(ui.painter(), cr.shrink(6.0), Icon::Dot, fg);
        }
        if cresp.clicked() || resp.middle_clicked() {
            close = Some(ti);
        } else if resp.double_clicked() {
            pin = Some(ti);
        } else if resp.clicked() {
            activate = Some(ti);
        }
        resp.context_menu(|ui| {
            if ui.button("Fechar").clicked() {
                close = Some(ti);
                ui.close_menu();
            }
            if ui.button("Fechar os outros").clicked() {
                wb.actions.push(Action::Run("workbench.action.closeOtherEditors".into(), Some(serde_json::json!({"group": gi, "keep": ti}))));
                ui.close_menu();
            }
            if ui.button("Fechar tudo").clicked() {
                wb.actions.push(Action::Run("workbench.action.closeAllEditors".into(), None));
                ui.close_menu();
            }
            if ui.button("Manter aberto").clicked() {
                pin = Some(ti);
                ui.close_menu();
            }
            if let Tab::Doc(id) = &tab {
                if let Some(p) = wb.docs.get(id).and_then(|d| d.path.clone()) {
                    ui.separator();
                    if ui.button("Copiar caminho").clicked() {
                        ui.ctx().copy_text(p.to_string_lossy().into_owned());
                        ui.close_menu();
                    }
                    if ui.button("Mostrar no explorador").clicked() {
                        wb.actions.push(Action::Run("workbench.files.action.showActiveFileInExplorer".into(), None));
                        ui.close_menu();
                    }
                }
            }
            if ui.button("Dividir à direita").clicked() {
                wb.actions.push(Action::Run("workbench.action.splitEditor".into(), None));
                ui.close_menu();
            }
        });
        x += w;
    }
    // Group actions: split, close group.
    let ar = Rect::from_min_size(pos2(rect.max.x - actions_w - 6.0, rect.min.y), vec2(actions_w, rect.height()));
    let b1 = Rect::from_center_size(pos2(ar.min.x + 14.0, ar.center().y), vec2(26.0, 26.0));
    let r1 = ui.interact(b1, egui::Id::new(("split", gi)), Sense::click()).on_hover_text("Dividir à direita (Ctrl+\\)");
    if r1.hovered() {
        ui.painter().rect_filled(b1, style::RADIUS_ROW, pal.surface);
    }
    icons::paint(ui.painter(), b1.shrink(6.0), Icon::Split, pal.desc);
    if r1.clicked() {
        wb.active_group = gi;
        wb.actions.push(Action::Run("workbench.action.splitEditor".into(), None));
    }
    let b2 = Rect::from_center_size(pos2(ar.min.x + 42.0, ar.center().y), vec2(26.0, 26.0));
    let r2 = ui.interact(b2, egui::Id::new(("closeall", gi)), Sense::click()).on_hover_text("Fechar tudo");
    if r2.hovered() {
        ui.painter().rect_filled(b2, style::RADIUS_ROW, pal.surface);
    }
    ui.painter().text(b2.center(), Align2::CENTER_CENTER, "⋯", FontId::proportional(14.0), pal.fg);
    if r2.clicked() {
        wb.active_group = gi;
        wb.actions.push(Action::Run("workbench.action.closeEditorsInGroup".into(), None));
    }
    if let Some(ti) = activate {
        wb.groups[gi].active = ti;
        wb.active_group = gi;
        wb.focus = Focus::Editor;
        wb.editor_focus_request = true;
    }
    if let Some(ti) = pin {
        wb.groups[gi].active = ti;
        if wb.groups[gi].preview == Some(ti) {
            wb.groups[gi].preview = None;
        }
    }
    if let Some(ti) = close {
        wb.close_tab(gi, ti, false);
    }
}

fn breadcrumbs(wb: &mut Workbench, ui: &mut egui::Ui, r: Rect, id: u64) {
    let pal = wb.pal.clone();
    ui.painter().rect_filled(r, 0.0, pal.editor_bg);
    let Some(d) = wb.docs.get(&id) else { return };
    let mut parts: Vec<String> = Vec::new();
    match (&d.path, &wb.folder) {
        (Some(p), Some(f)) if p.starts_with(f) => {
            for c in p.strip_prefix(f).unwrap().components() {
                parts.push(c.as_os_str().to_string_lossy().into_owned());
            }
        }
        (Some(p), _) => parts.push(p.to_string_lossy().into_owned()),
        (None, _) => parts.push(d.title()),
    }
    // Innermost symbol at the cursor (from the language server's document symbols).
    let line = d.ed.primary().head.line;
    if let Some(s) = wb.symbols.iter().filter(|s| s.range.start.0 <= line).rfind(|s| s.depth == 0 || true) {
        if wb.symbols_doc == Some(id) {
            parts.push(s.name.clone());
        }
    }
    let mut x = r.min.x + 12.0;
    let font = FontId::proportional(12.5);
    let n = parts.len();
    for (i, p) in parts.into_iter().enumerate() {
        let col = if i + 1 == n { pal.fg } else { pal.desc };
        let rr = ui.painter().text(pos2(x, r.center().y), Align2::LEFT_CENTER, &p, font.clone(), col);
        x = rr.max.x + 4.0;
        if i + 1 < n {
            icons::paint(ui.painter(), Rect::from_center_size(pos2(x + 5.0, r.center().y), vec2(12.0, 12.0)), Icon::ChevronRight, pal.desc);
            x += 14.0;
        }
    }
}

struct Layout {
    text_left: f32,
    glyph_left: f32,
    numbers_right: f32,
    deco_left: f32,
    content: Rect,
    minimap: Option<Rect>,
    scrollbar: Rect,
}

fn layout(wb: &Workbench, rect: Rect, lines: usize) -> Layout {
    let cw = wb.char_width;
    let digits = lines.to_string().len().max(5) as f32;
    let show_numbers = wb.settings.string("editor.lineNumbers") != "off";
    let glyph_left = rect.min.x;
    let numbers_w = if show_numbers { digits * cw } else { 0.0 };
    let numbers_right = glyph_left + 18.0 + numbers_w;
    let deco_left = numbers_right + 4.0;
    let text_left = deco_left + 22.0;
    let scrollbar = Rect::from_min_max(pos2(rect.max.x - style::SCROLLBAR_SIZE, rect.min.y), rect.max);
    let minimap_w = if wb.settings.bool("editor.minimap.enabled", true) && rect.width() > 500.0 { 90.0 } else { 0.0 };
    let minimap = (minimap_w > 0.0).then(|| Rect::from_min_max(pos2(scrollbar.min.x - minimap_w, rect.min.y), pos2(scrollbar.min.x, rect.max.y)));
    let content = Rect::from_min_max(pos2(text_left, rect.min.y), pos2(minimap.map(|m| m.min.x).unwrap_or(scrollbar.min.x), rect.max.y));
    Layout { text_left, glyph_left, numbers_right, deco_left, content, minimap, scrollbar }
}

/// Display text of a line with tabs expanded, and a char-column -> display-column map.
/// Leading whitespace in columns, or None for a blank line.
fn leading_cols(line: &str, tab: usize) -> Option<usize> {
    let mut col = 0;
    for c in line.chars() {
        match c {
            ' ' => col += 1,
            '\t' => col += tab.max(1) - col % tab.max(1),
            _ => return Some(col),
        }
    }
    None
}

fn expand_tabs(line: &str, tab: usize, limit: usize) -> (String, Vec<usize>) {
    let mut out = String::with_capacity(line.len());
    let mut map = Vec::with_capacity(line.len() + 1);
    let mut v = 0;
    for (i, c) in line.chars().enumerate() {
        if i >= limit {
            break;
        }
        map.push(v);
        if c == '\t' {
            let n = tab - v % tab;
            for _ in 0..n {
                out.push(' ');
            }
            v += n;
        } else {
            out.push(c);
            v += 1;
        }
    }
    map.push(v);
    (out, map)
}

fn vcol(map: &[usize], col: usize) -> usize {
    map.get(col).copied().unwrap_or_else(|| map.last().copied().unwrap_or(0) + (col + 1).saturating_sub(map.len()))
}

pub fn doc_editor(wb: &mut Workbench, ui: &mut egui::Ui, rect: Rect, id: u64, gi: usize) {
    let pal = wb.pal.clone();
    let active_group = wb.active_group == gi;
    let lh = wb.line_height;
    let cw = wb.char_width;
    let font = FontId::monospace(wb.font_size);
    let sensitivity = wb.settings.f32("editor.mouseWheelScrollSensitivity", 1.0);
    let fast = wb.settings.f32("editor.fastScrollSensitivity", 5.0);
    let beyond_last = wb.settings.bool("editor.scrollBeyondLastLine", true);
    let stop_after = wb.settings.get("editor.stopRenderingLineAfter").as_i64().unwrap_or(10000);
    let stop_after = if stop_after < 0 { usize::MAX } else { stop_after as usize };
    let bracket_colors = wb.settings.bool("editor.bracketPairColorization.enabled", true);
    let sticky_on = wb.settings.bool("editor.stickyScroll.enabled", true);
    let blink_solid = wb.settings.string("editor.cursorBlinking") == "solid";
    let cursor_style = wb.settings.string("editor.cursorStyle");
    let render_ws = wb.settings.string("editor.renderWhitespace");
    let relative_numbers = wb.settings.string("editor.lineNumbers") == "relative";
    let rulers: Vec<usize> =
        wb.settings.get("editor.rulers").as_array().map(|a| a.iter().filter_map(|v| v.as_u64().map(|n| n as usize)).collect()).unwrap_or_default();
    let focused = ui.ctx().memory(|m| m.has_focus(editor_id())) && active_group;
    let blink_on = blink_solid || (wb.last_activity.elapsed().as_millis() / style::CURSOR_BLINK_MS).is_multiple_of(2);
    let debug_line = wb.debug.current_location();
    let breakpoints = wb.docs.get(&id).and_then(|d| d.path.clone()).and_then(|p| wb.debug.breakpoints.get(&p).cloned()).unwrap_or_default();
    // Light bulb on the cursor line: (line, has a quick fix).
    let bulb = wb
        .lightbulb
        .as_ref()
        .filter(|b| b.doc == id && !breakpoints.contains(&b.line))
        .map(|b| (b.line, b.actions.iter().any(|a| a.kind.starts_with("quickfix") || a.preferred)));
    let mut actions: Vec<Action> = Vec::new();
    let Some(doc) = wb.docs.get(&id) else { return };
    let line_count = doc.ed.model.line_count();
    let lay = layout(wb, rect, line_count);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, pal.editor_bg);

    // ---- interaction -------------------------------------------------------------------------
    let interact_id = if active_group { editor_id() } else { egui::Id::new(("editor-inactive", gi)) };
    let text_rect = Rect::from_min_max(pos2(lay.deco_left, rect.min.y), lay.content.max);
    let resp = ui.interact(text_rect, interact_id, Sense::click_and_drag());
    let gutter_rect = Rect::from_min_max(rect.min, pos2(lay.deco_left, rect.max.y));
    let gutter = ui.interact(gutter_rect, egui::Id::new(("gutter", gi)), Sense::click_and_drag());
    if active_group && (wb.editor_focus_request || resp.clicked() || resp.drag_started()) && wb.quick.is_none() && wb.dialog.is_none() {
        resp.request_focus();
        wb.editor_focus_request = false;
    }
    if resp.clicked() || resp.drag_started() || gutter.clicked() {
        if !active_group {
            wb.active_group = gi;
            wb.editor_focus_request = true;
        }
        wb.focus = Focus::Editor;
        wb.completion = None;
    }
    if active_group {
        ui.ctx().memory_mut(|m| {
            m.set_focus_lock_filter(editor_id(), egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: false })
        });
    }
    let doc = wb.docs.get_mut(&id).unwrap();
    let pos_at = |doc: &super::document::Document, p: egui::Pos2| -> Position {
        let line = (((p.y - rect.min.y + doc.scroll.y) / lh).floor().max(0.0) as usize).min(line_count - 1);
        let text = doc.ed.model.line(line);
        let col = doc.col_at_vcol(line, &text, (p.x - lay.text_left + doc.scroll.x) / cw);
        Position::new(line, col)
    };
    let mods = ui.input(|i| i.modifiers);
    if let Some(p) = resp.interact_pointer_pos() {
        let pos = pos_at(doc, p);
        if resp.double_clicked() {
            doc.ed.select_word_at(pos);
        } else if resp.drag_started() || resp.clicked() {
            if mods.alt {
                doc.ed.add_cursor(pos);
            } else if mods.ctrl && resp.clicked() {
                doc.ed.set_cursor(pos, false);
                actions.push(Action::Run("editor.action.revealDefinition".into(), None));
            } else {
                doc.ed.set_cursor(pos, mods.shift);
            }
        } else if resp.dragged() {
            let mut s = doc.ed.primary();
            s.head = doc.ed.model.clamp(pos);
            let last = doc.ed.selections.len() - 1;
            doc.ed.selections[last] = s;
            // Auto-scroll while dragging outside.
            if p.y < rect.min.y {
                doc.scroll.y -= lh;
            } else if p.y > rect.max.y {
                doc.scroll.y += lh;
            }
        }
    }
    if gutter.clicked() {
        if let Some(p) = gutter.interact_pointer_pos() {
            let line = pos_at(doc, p).line;
            if p.x < lay.glyph_left + 18.0 && bulb.is_some_and(|(l, _)| l == line) {
                actions.push(Action::Run("_lightbulb.open".into(), None));
            } else if p.x < lay.glyph_left + 18.0 {
                actions.push(Action::Run("editor.debug.action.toggleBreakpoint".into(), Some(serde_json::json!({"line": line, "doc": id}))));
            } else {
                // Clicking a line number selects the line.
                doc.ed.selections = vec![Selection::new(Position::new(line, 0), doc.ed.model.clamp(Position::new(line + 1, 0)))];
            }
        }
    }
    // Hover probe (editor.hover.delay = 300 ms).
    let hovered_pos = resp.hover_pos().map(|p| (pos_at(doc, p), p));
    match (hovered_pos, &wb.hover_probe) {
        (Some((p, sp)), Some((d, q, _, _))) if *d == id && *q == p => {
            let _ = sp;
        }
        (Some((p, sp)), _) => wb.hover_probe = Some((id, p, Instant::now(), sp)),
        (None, Some((d, _, _, _))) if *d == id => {
            let over_hover = wb
                .hover
                .as_ref()
                .map(|h| ui.ctx().pointer_hover_pos().map(|pp| (pp - h.at).length() < 400.0 && pp.y >= h.at.y - 300.0).unwrap_or(false))
                .unwrap_or(false);
            if !over_hover {
                wb.hover_probe = None;
                wb.hover = None;
            }
        }
        _ => {}
    }
    let doc = wb.docs.get_mut(&id).unwrap();

    // Scrolling.
    if ui.rect_contains_pointer(rect) && wb.quick.is_none() {
        let d = ui.input(|i| i.smooth_scroll_delta);
        let k = sensitivity * if mods.alt { fast } else { 1.0 };
        if mods.shift && d.x == 0.0 {
            doc.scroll.x -= d.y * k;
        } else {
            doc.scroll.y -= d.y * k;
            doc.scroll.x -= d.x * k;
        }
        if d != egui::Vec2::ZERO {
            wb.hover = None;
        }
    }
    let view_h = rect.height();
    let content_h = if beyond_last { (line_count as f32 - 1.0) * lh + view_h } else { line_count as f32 * lh };
    let max_y = (content_h - view_h).max(0.0);
    // Reveal the primary cursor after edits and jumps.
    if doc.reveal {
        doc.reveal = false;
        let h = doc.ed.primary().head;
        let y = h.line as f32 * lh;
        if y < doc.scroll.y || y + lh > doc.scroll.y + view_h {
            let far = (y - doc.scroll.y).abs() > view_h * 1.5;
            doc.scroll.y = if far {
                y - view_h / 2.0
            } else if y < doc.scroll.y {
                y
            } else {
                y + lh - view_h
            };
        }
        let text = doc.ed.model.line(h.line);
        let x = doc.cursor_vcol(h.line, &text, h.col) as f32 * cw;
        let vw = lay.content.width() - 20.0;
        if x < doc.scroll.x {
            doc.scroll.x = (x - 40.0).max(0.0);
        } else if x > doc.scroll.x + vw {
            doc.scroll.x = x - vw + 40.0;
        }
    }
    doc.scroll.y = doc.scroll.y.clamp(0.0, max_y);
    doc.scroll.x = doc.scroll.x.max(0.0);

    // ---- painting ----------------------------------------------------------------------------
    let first = (doc.scroll.y / lh).floor() as usize;
    let last = ((doc.scroll.y + view_h) / lh).ceil() as usize + 1;
    let last = last.min(line_count);
    let tab = doc.ed.options.tab_size;
    let primary = doc.ed.primary();
    let sels = doc.ed.selections.clone();
    let text_clip = Rect::from_min_max(pos2(lay.deco_left + 18.0, rect.min.y), lay.content.max);
    let tp = ui.painter_at(text_clip);
    // Find matches as positions (only visible ones).
    let find_vis: Vec<(Position, Position, bool)> = if wb.find.visible {
        wb.find
            .matches
            .iter()
            .enumerate()
            .filter_map(|(i, &(a, b))| {
                let pa = doc.ed.model.position_of(a);
                (pa.line >= first && pa.line < last).then(|| (pa, doc.ed.model.position_of(b), Some(i) == wb.find.current))
            })
            .collect()
    } else {
        Vec::new()
    };
    // Occurrences of the selected word (selectionHighlight).
    // Server highlights count only while the cursor still sits inside one of them.
    let highlights: Vec<(Position, Position)> =
        if doc.highlights.0 == doc.version() && primary.is_empty() && doc.highlights.2.iter().any(|(a, b)| *a <= primary.head && primary.head <= *b) {
            doc.highlights.2.clone()
        } else {
            Vec::new()
        };
    let sel_word: Option<String> = if primary.anchor.line == primary.head.line && !primary.is_empty() {
        let t = doc.ed.model.text_in(primary.start(), primary.end());
        (t.chars().count() >= 2 && t.chars().all(|c| c.is_alphanumeric() || c == '_')).then_some(t)
    } else {
        None
    };
    let _lang = doc.language.clone();
    let model_lines = line_count;
    let line_depths: Vec<u32> = (first..last).map(|l| doc.bracket_depth(l)).collect();
    // Indent guides: each line's indent in columns; blank lines take the next non-blank line's,
    // so guides run through the empty lines of a block.
    let guide_level = |l: usize| -> usize {
        let mut k = l;
        while k < line_count && k < l + 200 {
            if let Some(n) = leading_cols(&doc.ed.model.line(k), tab) {
                return n;
            }
            k += 1;
        }
        0
    };
    // The active guide: the one just left of the cursor line's text, over the lines of that block.
    let active_guide: Option<(usize, usize, usize)> = (tab > 0)
        .then(|| {
            let c = primary.head.line;
            let lvl = guide_level(c);
            if lvl < tab {
                return None;
            }
            let (mut a, mut b) = (c, c);
            while a > 0 && c - a < 2000 && guide_level(a - 1) >= lvl {
                a -= 1;
            }
            while b + 1 < line_count && b - c < 2000 && guide_level(b + 1) >= lvl {
                b += 1;
            }
            Some((lvl - tab, a, b))
        })
        .flatten();
    let cursor_line = if doc.ed.selections.len() == 1 { doc.ed.primary().head.line } else { usize::MAX };
    for line in first..last {
        let y = rect.min.y + line as f32 * lh - doc.scroll.y;
        let text = doc.ed.model.line(line);
        let (disp, tmap) = expand_tabs(&text, tab, stop_after);
        // Inlay hints push the text right: boundaries (selections, squiggles) move with them.
        let mut hint_at: Vec<(usize, &str)> = doc.inlay.iter().filter(|h| h.0 == line).map(|h| (vcol(&tmap, h.1), h.2.as_str())).collect();
        hint_at.sort_by_key(|h| h.0);
        let map: Vec<usize> =
            if hint_at.is_empty() { tmap.clone() } else { tmap.iter().enumerate().map(|(c, v)| v + doc.hint_shift(line, c, false)).collect() };
        let is_cursor_line = sels.iter().any(|s| s.head.line == line);
        // Current line highlight.
        if is_cursor_line && primary.is_empty() && sels.len() == 1 {
            painter.rect_filled(Rect::from_min_max(pos2(lay.deco_left, y), pos2(lay.content.max.x, y + lh)), 0.0, pal.line_highlight);
        }
        if debug_line.as_ref().map(|(p, l)| doc.path.as_deref() == Some(p.as_path()) && *l == line).unwrap_or(false) {
            painter.rect_filled(Rect::from_min_max(pos2(lay.deco_left, y), pos2(lay.content.max.x, y + lh)), 0.0, pal.stack_frame);
        }
        let x0 = lay.text_left - doc.scroll.x;
        // Find matches.
        for (a, b, cur) in &find_vis {
            if a.line <= line && b.line >= line {
                let sa = if a.line == line { vcol(&map, a.col) } else { 0 };
                let sb = if b.line == line { vcol(&map, b.col) } else { disp.chars().count() };
                let r = Rect::from_min_max(pos2(x0 + sa as f32 * cw, y), pos2(x0 + sb as f32 * cw, y + lh));
                tp.rect_filled(r, 0.0, if *cur { pal.find_match } else { pal.find_match_hl });
            }
        }
        // Occurrences of the symbol under the cursor, from the language server.
        for (a, b) in highlights.iter().filter(|(a, b)| a.line <= line && b.line >= line) {
            let sa = if a.line == line { vcol(&map, a.col) } else { 0 };
            let sb = if b.line == line { vcol(&map, b.col) } else { disp.chars().count() };
            tp.rect_filled(Rect::from_min_max(pos2(x0 + sa as f32 * cw, y), pos2(x0 + sb as f32 * cw, y + lh)), 2.0, pal.symbol_highlight);
        }
        if let (Some(w), true) = (&sel_word, highlights.is_empty()) {
            let mut from = 0;
            while let Some(i) = text[from..].find(w.as_str()) {
                let s = from + i;
                let e = s + w.len();
                let before_ok = text[..s].chars().last().map(|c| !(c.is_alphanumeric() || c == '_')).unwrap_or(true);
                let after_ok = text[e..].chars().next().map(|c| !(c.is_alphanumeric() || c == '_')).unwrap_or(true);
                if before_ok && after_ok {
                    let ca = text[..s].chars().count();
                    let cb = ca + w.chars().count();
                    let r = Rect::from_min_max(pos2(x0 + vcol(&map, ca) as f32 * cw, y), pos2(x0 + vcol(&map, cb) as f32 * cw, y + lh));
                    tp.rect_filled(r, 2.0, pal.selection.gamma_multiply(0.45));
                }
                from = e;
            }
        }
        // Selections.
        for s in &sels {
            if s.is_empty() || s.start().line > line || s.end().line < line {
                continue;
            }
            let a = if s.start().line == line { vcol(&map, s.start().col) } else { 0 };
            let b = if s.end().line == line { vcol(&map, s.end().col) } else { disp.chars().count() + 1 };
            let r = Rect::from_min_max(pos2(x0 + a as f32 * cw, y), pos2(x0 + b as f32 * cw, y + lh));
            tp.rect_filled(r, 0.0, pal.selection);
        }
        // Indent guides.
        let indent = guide_level(line);
        let mut g = tab;
        while g <= indent && tab > 0 {
            let col = g - tab;
            let gx = (x0 + col as f32 * cw).round() + 0.5;
            if gx > lay.text_left - 1.0 {
                let active = active_guide.map(|(c, a, b)| c == col && line >= a && line <= b).unwrap_or(false);
                tp.vline(gx, y..=y + lh, Stroke::new(1.0_f32, if active { pal.indent_guide_active } else { pal.indent_guide }));
            }
            g += tab;
        }
        // Whitespace rendering.
        if render_ws == "all" || (render_ws == "selection" && sels.iter().any(|s| !s.is_empty() && s.start().line <= line && s.end().line >= line)) {
            for (i, c) in text.chars().enumerate() {
                let inside =
                    render_ws == "all" || sels.iter().any(|s| !s.is_empty() && s.start() <= Position::new(line, i) && Position::new(line, i) < s.end());
                if !inside {
                    continue;
                }
                let px = x0 + vcol(&map, i) as f32 * cw;
                if c == ' ' {
                    tp.circle_filled(pos2(px + cw / 2.0, y + lh / 2.0), 1.0, pal.whitespace);
                } else if c == '\t' {
                    tp.text(pos2(px, y + lh / 2.0), Align2::LEFT_CENTER, "→", font.clone(), pal.whitespace);
                }
            }
        }
        // Text with token colors.
        let mut depth = line_depths[line - first];
        let model = &doc.ed.model;
        let toks = doc.tokens.tokens(line, model_lines, &|i| model.line(i)).to_vec();
        let mut job = egui::text::LayoutJob::default();
        let fmt = |c: Color32, italic: bool| egui::TextFormat { font_id: font.clone(), color: c, italics: italic, ..Default::default() };
        let chars: Vec<char> = disp.chars().collect();
        let mut colors: Vec<(Color32, bool)> = vec![(pal.editor_fg, false); chars.len()];
        let mut quoted = vec![false; chars.len()];
        for t in &toks {
            let rule = wb.theme.token_style(t.scope);
            let (c, it) = rule.map(|r| (r.foreground.map(style::c).unwrap_or(pal.editor_fg), r.italic)).unwrap_or((pal.editor_fg, false));
            let a = vcol(&tmap, t.start).min(chars.len());
            let b = vcol(&tmap, t.end).min(chars.len());
            if a < b {
                colors[a..b].fill((c, it));
                if t.scope.contains("string") || t.scope.contains("comment") {
                    quoted[a..b].fill(true);
                }
            }
        }
        // Bracket pair colors: cycle three colors by nesting depth, outside strings and comments.
        if bracket_colors {
            for (k, ch) in chars.iter().enumerate() {
                match ch {
                    '(' | '[' | '{' => {
                        if !quoted[k] {
                            colors[k] = (pal.brackets[depth as usize % 3], false);
                        }
                        depth += 1;
                    }
                    ')' | ']' | '}' => {
                        depth = depth.saturating_sub(1);
                        if !quoted[k] {
                            colors[k] = (pal.brackets[depth as usize % 3], false);
                        }
                    }
                    _ => {}
                }
            }
        }
        let hint_fmt = egui::TextFormat { font_id: font.clone(), color: pal.inlay_fg, background: pal.inlay_bg, ..Default::default() };
        let (mut i, mut hk) = (0, 0);
        loop {
            while hk < hint_at.len() && hint_at[hk].0 <= i {
                job.append(hint_at[hk].1, 0.0, hint_fmt.clone());
                hk += 1;
            }
            if i >= chars.len() {
                break;
            }
            let stop = hint_at.get(hk).map(|h| h.0).unwrap_or(chars.len());
            let (c, it) = colors[i];
            let mut j = i;
            while j < chars.len() && j < stop && colors[j] == (c, it) {
                j += 1;
            }
            let s: String = chars[i..j].iter().collect();
            job.append(&s, 0.0, fmt(c, it));
            i = j;
        }
        let mut text_w = 0.0;
        if !chars.is_empty() || !hint_at.is_empty() {
            let galley = ui.fonts(|f| f.layout_job(job));
            let gy = y + (lh - galley.size().y) / 2.0;
            text_w = galley.size().x;
            tp.galley(pos2(x0, gy), galley, pal.editor_fg);
        }
        // Blame of the cursor line, while the blame matches this version of the text.
        if line == cursor_line && doc.blame.0 == doc.version() {
            if let Some(b) = doc.blame.1.get(line).and_then(super::blame::label) {
                tp.text(pos2(x0 + text_w + cw * 3.0, y + lh / 2.0), Align2::LEFT_CENTER, b, font.clone(), pal.inlay_fg);
            }
        }
        // Diagnostics squiggles.
        for d in &doc.diagnostics {
            if d.range.start.0 > line || d.range.end.0 < line {
                continue;
            }
            let a16 = if d.range.start.0 == line { d.range.start.1 } else { 0 };
            let b16 = if d.range.end.0 == line { d.range.end.1 } else { usize::MAX };
            let a = rustide_rpc::utf16_to_char(&text, a16);
            let mut b = rustide_rpc::utf16_to_char(&text, b16.min(1 << 20));
            if b <= a {
                b = a + 1;
            }
            let col = match d.severity {
                DSev::Error => pal.error,
                DSev::Warning => pal.warning,
                _ => pal.info,
            };
            if d.severity == DSev::Hint {
                continue;
            }
            let xa = x0 + vcol(&map, a) as f32 * cw;
            let xb = x0 + vcol(&map, b) as f32 * cw;
            let base = y + lh - 2.0;
            let mut pts = Vec::new();
            let mut x = xa;
            let mut up = true;
            while x < xb {
                pts.push(pos2(x, if up { base - 1.5 } else { base + 1.0 }));
                x += 2.0;
                up = !up;
            }
            pts.push(pos2(xb, base));
            tp.add(egui::Shape::line(pts, Stroke::new(1.0_f32, col)));
        }
        // Line number.
        let num = if relative_numbers && !is_cursor_line { (line as isize - primary.head.line as isize).unsigned_abs() } else { line + 1 };
        painter.text(
            pos2(lay.numbers_right, y + lh / 2.0),
            Align2::RIGHT_CENTER,
            num.to_string(),
            font.clone(),
            if is_cursor_line { pal.line_num_active } else { pal.line_num },
        );
        // Light bulb: yellow with a quick fix, dimmer for refactorings only.
        if let Some((_, fix)) = bulb.filter(|(l, _)| *l == line) {
            let c = pos2(lay.glyph_left + 9.0, y + lh / 2.0 - 1.5);
            let r = (lh * 0.22).min(4.5);
            let color = if fix { Color32::from_rgb(0xff, 0xcc, 0x00) } else { Color32::from_rgb(0xff, 0xcc, 0x00).gamma_multiply(0.55) };
            painter.circle_filled(c, r, color);
            painter.rect_filled(Rect::from_center_size(pos2(c.x, c.y + r + 1.2), vec2(r * 0.9, 2.2)), 0.5, pal.line_num_active);
        } else
        // Breakpoints and the current debug frame.
        if breakpoints.contains(&line) {
            painter.circle_filled(pos2(lay.glyph_left + 9.0, y + lh / 2.0), (lh * 0.28).min(5.0), pal.breakpoint);
        }
        if debug_line.as_ref().map(|(p, l)| doc.path.as_deref() == Some(p.as_path()) && *l == line).unwrap_or(false) {
            let cx = lay.glyph_left + 9.0;
            let cy = y + lh / 2.0;
            painter.add(egui::Shape::convex_polygon(
                vec![pos2(cx - 5.0, cy - 4.0), pos2(cx + 1.0, cy - 4.0), pos2(cx + 5.0, cy), pos2(cx + 1.0, cy + 4.0), pos2(cx - 5.0, cy + 4.0)],
                Color32::from_rgb(0xff, 0xcc, 0x00),
                Stroke::NONE,
            ));
        }
    }
    // Hover dot for breakpoints in the glyph margin.
    if let Some(p) = gutter.hover_pos() {
        if p.x < lay.glyph_left + 18.0 {
            let line = ((p.y - rect.min.y + doc.scroll.y) / lh).floor() as usize;
            if line < line_count && !breakpoints.contains(&line) {
                let y = rect.min.y + line as f32 * lh - doc.scroll.y;
                painter.circle_filled(pos2(lay.glyph_left + 9.0, y + lh / 2.0), (lh * 0.28).min(5.0), pal.breakpoint.gamma_multiply(0.4));
            }
        }
    }
    // Rulers.
    for r in &rulers {
        let x = lay.text_left - doc.scroll.x + *r as f32 * cw;
        tp.vline(x, rect.y_range(), Stroke::new(1.0_f32, pal.indent_guide));
    }
    // Source control gutter (quick diff).
    for h in &doc.hunks {
        let kind = h.kind();
        let (a, b) = (h.new_start, h.new_start + h.new_len);
        let col = match kind {
            rustide_text::diff::HunkKind::Added => pal.gutter_added,
            rustide_text::diff::HunkKind::Modified => pal.gutter_modified,
            rustide_text::diff::HunkKind::Deleted => pal.gutter_deleted,
        };
        if kind == rustide_text::diff::HunkKind::Deleted {
            let y = rect.min.y + a as f32 * lh - doc.scroll.y;
            painter.add(egui::Shape::convex_polygon(
                vec![pos2(lay.deco_left, y - 4.0), pos2(lay.deco_left + 5.0, y), pos2(lay.deco_left, y + 4.0)],
                col,
                Stroke::NONE,
            ));
        } else {
            let y0 = rect.min.y + a as f32 * lh - doc.scroll.y;
            let y1 = rect.min.y + b as f32 * lh - doc.scroll.y;
            if y1 >= rect.min.y && y0 <= rect.max.y {
                painter.rect_filled(Rect::from_min_max(pos2(lay.deco_left + 1.0, y0), pos2(lay.deco_left + 4.0, y1)), 0.0, col);
            }
        }
    }
    // Cursors.
    if (focused || wb.screenshot.is_some()) && blink_on {
        for s in &sels {
            let line = s.head.line;
            if line < first || line >= last {
                continue;
            }
            let text = doc.ed.model.line(line);
            let x = lay.text_left - doc.scroll.x + doc.cursor_vcol(s.head.line, &text, s.head.col) as f32 * cw;
            let y = rect.min.y + line as f32 * lh - doc.scroll.y;
            let r = match cursor_style.as_str() {
                "block" => Rect::from_min_size(pos2(x, y), vec2(cw, lh)),
                "underline" => Rect::from_min_size(pos2(x, y + lh - 2.0), vec2(cw, 2.0)),
                _ => Rect::from_min_size(pos2(x, y), vec2(2.0, lh)),
            };
            tp.rect_filled(r, 0.0, pal.cursor);
        }
    }
    // Sticky scroll: the header lines of the blocks the top visible line sits in, pinned on top.
    let mut sticky_jump: Option<usize> = None;
    if sticky_on && first > 0 && tab > 0 {
        let mut heads: Vec<usize> = Vec::new();
        let mut lvl = guide_level(first);
        let mut l = first;
        while l > 0 && lvl > 0 && first - l < 3000 {
            l -= 1;
            let t = doc.ed.model.line(l);
            let Some(n) = leading_cols(&t, tab) else { continue };
            let s = t.trim_start();
            let closing = s.starts_with(['}', ')', ']', '#', '*']) || s.starts_with("//");
            if n < lvl && !closing {
                heads.push(l);
                lvl = n;
            }
        }
        heads.reverse();
        heads.truncate(5);
        let model = &doc.ed.model;
        let x0 = lay.text_left - doc.scroll.x;
        for (k, &h) in heads.iter().enumerate() {
            let y = rect.min.y + k as f32 * lh;
            let row = Rect::from_min_max(pos2(rect.min.x, y), pos2(lay.content.max.x, y + lh));
            let resp = ui.interact(row, egui::Id::new(("sticky", gi, k)), Sense::click());
            painter.rect_filled(row, 0.0, if resp.hovered() { pal.line_highlight } else { pal.editor_bg });
            painter.text(pos2(lay.numbers_right, y + lh / 2.0), Align2::RIGHT_CENTER, (h + 1).to_string(), font.clone(), pal.line_num);
            let text = model.line(h);
            let (disp, map) = expand_tabs(&text, tab, stop_after);
            let chars: Vec<char> = disp.chars().collect();
            let mut colors = vec![pal.editor_fg; chars.len()];
            for t in doc.tokens.tokens(h, model_lines, &|i| model.line(i)).iter() {
                let c = wb.theme.token_style(t.scope).and_then(|r| r.foreground).map(style::c).unwrap_or(pal.editor_fg);
                let (a, b) = (vcol(&map, t.start).min(chars.len()), vcol(&map, t.end).min(chars.len()));
                if a < b {
                    colors[a..b].fill(c);
                }
            }
            let mut job = egui::text::LayoutJob::default();
            let mut i = 0;
            while i < chars.len() {
                let c = colors[i];
                let mut j = i;
                while j < chars.len() && colors[j] == c {
                    j += 1;
                }
                job.append(&chars[i..j].iter().collect::<String>(), 0.0, egui::TextFormat { font_id: font.clone(), color: c, ..Default::default() });
                i = j;
            }
            let galley = ui.fonts(|f| f.layout_job(job));
            tp.galley(pos2(x0, y + (lh - galley.size().y) / 2.0), galley, pal.editor_fg);
            if resp.clicked() {
                sticky_jump = Some(h);
            }
        }
        if !heads.is_empty() {
            // A soft shadow under the pinned rows separates them from the scrolling text.
            let bottom = rect.min.y + heads.len() as f32 * lh;
            painter.hline(rect.min.x..=lay.content.max.x, bottom - 0.5, Stroke::new(1.0_f32, pal.card_border));
            for s in 0..6 {
                let a = (40.0 * (1.0 - s as f32 / 6.0)) as u8;
                painter.hline(rect.min.x..=lay.content.max.x, bottom + s as f32 + 0.5, Stroke::new(1.0_f32, Color32::from_black_alpha(a)));
            }
        }
    }
    if let Some(h) = sticky_jump {
        doc.scroll.y = h as f32 * lh;
    }
    // Minimap: 1px per char, 2px per line, colored by token (VS Code renders characters).
    if let Some(mm) = lay.minimap {
        painter.rect_filled(mm, 0.0, pal.minimap_bg);
        let row_h = 2.0f32;
        let total_h = line_count as f32 * row_h;
        let visible_rows = (mm.height() / row_h) as usize;
        // Scroll the minimap with the editor when the file is taller than it.
        let ratio = if max_y > 0.0 { doc.scroll.y / max_y } else { 0.0 };
        let mm_first = if line_count > visible_rows { ((line_count - visible_rows) as f32 * ratio) as usize } else { 0 };
        let model = &doc.ed.model;
        for (k, line) in (mm_first..(mm_first + visible_rows).min(line_count)).enumerate() {
            let y = mm.min.y + k as f32 * row_h;
            let text = model.line(line);
            let toks = doc.tokens.tokens(line, model_lines, &|i| model.line(i)).to_vec();
            let chars: Vec<char> = text.chars().take(120).collect();
            let mut col_of = vec![pal.editor_fg; chars.len()];
            for t in &toks {
                let c = wb.theme.token_style(t.scope).and_then(|r| r.foreground).map(style::c).unwrap_or(pal.editor_fg);
                let (a, b) = (t.start.min(chars.len()), t.end.min(chars.len()));
                if a < b {
                    col_of[a..b].fill(c);
                }
            }
            let mut x = 0usize;
            let mut i = 0;
            while i < chars.len() {
                if chars[i].is_whitespace() {
                    x += if chars[i] == '\t' { tab } else { 1 };
                    i += 1;
                    continue;
                }
                let c = col_of[i];
                let mut j = i;
                while j < chars.len() && !chars[j].is_whitespace() && col_of[j] == c {
                    j += 1;
                }
                let w = (j - i) as f32 * 0.9;
                painter.rect_filled(Rect::from_min_size(pos2(mm.min.x + 4.0 + x as f32 * 0.9, y), vec2(w, row_h - 0.5)), 0.0, c.gamma_multiply(0.55));
                x += j - i;
                i = j;
            }
        }
        // Visible-area slider.
        let sy = mm.min.y + (first as f32 - mm_first as f32) * row_h;
        let sh = (view_h / lh) * row_h;
        let slider = Rect::from_min_size(pos2(mm.min.x, sy), vec2(mm.width(), sh.min(total_h.max(sh))));
        let mresp = ui.interact(mm, egui::Id::new(("minimap", gi)), Sense::click_and_drag());
        if mresp.hovered() || mresp.dragged() {
            painter.rect_filled(slider, 0.0, pal.scrollbar.gamma_multiply(0.6));
        } else {
            painter.rect_filled(slider, 0.0, pal.scrollbar.gamma_multiply(0.3));
        }
        if let Some(p) = mresp.interact_pointer_pos() {
            if mresp.clicked() || mresp.dragged() {
                let line = mm_first as f32 + (p.y - mm.min.y) / row_h;
                doc.scroll.y = ((line * lh) - view_h / 2.0).clamp(0.0, max_y);
            }
        }
    }
    // Vertical scrollbar with marks for diagnostics and the cursor (overview ruler).
    {
        let sb = lay.scrollbar;
        let total = max_y + view_h;
        let h = (view_h / total * sb.height()).max(20.0);
        let t = if max_y > 0.0 { doc.scroll.y / max_y } else { 0.0 };
        let thumb = Rect::from_min_size(pos2(sb.min.x, sb.min.y + t * (sb.height() - h)), vec2(sb.width(), h));
        let sresp = ui.interact(sb, egui::Id::new(("vscroll", gi)), Sense::click_and_drag());
        for d in &doc.diagnostics {
            let y = sb.min.y + d.range.start.0 as f32 / line_count.max(1) as f32 * sb.height();
            let col = if d.severity == DSev::Error {
                pal.error
            } else if d.severity == DSev::Warning {
                pal.warning
            } else {
                continue;
            };
            painter.rect_filled(Rect::from_min_size(pos2(sb.max.x - 5.0, y), vec2(5.0, 3.0)), 0.0, col);
        }
        let cy = sb.min.y + primary.head.line as f32 / line_count.max(1) as f32 * sb.height();
        painter.hline(sb.x_range(), cy, Stroke::new(2.0_f32, pal.cursor.gamma_multiply(0.6)));
        if max_y > 0.0 {
            painter.rect_filled(thumb, 0.0, if sresp.dragged() || sresp.hovered() { pal.scrollbar.gamma_multiply(1.4) } else { pal.scrollbar });
        }
        if sresp.dragged() {
            doc.scroll.y = (doc.scroll.y + sresp.drag_delta().y / (sb.height() - h).max(1.0) * max_y).clamp(0.0, max_y);
        } else if sresp.clicked() {
            if let Some(p) = sresp.interact_pointer_pos() {
                doc.scroll.y = (((p.y - sb.min.y) / sb.height()) * total - view_h / 2.0).clamp(0.0, max_y);
            }
        }
    }
    // Popups anchored at the cursor.
    let cursor_screen = {
        let h = primary.head;
        let text = doc.ed.model.line(h.line);
        pos2(lay.text_left - doc.scroll.x + doc.cursor_vcol(h.line, &text, h.col) as f32 * cw, rect.min.y + (h.line + 1) as f32 * lh - doc.scroll.y)
    };
    if active_group {
        wb.cursor_screen = Some(cursor_screen);
    }
    // Keyboard input to the editor.
    if active_group && focused && wb.quick.is_none() && wb.dialog.is_none() {
        editor_input(wb, ui, id);
    }
    // Find widget overlay.
    if active_group && wb.find.visible {
        find_widget(wb, ui, rect, lay.content.max.x - 10.0, id);
    }
    completion_widget(wb, ui, id);
    hover_widget(wb, ui, id);
    signature_widget(wb, ui, id);
    wb.actions.extend(actions);
}

impl Workbench {
    pub fn word_prefix_start(&self, id: u64) -> Position {
        let d = &self.docs[&id];
        let h = d.ed.primary().head;
        let chars: Vec<char> = d.ed.model.line(h.line).chars().collect();
        let mut c = h.col.min(chars.len());
        while c > 0 && (chars[c - 1].is_alphanumeric() || chars[c - 1] == '_') {
            c -= 1;
        }
        Position::new(h.line, c)
    }
}

fn editor_input(wb: &mut Workbench, ui: &mut egui::Ui, id: u64) {
    let events = ui.input(|i| i.events.clone());
    let mut typed_trigger = false;
    let mut sig_trigger = false;
    let mut changed_line: Option<usize> = None;
    let page = ((ui.max_rect().height() / wb.line_height) as isize - 2).max(1);
    for ev in events {
        let Some(doc) = wb.docs.get_mut(&id) else { return };
        let before_line = doc.ed.selections.iter().map(|s| s.start().line).min().unwrap_or(0);
        let v0 = doc.version();
        match ev {
            Event::Text(t) => {
                if t.chars().all(|c| c.is_control()) {
                    continue;
                }
                doc.ed.type_text(&t);
                let c = t.chars().last().unwrap_or(' ');
                if c == '(' || c == ',' {
                    sig_trigger = true;
                } else if c == ')' {
                    wb.signature = None;
                }
                if c.is_alphanumeric() || c == '_' || c == '.' || c == ':' {
                    typed_trigger = true;
                } else {
                    wb.completion = None;
                }
            }
            Event::Copy => {
                let t = doc.ed.copy_text();
                ui.ctx().copy_text(t);
            }
            Event::Cut => {
                let t = doc.ed.cut();
                ui.ctx().copy_text(t);
            }
            Event::Paste(s) => doc.ed.paste(&s),
            Event::Key { key, pressed: true, modifiers: m, .. } => {
                let word = m.ctrl || m.alt && cfg!(target_os = "macos");
                // Suggest widget navigation.
                if let Some(cmp) = wb.completion.as_mut().filter(|c| c.doc == id) {
                    let n = filtered(wb_ref_items(&cmp.items), &current_prefix(doc, cmp.anchor)).len();
                    match key {
                        Key::ArrowDown => {
                            cmp.selected = (cmp.selected + 1) % n.max(1);
                            continue;
                        }
                        Key::ArrowUp => {
                            cmp.selected = (cmp.selected + n.max(1) - 1) % n.max(1);
                            continue;
                        }
                        Key::Enter | Key::Tab => {
                            let items = cmp.items.clone();
                            let anchor = cmp.anchor;
                            let sel = cmp.selected;
                            let prefix = current_prefix(doc, anchor);
                            let f = filtered(&items, &prefix);
                            if let Some(&i) = f.get(sel) {
                                accept_completion(doc, &items[i], anchor);
                            }
                            wb.completion = None;
                            changed_line = Some(changed_line.unwrap_or(usize::MAX).min(before_line));
                            continue;
                        }
                        Key::Escape => {
                            wb.completion = None;
                            continue;
                        }
                        _ => {}
                    }
                }
                let s = m.shift;
                match key {
                    Key::ArrowLeft if !m.alt => {
                        if word {
                            doc.ed.move_word(false, s)
                        } else {
                            doc.ed.move_left(s)
                        }
                    }
                    Key::ArrowRight if !m.alt => {
                        if word {
                            doc.ed.move_word(true, s)
                        } else {
                            doc.ed.move_right(s)
                        }
                    }
                    Key::ArrowUp if !m.alt && !m.ctrl => doc.ed.move_vertical(-1, s),
                    Key::ArrowDown if !m.alt && !m.ctrl => doc.ed.move_vertical(1, s),
                    Key::ArrowUp if m.ctrl && !m.alt && !s => doc.scroll.y = (doc.scroll.y - wb.line_height).max(0.0),
                    Key::ArrowDown if m.ctrl && !m.alt && !s => doc.scroll.y += wb.line_height,
                    Key::PageUp => {
                        doc.ed.move_vertical(-page, s);
                        doc.scroll.y = (doc.scroll.y - page as f32 * wb.line_height).max(0.0);
                    }
                    Key::PageDown => {
                        doc.ed.move_vertical(page, s);
                        doc.scroll.y += page as f32 * wb.line_height;
                    }
                    Key::Home => {
                        if m.ctrl {
                            doc.ed.move_doc(false, s)
                        } else {
                            doc.ed.move_home(s)
                        }
                    }
                    Key::End => {
                        if m.ctrl {
                            doc.ed.move_doc(true, s)
                        } else {
                            doc.ed.move_end(s)
                        }
                    }
                    Key::Backspace => {
                        if word {
                            doc.ed.delete_word_left()
                        } else {
                            doc.ed.backspace()
                        }
                        if wb.completion.is_some() {
                            typed_trigger = true;
                        }
                    }
                    Key::Delete => {
                        if word {
                            doc.ed.delete_word_right()
                        } else {
                            doc.ed.delete_forward()
                        }
                    }
                    Key::Enter if !m.ctrl && !m.alt => {
                        if m.shift {
                            doc.ed.move_end(false);
                        }
                        doc.ed.newline()
                    }
                    Key::Tab if !m.ctrl && !m.shift => {
                        if !next_snippet_field(doc) {
                            doc.ed.tab()
                        }
                    }
                    Key::Escape => {
                        doc.snippet_fields.clear();
                        if wb.find.visible {
                            wb.find.visible = false;
                        } else if doc.ed.selections.len() > 1 {
                            let p = doc.ed.primary();
                            doc.ed.selections = vec![p];
                        } else if !doc.ed.primary().is_empty() {
                            let p = doc.ed.primary().head;
                            doc.ed.set_cursor(p, false);
                        }
                        wb.hover = None;
                    }
                    _ => continue,
                }
                doc.reveal = true;
            }
            _ => continue,
        }
        let doc = wb.docs.get_mut(&id).unwrap();
        doc.reveal = true;
        if doc.version() != v0 {
            let after = doc.ed.selections.iter().map(|s| s.start().line).min().unwrap_or(0);
            let l = before_line.min(after).saturating_sub(1);
            changed_line = Some(changed_line.map(|c: usize| c.min(l)).unwrap_or(l));
        }
        wb.last_activity = Instant::now();
    }
    if let Some(l) = changed_line {
        if let Some(d) = wb.docs.get_mut(&id) {
            d.changed_from(l);
            d.seen_version = d.version();
        }
    }
    if sig_trigger {
        wb.request_signature(id);
    }
    if typed_trigger {
        let anchor = wb.word_prefix_start(id);
        let keep = wb.completion.as_ref().map(|c| c.doc == id && c.anchor == anchor).unwrap_or(false);
        let at_dot = wb.docs.get(&id).map(|d| {
            let h = d.ed.primary().head;
            d.ed.model.line(h.line).chars().nth(h.col.wrapping_sub(1)).map(|c| c == '.' || c == ':').unwrap_or(false)
        });
        if !keep || at_dot == Some(true) {
            wb.request_completion(id);
        }
        if let Some(c) = wb.completion.as_mut() {
            c.selected = 0;
        }
    }
}

fn wb_ref_items(v: &[CompletionItem]) -> &[CompletionItem] {
    v
}

fn current_prefix(doc: &super::document::Document, anchor: Position) -> String {
    let h = doc.ed.primary().head;
    if h.line != anchor.line || h.col < anchor.col {
        return String::new();
    }
    doc.ed.model.line(h.line).chars().skip(anchor.col).take(h.col - anchor.col).collect()
}

/// Items matching the typed prefix, best first (VS Code's suggest widget filters with the
/// fuzzy scorer and falls back to the server's sortText).
pub fn filtered(items: &[CompletionItem], prefix: &str) -> Vec<usize> {
    let mut v: Vec<(i32, usize)> =
        items.iter().enumerate().filter_map(|(i, it)| rustide_files::fuzzy::score(prefix, &it.filter_text).map(|(s, _)| (s, i))).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| items[a.1].sort_text.cmp(&items[b.1].sort_text)));
    v.into_iter().map(|(_, i)| i).take(200).collect()
}

fn accept_completion(doc: &mut super::document::Document, item: &CompletionItem, anchor: Position) {
    let h = doc.ed.primary().head;
    let (start, end) = match &item.range {
        Some(r) if r.start.0 == h.line => {
            let line = doc.ed.model.line(h.line);
            (Position::new(h.line, rustide_rpc::utf16_to_char(&line, r.start.1)), h)
        }
        _ => (anchor, h),
    };
    let a = doc.ed.model.offset_of(start);
    let b = doc.ed.model.offset_of(end);
    let (text, fields) = if item.snippet {
        insert_snippet_text(doc, start.line, &item.insert_text)
    } else {
        let n = item.insert_text.chars().count();
        (item.insert_text.clone(), vec![(n, n)])
    };
    doc.ed.replace_ranges(vec![(a, b, text.clone())]);
    // Offsets are bytes; fields are char ranges inside the inserted text.
    let byte = |c: usize| a + text.char_indices().nth(c).map(|(i, _)| i).unwrap_or(text.len());
    let fields: Vec<(usize, usize)> = fields.iter().map(|&(s, e)| (byte(s), byte(e))).collect();
    select_bytes(doc, fields[0]);
    let len = doc_len(doc);
    doc.snippet_fields = fields[1..].iter().map(|&(s, e)| (len - s, len - e)).collect();
}

fn doc_len(doc: &super::document::Document) -> usize {
    let last = doc.ed.model.line_count().saturating_sub(1);
    doc.ed.model.offset_of(Position::new(last, doc.ed.model.line_len_chars(last)))
}

fn select_bytes(doc: &mut super::document::Document, (s, e): (usize, usize)) {
    let fs = doc.ed.model.position_of(s);
    let fe = doc.ed.model.position_of(e);
    doc.ed.set_cursor(fs, false);
    if fe != fs {
        doc.ed.set_cursor(fe, true);
    }
}

/// Tab inside a snippet: selects its next field. False when there is none left to visit or the
/// cursor already went past it (the snippet session then ends).
pub fn next_snippet_field(doc: &mut super::document::Document) -> bool {
    if doc.snippet_fields.is_empty() {
        return false;
    }
    let (ds, de) = doc.snippet_fields.remove(0);
    let len = doc_len(doc);
    let cur = doc.ed.model.offset_of(doc.ed.primary().head);
    if ds > len || cur > len - ds {
        doc.snippet_fields.clear();
        return false;
    }
    select_bytes(doc, (len - ds, len - de.min(ds)));
    true
}

/// Expands a snippet for insertion on `line`: later lines keep that line's indentation and
/// tabs follow the document's indentation setting. Fields come back in Tab order.
pub fn insert_snippet_text(doc: &super::document::Document, line: usize, body: &str) -> (String, Vec<(usize, usize)>) {
    let indent: String = doc.ed.model.line(line).chars().take_while(|c| c.is_whitespace()).collect();
    let unit = if doc.ed.options.insert_spaces { " ".repeat(doc.ed.options.tab_size) } else { "\t".into() };
    let file = doc.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let var = |v: &str| match v {
        "TM_FILENAME" => Some(file.clone()),
        "TM_FILENAME_BASE" => Some(file.rsplit_once('.').map(|x| x.0.to_string()).unwrap_or(file.clone())),
        "TM_LINE_NUMBER" => Some((line + 1).to_string()),
        "TM_CURRENT_LINE" => Some(doc.ed.model.line(line)),
        _ => None,
    };
    let (text, fields) = rustide_text::snippet::expand_fields(body, &var);
    // Re-indent, remembering where each original char lands in the output.
    let mut out = String::new();
    let mut map = Vec::with_capacity(text.len() + 1);
    let mut count = 0usize;
    for ch in text.chars() {
        map.push(count);
        let piece: String = match ch {
            '\t' => unit.clone(),
            '\n' => format!("\n{indent}"),
            c => c.to_string(),
        };
        count += piece.chars().count();
        out.push_str(&piece);
    }
    map.push(count);
    let at = |c: usize| map.get(c).copied().unwrap_or(count);
    (out, fields.into_iter().map(|(s, e)| (at(s), at(e))).collect())
}
fn completion_widget(wb: &mut Workbench, ui: &mut egui::Ui, id: u64) {
    let Some(cmp) = &wb.completion else { return };
    if cmp.doc != id {
        return;
    }
    let Some(doc) = wb.docs.get(&id) else { return };
    let prefix = current_prefix(doc, cmp.anchor);
    let idx = filtered(&cmp.items, &prefix);
    if idx.is_empty() {
        return;
    }
    let pal = wb.pal.clone();
    let pos = wb.cursor_screen.unwrap_or(cmp.screen);
    let selected = cmp.selected.min(idx.len() - 1);
    let items = cmp.items.clone();
    let mut accept: Option<usize> = None;
    egui::Area::new(egui::Id::new("suggest")).fixed_pos(pos).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
        egui::Frame::NONE.fill(pal.widget_bg).stroke(Stroke::new(1.0_f32, pal.widget_border)).corner_radius(style::RADIUS_CONTROL).show(ui, |ui| {
            ui.set_width(430.0);
            let row = 22.0;
            let visible = 12usize;
            let start = selected.saturating_sub(visible - 1);
            for (k, &i) in idx.iter().enumerate().skip(start).take(visible) {
                let it = &items[i];
                let (r, resp) = ui.allocate_exact_size(vec2(430.0, row), Sense::click());
                if k == selected {
                    ui.painter().rect_filled(r, 0.0, pal.list_active);
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, 0.0, pal.list_hover);
                }
                ui.painter().text(
                    pos2(r.min.x + 6.0, r.center().y),
                    Align2::LEFT_CENTER,
                    rustide_lsp::completion_kind_label(it.kind),
                    FontId::proportional(10.5),
                    pal.list_highlight,
                );
                ui.painter().text(pos2(r.min.x + 58.0, r.center().y), Align2::LEFT_CENTER, &it.label, FontId::monospace(13.0), pal.fg);
                if k == selected && !it.detail.is_empty() {
                    let d: String = it.detail.chars().take(40).collect();
                    ui.painter().text(pos2(r.max.x - 6.0, r.center().y), Align2::RIGHT_CENTER, d, FontId::proportional(11.5), pal.desc);
                }
                if resp.clicked() {
                    accept = Some(i);
                }
            }
        });
    });
    if let Some(i) = accept {
        let anchor = wb.completion.as_ref().unwrap().anchor;
        if let Some(doc) = wb.docs.get_mut(&id) {
            accept_completion(doc, &items[i], anchor);
            doc.changed_from(anchor.line);
        }
        wb.completion = None;
    }
}

/// The signature of the call being typed, above the cursor, with the current parameter marked.
fn signature_widget(wb: &mut Workbench, ui: &mut egui::Ui, id: u64) {
    let Some((doc, line, s)) = &wb.signature else { return };
    let cur = wb.docs.get(doc).map(|d| d.ed.primary().head.line);
    if *doc != id || cur != Some(*line) || ui.input(|i| i.key_pressed(Key::Escape)) {
        wb.signature = None;
        return;
    }
    let Some(at) = wb.cursor_screen else { return };
    let pal = wb.pal.clone();
    let font = FontId::monospace(wb.font_size * 0.95);
    let mut job = egui::text::LayoutJob::default();
    let chars: Vec<char> = s.label.chars().collect();
    let (a, b) = s.active.unwrap_or((0, 0));
    let (a, b) = (a.min(chars.len()), b.min(chars.len()).max(a.min(chars.len())));
    let part = |r: &[char]| r.iter().collect::<String>();
    job.append(&part(&chars[..a]), 0.0, egui::TextFormat::simple(font.clone(), pal.editor_fg));
    job.append(
        &part(&chars[a..b]),
        0.0,
        egui::TextFormat { font_id: font.clone(), color: pal.accent, underline: Stroke::new(1.0_f32, pal.accent), ..Default::default() },
    );
    job.append(&part(&chars[b..]), 0.0, egui::TextFormat::simple(font, pal.editor_fg));
    job.wrap.max_width = 640.0;
    let doc_text = s.doc.lines().take(4).collect::<Vec<_>>().join("\n");
    let lh = wb.line_height;
    egui::Area::new(egui::Id::new("signature")).fixed_pos(pos2(at.x - 12.0, at.y - lh - 6.0)).pivot(Align2::LEFT_BOTTOM).order(egui::Order::Tooltip).show(
        ui.ctx(),
        |ui| {
            egui::Frame::NONE
                .fill(pal.widget_bg)
                .stroke(Stroke::new(1.0_f32, pal.card_border))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.label(job);
                    if !doc_text.trim().is_empty() {
                        ui.add_space(2.0);
                        ui.label(egui::RichText::new(doc_text).size(12.0).color(pal.desc));
                    }
                });
        },
    );
}

fn hover_widget(wb: &mut Workbench, ui: &mut egui::Ui, id: u64) {
    // Start a hover request when the mouse rested long enough.
    let delay = wb.settings.get("editor.hover.delay").as_u64().unwrap_or(300);
    if let Some((d, p, t, sp)) = wb.hover_probe {
        if d == id && t.elapsed() >= Duration::from_millis(delay) && wb.hover.as_ref().map(|h| h.pos != p).unwrap_or(true) {
            // Diagnostics under the mouse show right away; the language server adds its hover.
            let diag_text: Vec<String> = wb
                .docs
                .get(&id)
                .map(|doc| {
                    let line = doc.ed.model.line(p.line);
                    let c16 = rustide_rpc::char_to_utf16(&line, p.col);
                    doc.diagnostics
                        .iter()
                        .filter(|g| {
                            (g.range.start.0, g.range.start.1) <= (p.line, c16) && (p.line, c16) <= (g.range.end.0, g.range.end.1.max(g.range.start.1 + 1))
                        })
                        .map(|g| format!("{} {}{}", g.message, g.source, if g.code.is_empty() { String::new() } else { format!("({})", g.code) }))
                        .collect()
                })
                .unwrap_or_default();
            wb.hover = Some(Hover { doc: id, text: diag_text.join("\n"), at: sp, pos: p });
            wb.request_hover(id, p);
        }
    }
    let Some(h) = &wb.hover else { return };
    if h.doc != id || h.text.trim().is_empty() {
        return;
    }
    let pal = wb.pal.clone();
    let text = h.text.clone();
    let at = pos2(h.at.x, h.at.y + 8.0);
    egui::Area::new(egui::Id::new("hover")).fixed_pos(at).order(egui::Order::Tooltip).show(ui.ctx(), |ui| {
        egui::Frame::NONE.fill(pal.widget_bg).stroke(Stroke::new(1.0_f32, pal.widget_border)).inner_margin(8).corner_radius(style::RADIUS_CONTROL).show(
            ui,
            |ui| {
                ui.set_max_width(560.0);
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    let mut in_code = false;
                    for line in text.lines().take(200) {
                        if line.trim_start().starts_with("```") {
                            in_code = !in_code;
                            continue;
                        }
                        if in_code {
                            ui.label(egui::RichText::new(line).monospace().color(pal.editor_fg));
                        } else if line.starts_with("---") {
                            ui.separator();
                        } else {
                            ui.label(egui::RichText::new(line.replace("**", "").replace('`', "")).color(pal.fg));
                        }
                    }
                });
            },
        );
    });
}

fn find_widget(wb: &mut Workbench, ui: &mut egui::Ui, rect: Rect, right: f32, id: u64) {
    let pal = wb.pal.clone();
    // Recompute matches when the query, options or text changed.
    if let Some(doc) = wb.docs.get(&id) {
        let key = (id, doc.version(), wb.find.opts.query.clone(), wb.find.opts.regex, wb.find.opts.match_case, wb.find.opts.whole_word);
        if key != wb.find.key {
            wb.find.matches = find_all(&doc.ed.model.text(), &wb.find.opts, 19_999);
            let cur = doc.ed.model.offset_of(doc.ed.primary().start());
            wb.find.current = wb.find.matches.iter().position(|m| m.0 >= cur).or(if wb.find.matches.is_empty() { None } else { Some(0) });
            wb.find.key = key;
        }
    }
    let w = 420.0;
    let pos = pos2(right - w, rect.min.y);
    let mut next = false;
    let mut prev = false;
    let mut replace_one = false;
    let mut replace_all = false;
    let mut close = false;
    egui::Area::new(egui::Id::new("find-widget")).fixed_pos(pos).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
        egui::Frame::NONE.fill(pal.widget_bg).stroke(Stroke::new(1.0_f32, pal.widget_border)).inner_margin(egui::Margin::symmetric(6, 4)).show(ui, |ui| {
            ui.set_width(w - 12.0);
            ui.horizontal(|ui| {
                let arrow = if wb.find.replace_visible { "⌄" } else { "›" };
                if ui.add(egui::Button::new(arrow).frame(false)).on_hover_text("Mostrar substituir").clicked() {
                    wb.find.replace_visible = !wb.find.replace_visible;
                }
                let te = ui.add(
                    egui::TextEdit::singleline(&mut wb.find.opts.query)
                        .hint_text(egui::RichText::new("Localizar").color(pal.desc))
                        .desired_width(170.0)
                        .id(egui::Id::new("find-input")),
                );
                if wb.find.focus_request {
                    te.request_focus();
                    wb.find.focus_request = false;
                }
                wb.find.input_focused = te.has_focus();
                if te.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    if ui.input(|i| i.modifiers.shift) {
                        prev = true;
                    } else {
                        next = true;
                    }
                    te.request_focus();
                }
                for (label, val, tip) in [("Aa", 0, "Diferenciar maiúsculas"), ("ab", 1, "Palavra inteira"), (".*", 2, "Expressão regular")] {
                    let on = match val {
                        0 => &mut wb.find.opts.match_case,
                        1 => &mut wb.find.opts.whole_word,
                        _ => &mut wb.find.opts.regex,
                    };
                    let b = egui::Button::new(egui::RichText::new(label).size(11.5))
                        .fill(if *on { pal.button_bg.gamma_multiply(0.6) } else { Color32::TRANSPARENT })
                        .min_size(vec2(22.0, 20.0));
                    if ui.add(b).on_hover_text(tip).clicked() {
                        *on = !*on;
                    }
                }
                let count = if wb.find.opts.query.is_empty() || wb.find.matches.is_empty() {
                    "Nenhum resultado".to_string()
                } else {
                    format!("{} of {}", wb.find.current.map(|c| c + 1).unwrap_or(0), wb.find.matches.len())
                };
                ui.label(egui::RichText::new(count).size(11.5).color(if wb.find.matches.is_empty() && !wb.find.opts.query.is_empty() {
                    pal.error
                } else {
                    pal.desc
                }));
                if ui.add(egui::Button::new("↑").frame(false)).on_hover_text("Anterior (Shift+Enter)").clicked() {
                    prev = true;
                }
                if ui.add(egui::Button::new("↓").frame(false)).on_hover_text("Próximo (Enter)").clicked() {
                    next = true;
                }
                if ui.add(egui::Button::new("✕").frame(false)).on_hover_text("Fechar (Esc)").clicked() {
                    close = true;
                }
            });
            if wb.find.replace_visible {
                ui.horizontal(|ui| {
                    ui.add_space(18.0);
                    ui.add(egui::TextEdit::singleline(&mut wb.find.replace).hint_text(egui::RichText::new("Substituir").color(pal.desc)).desired_width(170.0));
                    if ui.button("Substituir").clicked() {
                        replace_one = true;
                    }
                    if ui.button("Tudo").on_hover_text("Substituir tudo").clicked() {
                        replace_all = true;
                    }
                });
            }
        });
    });
    if close {
        wb.find.visible = false;
        wb.editor_focus_request = true;
    }
    if next {
        wb.find_step(id, true);
    }
    if prev {
        wb.find_step(id, false);
    }
    if replace_one || replace_all {
        wb.find_replace(id, replace_all);
    }
}

impl Workbench {
    pub fn find_step(&mut self, id: u64, forward: bool) {
        if self.find.matches.is_empty() {
            return;
        }
        let n = self.find.matches.len();
        let Some(doc) = self.docs.get_mut(&id) else { return };
        let cur_end = doc.ed.model.offset_of(doc.ed.primary().end());
        let cur_start = doc.ed.model.offset_of(doc.ed.primary().start());
        let i = if forward {
            self.find.matches.iter().position(|m| m.0 >= cur_end).unwrap_or(0)
        } else {
            self.find.matches.iter().rposition(|m| m.1 <= cur_start).unwrap_or(n - 1)
        };
        let (a, b) = self.find.matches[i];
        let pa = doc.ed.model.position_of(a);
        let pb = doc.ed.model.position_of(b);
        doc.ed.selections = vec![Selection::new(pa, pb)];
        doc.reveal = true;
        self.find.current = Some(i);
    }

    pub fn find_replace(&mut self, id: u64, all: bool) {
        let opts = self.find.opts.clone();
        let rep = self.find.replace.clone();
        let Some(doc) = self.docs.get_mut(&id) else { return };
        let text = doc.ed.model.text();
        if all {
            let edits: Vec<(usize, usize, String)> =
                self.find.matches.iter().map(|&(a, b)| (a, b, rustide_text::find::replacement_for(&text, (a, b), &opts, &rep))).collect();
            let n = edits.len();
            doc.ed.replace_ranges(edits);
            doc.changed_from(0);
            self.status(&format!("{n} ocorrências substituídas"));
        } else if let Some(i) = self.find.current {
            let (a, b) = self.find.matches[i];
            let sel = (doc.ed.model.offset_of(doc.ed.primary().start()), doc.ed.model.offset_of(doc.ed.primary().end()));
            if sel == (a, b) {
                let r = rustide_text::find::replacement_for(&text, (a, b), &opts, &rep);
                doc.ed.replace_ranges(vec![(a, b, r.clone())]);
                let p = doc.ed.model.position_of(a + r.len());
                doc.ed.set_cursor(p, false);
                doc.changed_from(0);
            }
            self.find.key = Default::default();
            if let Some(doc) = self.docs.get(&id) {
                self.find.matches = find_all(&doc.ed.model.text(), &self.find.opts, 19_999);
            }
            self.find_step(id, true);
        }
    }
}

#[cfg(test)]
mod snippet_tests {
    use super::*;

    #[test]
    fn accepting_a_snippet_indents_and_selects_the_first_field() {
        let mut doc = super::super::document::Document::new(1, Some("a.rs".into()), "    fn\n", "UTF-8", "rust");
        doc.ed.options.insert_spaces = true;
        doc.ed.options.tab_size = 4;
        doc.ed.set_cursor(Position::new(0, 6), false);
        let item = CompletionItem {
            label: "fn".into(),
            kind: 15,
            detail: String::new(),
            insert_text: "fn ${1:nome}() {\n\t$0\n}".into(),
            range: None,
            sort_text: String::new(),
            filter_text: "fn".into(),
            snippet: true,
        };
        accept_completion(&mut doc, &item, Position::new(0, 4));
        assert_eq!(doc.ed.model.text(), "    fn nome() {\n        \n    }\n");
        let s = doc.ed.primary();
        assert_eq!((s.anchor, s.head), (Position::new(0, 7), Position::new(0, 11)));
        // Typing over the first field keeps the next one ($0) in place, and Tab gets there.
        doc.ed.type_text("soma");
        doc.ed.type_text("_total");
        assert!(next_snippet_field(&mut doc));
        assert_eq!(doc.ed.primary().head, Position::new(1, 8));
        assert!(!next_snippet_field(&mut doc));
    }
}
