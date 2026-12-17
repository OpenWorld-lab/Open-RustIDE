//! The panel: Problems, Output, Debug Console and Terminal (VS Code `workbench/browser/parts/panel`,
//! `contrib/markers`, `contrib/output`, `contrib/debug/browser/repl.ts`, `contrib/terminal`).

use super::icons::{self, Icon};
use super::style;
use super::{Action, Focus, PanelView, TermTab, Workbench};
use eframe::egui::{self, pos2, vec2, Align2, Event, FontId, Key, Rect, RichText, Sense, Stroke};
use ferrite_text::Position;
use std::path::PathBuf;

pub fn terminal_id() -> egui::Id {
    egui::Id::new("ferrite-terminal")
}

pub fn show(wb: &mut Workbench, ui: &mut egui::Ui) {
    let pal = wb.pal.clone();
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, 0.0, pal.panel_bg);
    let title_h = 35.0;
    let tr = Rect::from_min_size(rect.min, vec2(rect.width(), title_h));
    let mut x = tr.min.x + 12.0;
    let problems = wb.problems.values().map(|v| v.len()).sum::<usize>();
    for (view, label) in [(PanelView::Problems, "PROBLEMS"), (PanelView::Output, "OUTPUT"), (PanelView::DebugConsole, "DEBUG CONSOLE"), (PanelView::Terminal, "TERMINAL")] {
        let g = ui.painter().layout_no_wrap(label.into(), FontId::proportional(11.0), pal.fg);
        let extra = if view == PanelView::Problems && problems > 0 { 24.0 } else { 0.0 };
        let r = Rect::from_min_size(pos2(x, tr.min.y), vec2(g.size().x + 16.0 + extra, title_h));
        let resp = ui.interact(r, egui::Id::new(("panel-tab", label)), Sense::click());
        let active = wb.panel_view == view;
        let col = if active || resp.hovered() { pal.panel_title_active } else { pal.desc };
        ui.painter().text(pos2(r.min.x + 8.0, r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(11.0), col);
        if extra > 0.0 {
            let b = Rect::from_center_size(pos2(r.max.x - 14.0, r.center().y), vec2(18.0, 16.0));
            ui.painter().rect_filled(b, 8.0, pal.badge_bg);
            ui.painter().text(b.center(), Align2::CENTER_CENTER, problems.to_string(), FontId::proportional(10.5), pal.badge_fg);
        }
        if active {
            ui.painter().hline(pos2(r.min.x + 8.0, 0.0).x..=r.max.x - 8.0, r.max.y - 6.0, Stroke::new(1.0, pal.tab_border_top));
        }
        if resp.clicked() {
            wb.panel_view = view;
        }
        x = r.max.x + 6.0;
    }
    // Panel actions (right side).
    let mut slot = 0.0;
    let mut action = |ui: &mut egui::Ui, icon: Icon, tip: &str| -> bool {
        let b = Rect::from_center_size(pos2(tr.max.x - 18.0 - slot * 26.0, tr.center().y), vec2(22.0, 22.0));
        slot += 1.0;
        let r = ui.interact(b, egui::Id::new(("panel-action", tip)), Sense::click()).on_hover_text(tip);
        if r.hovered() {
            ui.painter().rect_filled(b, 4.0, pal.list_hover);
        }
        icons::paint(ui.painter(), b.shrink(4.0), icon, pal.fg);
        r.clicked()
    };
    if action(ui, Icon::Close, "Hide Panel") {
        wb.panel_visible = false;
    }
    if action(ui, Icon::Maximize, "Maximize Panel Size") {
        wb.panel_maximized = !wb.panel_maximized;
    }
    if wb.panel_view == PanelView::Terminal {
        if action(ui, Icon::Trash, "Kill Terminal") {
            wb.actions.push(Action::Run("workbench.action.terminal.kill".into(), None));
        }
        if action(ui, Icon::Plus, "New Terminal (Ctrl+Shift+`)") {
            wb.actions.push(Action::Run("workbench.action.terminal.new".into(), None));
        }
    }
    if wb.panel_view == PanelView::Output || wb.panel_view == PanelView::DebugConsole {
        if action(ui, Icon::Trash, "Clear") {
            if wb.panel_view == PanelView::Output {
                let ch = wb.output_channel.clone();
                wb.output.retain(|(c, _)| *c != ch);
            } else {
                wb.debug.console.clear();
            }
        }
    }
    let body = Rect::from_min_max(pos2(rect.min.x, tr.max.y), rect.max);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body.shrink2(vec2(0.0, 0.0))).id_salt("panel-body"));
    child.set_clip_rect(body);
    match wb.panel_view {
        PanelView::Problems => problems_view(wb, &mut child),
        PanelView::Output => output_view(wb, &mut child, tr),
        PanelView::DebugConsole => debug_console(wb, &mut child),
        PanelView::Terminal => terminal_view(wb, &mut child, body, tr),
    }
}

