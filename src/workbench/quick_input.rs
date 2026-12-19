//! Quick input (VS Code `quickInput`, `quickAccess`): Go to File (no prefix), commands (`>`),
//! go to line (`:`), symbols (`@`) and generic pickers (themes, languages, branches...).

use super::icons::{self, Icon};
use super::{Action, Workbench};
use eframe::egui::{self, pos2, vec2, Align2, FontId, Key, Rect, Sense, Stroke};
use rustide_text::Position;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct PickItem {
    pub label: String,
    pub detail: String,
    pub action: Action,
}

pub struct QuickInput {
    pub text: String,
    pub title: Option<String>,
    pub items: Option<Vec<PickItem>>,
    pub selected: usize,
    pub files: Option<Vec<PathBuf>>,
    pub focus: bool,
}

impl QuickInput {
    pub fn new(prefix: &str) -> Self {
        QuickInput { text: prefix.into(), title: None, items: None, selected: 0, files: None, focus: true }
    }
}

impl Workbench {
    pub fn open_quick(&mut self, prefix: &str) {
        self.quick = Some(QuickInput::new(prefix));
    }

    pub fn open_picker(&mut self, title: &str, items: Vec<PickItem>) {
        let mut q = QuickInput::new("");
        q.title = Some(title.into());
        q.items = Some(items);
        self.quick = Some(q);
    }

    fn quick_entries(&mut self) -> Vec<(String, String, Vec<usize>, Action)> {
        let q = self.quick.as_ref().unwrap();
        let text = q.text.clone();
        if let Some(items) = &q.items {
            return rank(items.iter().map(|i| (i.label.clone(), i.detail.clone(), i.action.clone())).collect(), &text);
        }
        if let Some(cmd) = text.strip_prefix('>') {
            let mut items: Vec<_> = super::commands::COMMANDS
                .iter()
                .map(|(id, title)| (title.to_string(), self.keybindings.label_for(id).unwrap_or_default(), Action::Run(id.to_string(), None)))
                .collect();
            // Commands of extensions that run code.
            if self.ext_host.as_ref().is_some_and(|h| h.alive) {
                for e in super::ext_host::runnable(self) {
                    for (id, title) in &e.commands {
                        items.push((title.clone(), e.display_name.clone(), Action::Run(id.clone(), None)));
                    }
                }
            }
            return rank(items, cmd.trim());
        }
        if let Some(l) = text.strip_prefix(':') {
            let mut parts = l.split([':', ',']);
            let line = parts.next().and_then(|x| x.trim().parse::<usize>().ok());
            let col = parts.next().and_then(|x| x.trim().parse::<usize>().ok()).unwrap_or(1);
            let n = self.active_doc().map(|d| d.ed.model.line_count()).unwrap_or(0);
            return match (line, self.active_doc().and_then(|d| d.path.clone())) {
                (Some(l), Some(p)) => vec![(
                    format!("Ir para a linha {l}, coluna {col}"),
                    String::new(),
                    vec![],
                    Action::Open { path: p, pos: Some(Position::new(l.saturating_sub(1), col.saturating_sub(1))), preview: false },
                )],
                _ => vec![(
                    format!("O arquivo tem {n} linhas. Digite um número de 1 a {n} para ir até ela."),
                    String::new(),
                    vec![],
                    Action::Run("noop".into(), None),
                )],
            };
        }
        if text.starts_with('@') {
            return vec![("Ir para o símbolo".into(), "language server".into(), vec![], Action::Run("workbench.action.gotoSymbol".into(), None))];
        }
        // Files.
        if self.quick.as_ref().unwrap().files.is_none() {
            let files = match &self.folder {
                Some(f) => {
                    let ex = rustide_files::glob::GlobSet::from_map(&self.settings.get("files.exclude"))
                        .merge(rustide_files::glob::GlobSet::from_map(&self.settings.get("search.exclude")))
                        .merge(rustide_files::search::gitignore(f));
                    rustide_files::search::list_files(f, &ex, 50_000)
                }
                None => Vec::new(),
            };
            self.quick.as_mut().unwrap().files = Some(files);
        }
        let root = self.folder.clone().unwrap_or_default();
        let files = self.quick.as_ref().unwrap().files.clone().unwrap_or_default();
        if text.trim().is_empty() {
            // Recently opened editors first.
            let mut v: Vec<(String, String, Vec<usize>, Action)> = self
                .docs
                .values()
                .filter_map(|d| d.path.clone())
                .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), rel(&root, &p), vec![], Action::Open { path: p, pos: None, preview: false }))
                .collect();
            v.extend(files.iter().take(200).map(|p| {
                (
                    p.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                    rel(&root, p),
                    vec![],
                    Action::Open { path: p.clone(), pos: None, preview: false },
                )
            }));
            v.dedup_by(|a, b| a.1 == b.1 && a.0 == b.0);
            return v;
        }
        let mut scored: Vec<(i32, String, String, Vec<usize>, PathBuf)> = files
            .iter()
            .filter_map(|p| {
                let r = rel(&root, p);
                let (s, pos) = rustide_files::fuzzy::score(text.trim(), &r)?;
                let name = p.file_name()?.to_string_lossy().into_owned();
                let off = r.chars().count() - name.chars().count();
                let hl = pos.into_iter().filter(|&i| i >= off).map(|i| i - off).collect();
                Some((s, name, r, hl, p.clone()))
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.2.len().cmp(&b.2.len())));
        scored.into_iter().take(100).map(|(_, n, r, h, p)| (n, r, h, Action::Open { path: p, pos: None, preview: false })).collect()
    }
}