fn problems_view(wb: &mut Workbench, ui: &mut egui::Ui) {
    let pal = wb.pal.clone();
    if wb.problems.is_empty() {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            ui.label(RichText::new("No problems have been detected in the workspace.").color(pal.desc));
        });
        return;
    }
    let mut open: Option<(PathBuf, Position)> = None;
    let root = wb.folder.clone();
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        for (path, diags) in &wb.problems {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), style::LIST_ROW_HEIGHT), Sense::hover());
            icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 14.0, r.center().y), vec2(14.0, 14.0)), Icon::ChevronDown, pal.fg);
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let nr = ui.painter().text(pos2(r.min.x + 26.0, r.center().y), Align2::LEFT_CENTER, &name, FontId::proportional(style::UI_FONT), pal.fg);
            let dir = path.parent().map(|p| root.as_ref().and_then(|f| p.strip_prefix(f).ok()).unwrap_or(p).to_string_lossy().into_owned()).unwrap_or_default();
            let dr = ui.painter().text(pos2(nr.max.x + 6.0, r.center().y), Align2::LEFT_CENTER, dir, FontId::proportional(12.0), pal.desc);
            let b = Rect::from_center_size(pos2(dr.max.x + 16.0, r.center().y), vec2(20.0, 16.0));
            ui.painter().rect_filled(b, 8.0, pal.badge_bg);
            ui.painter().text(b.center(), Align2::CENTER_CENTER, diags.len().to_string(), FontId::proportional(10.5), pal.badge_fg);
            let mut sorted = diags.clone();
            sorted.sort_by_key(|d| (d.severity, d.range.start.0));
            for d in sorted {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), style::LIST_ROW_HEIGHT), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, 0.0, pal.list_hover);
                }
                let (icon, col) = match d.severity {
                    ferrite_lsp::Severity::Error => (Icon::Error, pal.error),
                    ferrite_lsp::Severity::Warning => (Icon::Warning, pal.warning),
                    _ => (Icon::Info, pal.info),
                };
                icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 40.0, r.center().y), vec2(14.0, 14.0)), icon, col);
                let msg = d.message.lines().next().unwrap_or("").to_string();
                let mr = ui.painter().text(pos2(r.min.x + 54.0, r.center().y), Align2::LEFT_CENTER, msg, FontId::proportional(style::UI_FONT), pal.fg);
                let src = format!("{}{} [Ln {}, Col {}]", d.source, if d.code.is_empty() { String::new() } else { format!("({})", d.code) }, d.range.start.0 + 1, d.range.start.1 + 1);
                ui.painter().text(pos2(mr.max.x + 8.0, r.center().y), Align2::LEFT_CENTER, src, FontId::proportional(12.0), pal.desc);
                if resp.clicked() {
                    open = Some((path.clone(), Position::new(d.range.start.0, d.range.start.1)));
                }
            }
        }
    });
    if let Some((p, pos)) = open {
        wb.actions.push(Action::Open { path: p, pos: Some(pos), preview: true });
    }
}

fn output_view(wb: &mut Workbench, ui: &mut egui::Ui, title: Rect) {
    let pal = wb.pal.clone();
    let mut channels: Vec<String> = wb.output.iter().map(|(c, _)| c.clone()).collect();
    channels.sort();
    channels.dedup();
    if !channels.contains(&wb.output_channel) {
        channels.push(wb.output_channel.clone());
    }
    // Channel picker in the title bar.
    let picker = Rect::from_min_size(pos2(title.max.x - 330.0, title.min.y + 6.0), vec2(170.0, 22.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(picker).id_salt("output-channel"));
    egui::ComboBox::from_id_salt("output-channel-box").selected_text(&wb.output_channel).width(160.0).show_ui(&mut child, |ui| {
        for c in &channels {
            ui.selectable_value(&mut wb.output_channel, c.clone(), c);
        }
    });
    let lines: Vec<&String> = wb.output.iter().filter(|(c, _)| *c == wb.output_channel).map(|(_, l)| l).collect();
    let row = wb.line_height.max(16.0);
    egui::ScrollArea::vertical().auto_shrink([false, false]).stick_to_bottom(true).show_rows(ui, row, lines.len(), |ui, range| {
        for l in &lines[range] {
            ui.add_space(0.0);
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.label(RichText::new(l.as_str()).monospace().size(wb.font_size - 1.0).color(pal.fg));
            });
        }
    });
}

fn debug_console(wb: &mut Workbench, ui: &mut egui::Ui) {
    let pal = wb.pal.clone();
    let avail = ui.available_height();
    egui::ScrollArea::vertical().auto_shrink([false, false]).stick_to_bottom(true).max_height(avail - 30.0).show(ui, |ui| {
        for (cat, text) in &wb.debug.console {
            let col = match cat.as_str() {
                "stderr" => pal.error,
                "console" => pal.list_highlight,
                "repl" => pal.desc,
                _ => pal.fg,
            };
            for l in text.trim_end_matches('\n').lines() {
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    ui.label(RichText::new(l).monospace().size(wb.font_size - 1.0).color(col));
                });
            }
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(RichText::new("›").color(pal.list_highlight));
        let hint = if wb.debug.active() { "Evaluate expression" } else { "Start a debug session to evaluate expressions" };
        let te = ui.add(egui::TextEdit::singleline(&mut wb.debug.repl_input).hint_text(hint).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
        if te.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !wb.debug.repl_input.is_empty() {
            let expr = std::mem::take(&mut wb.debug.repl_input);
            let frame = wb.debug.frames.get(wb.debug.current_frame).map(|f| f.id);
            if let Some(c) = wb.debug.client.as_mut() {
                c.evaluate(&expr, frame);
            }
            te.request_focus();
        }
    });
}

impl Workbench {
    pub fn new_terminal(&mut self, cwd: Option<PathBuf>) {
        let profile = self.settings.string("terminal.integrated.defaultProfile.windows");
        let (shell, args) = ferrite_terminal::default_shell(&profile);
        let cwd = cwd.or_else(|| self.folder.clone()).or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
        let scrollback = self.settings.get("terminal.integrated.scrollback").as_u64().unwrap_or(1000) as usize;
        match ferrite_terminal::Terminal::spawn(&shell, &args, &cwd, 100, 20, scrollback) {
            Ok(t) => {
                let title = t.shell_name.clone();
                self.terminals.push(TermTab { term: t, title, scroll_offset: 0 });
                self.active_terminal = self.terminals.len() - 1;
                self.panel_visible = true;
                self.panel_view = PanelView::Terminal;
                self.focus = Focus::Terminal;
                self.terminal_focus_request = true;
            }
            Err(e) => self.notify(super::Severity::Error, &format!("The terminal process failed to launch: {e}")),
        }
    }

    /// Runs a command line in a new terminal (tasks, Run Without Debugging).
    pub fn run_in_terminal(&mut self, command: &str, cwd: Option<PathBuf>) {
        self.new_terminal(cwd);
        if let Some(t) = self.terminals.last() {
            let line = format!("{command}\r");
            t.term.write(line.as_bytes());
        }
    }
}