fn rel(root: &std::path::Path, p: &std::path::Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

fn rank(items: Vec<(String, String, Action)>, q: &str) -> Vec<(String, String, Vec<usize>, Action)> {
    let mut v: Vec<(i32, usize, String, String, Vec<usize>, Action)> =
        items.into_iter().enumerate().filter_map(|(i, (l, d, a))| rustide_files::fuzzy::score(q, &l).map(|(s, p)| (s, i, l, d, p, a))).collect();
    if !q.is_empty() {
        v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    }
    v.into_iter().map(|(_, _, l, d, p, a)| (l, d, p, a)).collect()
}

pub fn show(wb: &mut Workbench, ctx: &egui::Context) {
    if wb.quick.is_none() {
        return;
    }
    let pal = wb.pal.clone();
    let screen = ctx.screen_rect();
    let w = 640.0f32.min(screen.width() - 40.0);
    let pos = pos2(screen.center().x - w / 2.0, screen.min.y + super::style::TITLEBAR_HEIGHT + 4.0);
    let entries = wb.quick_entries();
    let (up, down, enter, esc) =
        ctx.input(|i| (i.key_pressed(Key::ArrowUp), i.key_pressed(Key::ArrowDown), i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
    let q = wb.quick.as_mut().unwrap();
    if !entries.is_empty() {
        if down {
            q.selected = (q.selected + 1) % entries.len();
        }
        if up {
            q.selected = (q.selected + entries.len() - 1) % entries.len();
        }
    }
    q.selected = q.selected.min(entries.len().saturating_sub(1));
    let mut chosen: Option<Action> = None;
    let mut close = esc;
    egui::Area::new(egui::Id::new("quick-input")).fixed_pos(pos).order(egui::Order::Foreground).show(ctx, |ui| {
        egui::Frame::NONE
            .fill(pal.quick_input_bg)
            .stroke(Stroke::new(1.0_f32, pal.card_border))
            .corner_radius(super::style::RADIUS_POPOVER)
            .shadow(ctx.style().visuals.popup_shadow)
            .inner_margin(6)
            .show(ui, |ui| {
                ui.set_width(w - 12.0);
                let q = wb.quick.as_mut().unwrap();
                if let Some(t) = &q.title {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new(t).font(super::style::semibold(12.0)).color(pal.desc));
                    });
                }
                // Search field: icon, frameless text, hairline underneath.
                let (field, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
                icons::paint(ui.painter(), Rect::from_center_size(pos2(field.min.x + 18.0, field.center().y), vec2(16.0, 16.0)), Icon::Search, pal.desc);
                let edit = Rect::from_min_max(pos2(field.min.x + 36.0, field.min.y + 9.0), pos2(field.max.x - 8.0, field.max.y - 9.0));
                let te = ui.put(
                    edit,
                    egui::TextEdit::singleline(&mut q.text)
                        .frame(false)
                        .font(FontId::proportional(14.5))
                        .desired_width(f32::INFINITY)
                        .hint_text(
                            egui::RichText::new(if q.items.is_some() {
                                "Digite para filtrar a lista"
                            } else {
                                "Buscar arquivo pelo nome  ·  > comandos  ·  : linha  ·  @ símbolo"
                            })
                            .color(pal.desc),
                        )
                        .id(egui::Id::new("quick-text")),
                );
                ui.painter().hline(field.x_range(), field.max.y, Stroke::new(1.0_f32, pal.card_border));
                if q.focus {
                    te.request_focus();
                    q.focus = false;
                }
                if te.changed() {
                    q.selected = 0;
                }
                if enter {
                    chosen = entries.get(q.selected).map(|e| e.3.clone());
                }
                let sel = q.selected;
                ui.add_space(6.0);
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    for (i, (label, detail, hl, action)) in entries.iter().enumerate().take(300) {
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
                        if i == sel {
                            ui.painter().rect_filled(r, super::style::RADIUS_BUTTON, pal.list_active);
                            if down || up {
                                ui.scroll_to_rect(r, None);
                            }
                        } else if resp.hovered() {
                            ui.painter().rect_filled(r, super::style::RADIUS_BUTTON, pal.list_hover);
                        }
                        let mut job = egui::text::LayoutJob::default();
                        for (k, c) in label.chars().enumerate() {
                            let col = if hl.contains(&k) { pal.accent_ink } else { pal.fg };
                            let font_id = if hl.contains(&k) { super::style::semibold(13.5) } else { FontId::proportional(13.5) };
                            job.append(&c.to_string(), 0.0, egui::TextFormat { font_id, color: col, ..Default::default() });
                        }
                        let g = ui.fonts(|f| f.layout_job(job));
                        let gw = g.size().x;
                        ui.painter().galley(pos2(r.min.x + 12.0, r.center().y - g.size().y / 2.0), g, pal.fg);
                        if !detail.is_empty() {
                            let right_aligned = !label.is_empty() && looks_like_shortcut(detail);
                            if right_aligned {
                                super::style::kbd(ui.painter(), pos2(r.max.x - 10.0, r.center().y), detail, &pal);
                            } else {
                                ui.painter().text(pos2(r.min.x + 22.0 + gw, r.center().y), Align2::LEFT_CENTER, detail, FontId::proportional(12.0), pal.desc);
                            }
                        }
                        if resp.clicked() {
                            chosen = Some(action.clone());
                        }
                    }
                    if entries.is_empty() {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.add_space(12.0);
                            ui.label(egui::RichText::new("Nada encontrado").color(pal.desc));
                        });
                        ui.add_space(8.0);
                    }
                });
                let _ = Rect::NOTHING;
            });
    });
    if let Some(a) = chosen {
        wb.quick = None;
        if !matches!(&a, Action::Run(c, _) if c == "noop") {
            wb.actions.push(a);
        }
        wb.editor_focus_request = true;
    } else if close {
        wb.quick = None;
        wb.editor_focus_request = true;
        close = false;
    }
    let _ = close;
}

/// Shortcut labels (`Ctrl+K S`, `F1`) sit on the right; paths and other details follow the label.
pub(super) fn looks_like_shortcut(d: &str) -> bool {
    d.contains('+') || (d.len() <= 3 && d.starts_with('F') && d[1..].chars().all(|c| c.is_ascii_digit()) && d.len() > 1)
}

#[cfg(test)]
mod tests {
    #[test]
    fn shortcut_labels() {
        assert!(super::looks_like_shortcut("F1"));
        assert!(super::looks_like_shortcut("Ctrl+K Ctrl+O"));
        assert!(!super::looks_like_shortcut("src/workbench"));
        assert!(!super::looks_like_shortcut("F"));
    }
}