fn terminal_view(wb: &mut Workbench, ui: &mut egui::Ui, body: Rect, title: Rect) {
    let pal = wb.pal.clone();
    if wb.terminals.is_empty() {
        if wb.screenshot.is_none() {
            wb.new_terminal(None);
        }
        if wb.terminals.is_empty() {
            return;
        }
    }
    wb.terminals.retain(|t| !t.term.is_exited());
    if wb.terminals.is_empty() {
        wb.panel_visible = false;
        return;
    }
    wb.active_terminal = wb.active_terminal.min(wb.terminals.len() - 1);
    // Terminal tabs list on the right (VS Code shows it when there are 2+ terminals).
    let list_w = if wb.terminals.len() > 1 { 160.0 } else { 0.0 };
    if list_w > 0.0 {
        let lr = Rect::from_min_max(pos2(body.max.x - list_w, body.min.y), body.max);
        ui.painter().vline(lr.min.x, lr.y_range(), Stroke::new(1.0, pal.panel_border));
        for i in 0..wb.terminals.len() {
            let r = Rect::from_min_size(pos2(lr.min.x, lr.min.y + i as f32 * 22.0), vec2(list_w, 22.0));
            let resp = ui.interact(r, egui::Id::new(("term-tab", i)), Sense::click());
            if i == wb.active_terminal {
                ui.painter().rect_filled(r, 0.0, pal.list_active);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, 0.0, pal.list_hover);
            }
            let t: String = wb.terminals[i].title.chars().take(20).collect();
            ui.painter().text(pos2(r.min.x + 10.0, r.center().y), Align2::LEFT_CENTER, format!("› {t}"), FontId::proportional(12.5), pal.fg);
            if resp.clicked() {
                wb.active_terminal = i;
                wb.terminal_focus_request = true;
            }
        }
    } else {
        let t = wb.terminals[wb.active_terminal].title.clone();
        ui.painter().text(pos2(title.max.x - 140.0, title.center().y), Align2::RIGHT_CENTER, t, FontId::proportional(12.0), pal.desc);
    }
    let area = Rect::from_min_max(pos2(body.min.x + 20.0, body.min.y + 4.0), pos2(body.max.x - list_w - 14.0, body.max.y - 2.0));
    let size = if wb.settings.f32("terminal.integrated.fontSize", 0.0) > 0.0 { wb.settings.f32("terminal.integrated.fontSize", 14.0) } else { wb.font_size };
    let font = FontId::monospace(size);
    let cw = ui.fonts(|f| f.glyph_width(&font, 'M'));
    let lh = (size * 1.2).round().max(8.0);
    let cols = ((area.width() / cw).floor() as u16).max(10);
    let rows = ((area.height() / lh).floor() as u16).max(2);
    let tab = &mut wb.terminals[wb.active_terminal];
    tab.term.resize(cols, rows);
    let resp = ui.interact(area, terminal_id(), Sense::click_and_drag());
    if resp.clicked() || wb.terminal_focus_request {
        resp.request_focus();
        wb.focus = Focus::Terminal;
        wb.terminal_focus_request = false;
    }
    let focused = resp.has_focus();
    if focused {
        ui.ctx().memory_mut(|m| m.set_focus_lock_filter(terminal_id(), egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true }));
    }
    let tab = &mut wb.terminals[wb.active_terminal];
    // Scrollback with the wheel.
    if ui.rect_contains_pointer(area) {
        let d = ui.input(|i| i.smooth_scroll_delta.y);
        if d != 0.0 {
            let sb = tab.term.screen.lock().unwrap().scrollback.len();
            let lines = (d / lh).round() as isize;
            tab.scroll_offset = (tab.scroll_offset as isize + lines).clamp(0, sb as isize) as usize;
        }
    }
    // Keyboard to the shell.
    if focused && wb.quick.is_none() && wb.dialog.is_none() {
        let events = ui.input(|i| i.events.clone());
        let app_cursor = tab.term.screen.lock().unwrap().app_cursor;
        for ev in events {
            match ev {
                Event::Text(t) => {
                    tab.term.write(t.as_bytes());
                    tab.scroll_offset = 0;
                }
                Event::Paste(t) => tab.term.paste(&t),
                Event::Copy => tab.term.write(&[3]),
                Event::Cut => tab.term.write(&[0x18]),
                Event::Key { key, pressed: true, modifiers: m, .. } => {
                    use ferrite_terminal::Key as K;
                    let k = match key {
                        Key::Enter => Some(K::Enter),
                        Key::Backspace => Some(K::Backspace),
                        Key::Tab => Some(K::Tab),
                        Key::Escape => Some(K::Escape),
                        Key::ArrowUp => Some(K::Up),
                        Key::ArrowDown => Some(K::Down),
                        Key::ArrowLeft => Some(K::Left),
                        Key::ArrowRight => Some(K::Right),
                        Key::Home => Some(K::Home),
                        Key::End => Some(K::End),
                        Key::PageUp => Some(K::PageUp),
                        Key::PageDown => Some(K::PageDown),
                        Key::Delete => Some(K::Delete),
                        Key::Insert => Some(K::Insert),
                        _ => None,
                    };
                    if let Some(k) = k {
                        tab.term.write(&ferrite_terminal::key_bytes(k, m.ctrl, m.alt, m.shift, app_cursor));
                        tab.scroll_offset = 0;
                    } else if m.ctrl && !m.alt {
                        let name = key.name();
                        if let Some(c) = name.chars().next().filter(|_| name.len() == 1) {
                            if let Some(b) = ferrite_terminal::ctrl_char(c) {
                                tab.term.write(&[b]);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    // Draw the screen.
    let screen = tab.term.screen.lock().unwrap();
    let total = screen.total_lines();
    let first = total - screen.rows - tab.scroll_offset.min(screen.scrollback.len());
    let painter = ui.painter_at(area.expand(2.0));
    for r in 0..screen.rows {
        let li = first + r;
        if li >= total {
            break;
        }
        let line = screen.line_at(li);
        let y = area.min.y + r as f32 * lh;
        let mut job = egui::text::LayoutJob::default();
        let mut c = 0;
        while c < line.len() {
            let cell = line[c];
            let (mut fg, mut bg) = (pal.term_color(cell.fg, true), pal.term_color(cell.bg, false));
            if cell.bold {
                if let ferrite_terminal::Color::Indexed(i) = cell.fg {
                    if i < 8 {
                        fg = pal.ansi[i as usize + 8];
                    }
                }
            }
            if cell.inverse {
                std::mem::swap(&mut fg, &mut bg);
            }
            if cell.dim {
                fg = fg.gamma_multiply(0.6);
            }
            if bg != pal.terminal_bg {
                painter.rect_filled(Rect::from_min_size(pos2(area.min.x + c as f32 * cw, y), vec2(cw + 0.5, lh)), 0.0, bg);
            }
            let mut s = String::new();
            let mut j = c;
            while j < line.len() && line[j].fg == cell.fg && line[j].bold == cell.bold && line[j].inverse == cell.inverse && line[j].dim == cell.dim && line[j].bg == cell.bg && line[j].underline == cell.underline {
                s.push(line[j].ch);
                j += 1;
            }
            let mut f = egui::TextFormat { font_id: font.clone(), color: fg, italics: cell.italic, ..Default::default() };
            if cell.underline {
                f.underline = Stroke::new(1.0, fg);
            }
            job.append(&s, 0.0, f);
            c = j;
        }
        let g = ui.fonts(|f| f.layout_job(job));
        painter.galley(pos2(area.min.x, y + (lh - g.size().y) / 2.0), g, pal.terminal_fg);
    }
    // Cursor.
    if screen.cursor_visible && tab.scroll_offset == 0 {
        let (cr, cc) = screen.cursor;
        let r = Rect::from_min_size(pos2(area.min.x + cc as f32 * cw, area.min.y + cr as f32 * lh), vec2(cw, lh));
        if focused {
            painter.rect_filled(r, 0.0, pal.terminal_fg.gamma_multiply(0.8));
        } else {
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, pal.terminal_fg.gamma_multiply(0.6)), egui::StrokeKind::Inside);
        }
    }
}
