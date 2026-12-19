//! Side bar views: Explorer, Search, Source Control, Run and Debug, Extensions
//! (VS Code `workbench/contrib/files`, `search`, `scm`, `debug`, `extensions`).

use super::icons::{self, Icon};
use super::style::{self, Palette};
use super::{Action, Dialog, Focus, Severity, View, Workbench};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, RichText, Sense, Stroke};
use rustide_files::search::{FileMatches, SearchQuery};
use rustide_text::Position;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

#[derive(Default)]
pub struct SearchState {
    pub query: SearchQuery,
    pub replace: String,
    pub show_replace: bool,
    pub show_details: bool,
    pub results: Vec<FileMatches>,
    pub collapsed: std::collections::HashSet<PathBuf>,
    pub running: bool,
    pub summary: String,
    rx: Option<Receiver<SearchMsg>>,
    cancel: Option<Arc<AtomicBool>>,
    last_key: String,
    pub focus_request: bool,
}

enum SearchMsg {
    File(FileMatches),
    Done(usize, usize, bool),
}

impl SearchState {
    pub fn start(&mut self, root: PathBuf, exclude: rustide_files::glob::GlobSet) {
        if let Some(c) = &self.cancel {
            c.store(true, Ordering::Relaxed);
        }
        self.results.clear();
        self.summary.clear();
        if self.query.pattern.is_empty() {
            self.running = false;
            return;
        }
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let q = self.query.clone();
        let c2 = cancel.clone();
        std::thread::Builder::new()
            .name("search".into())
            .spawn(move || {
                let tx2 = tx.clone();
                let (f, n, hit) = rustide_files::search::search(&root, &q, &exclude, c2, move |fm| {
                    let _ = tx2.send(SearchMsg::File(fm));
                });
                let _ = tx.send(SearchMsg::Done(f, n, hit));
            })
            .ok();
        self.rx = Some(rx);
        self.cancel = Some(cancel);
        self.running = true;
    }

    pub fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        while let Ok(m) = rx.try_recv() {
            match m {
                SearchMsg::File(f) => self.results.push(f),
                SearchMsg::Done(files, n, hit) => {
                    self.running = false;
                    self.summary = if n == 0 {
                        "Nada encontrado. Confira as exclusões nas configurações e o .gitignore.".into()
                    } else {
                        format!(
                            "{n} resultado{} em {files} arquivo{}{}",
                            if n == 1 { "" } else { "s" },
                            if files == 1 { "" } else { "s" },
                            if hit { ". Mostrando só parte dos resultados." } else { "" }
                        )
                    };
                }
            }
        }
    }

    fn key(&self) -> String {
        format!("{}|{}|{}|{}|{}|{}", self.query.pattern, self.query.regex, self.query.match_case, self.query.whole_word, self.query.include, self.query.exclude)
    }
}

/// "CONTROLE DE VERSÃO" -> "Controle de versão".
fn sentence(title: &str) -> String {
    let lower = title.to_lowercase();
    let mut c = lower.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn header(ui: &mut egui::Ui, pal: &Palette, title: &str) -> Rect {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
    ui.painter().text(pos2(r.min.x + 16.0, r.center().y), Align2::LEFT_CENTER, sentence(title), style::semibold(13.5), pal.fg);
    r
}

fn header_button(ui: &mut egui::Ui, pal: &Palette, r: Rect, slot: usize, icon: Icon, tip: &str) -> bool {
    // Section buttons show while the pointer is over the section; view headers always.
    if r.height() <= style::PANE_HEADER_HEIGHT + 0.5 && !ui.rect_contains_pointer(r) {
        return false;
    }
    let b = Rect::from_center_size(pos2(r.max.x - 20.0 - slot as f32 * 26.0, r.center().y), vec2(24.0, 24.0));
    let resp = ui.interact(b, ui.id().with((tip, slot)), Sense::click()).on_hover_text(tip);
    if resp.hovered() {
        ui.painter().rect_filled(b, style::RADIUS_ROW, pal.surface);
    }
    icons::paint(ui.painter(), b.shrink(5.0), icon, if resp.hovered() { pal.fg } else { pal.desc });
    resp.clicked()
}

fn section(ui: &mut egui::Ui, pal: &Palette, title: &str, open: &mut bool) -> Rect {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), style::PANE_HEADER_HEIGHT), Sense::click());
    if resp.hovered() {
        style::row_fill(ui.painter(), r, pal.list_hover);
    }
    icons::paint(
        ui.painter(),
        Rect::from_center_size(pos2(r.min.x + 18.0, r.center().y), vec2(12.0, 12.0)),
        if *open { Icon::ChevronDown } else { Icon::ChevronRight },
        pal.desc,
    );
    // Leave room for the section's buttons, which appear on hover.
    let room = r.width() - 34.0 - if ui.rect_contains_pointer(r) { 110.0 } else { 8.0 };
    let mut job = egui::text::LayoutJob::single_section(title.to_string(), egui::TextFormat::simple(style::semibold(11.0), pal.desc));
    job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(30.0));
    let g = ui.painter().layout_job(job);
    ui.painter().galley(pos2(r.min.x + 28.0, r.center().y - g.size().y / 2.0), g, pal.desc);
    if resp.clicked() {
        *open = !*open;
    }
    r
}

pub fn show(wb: &mut Workbench, ctx: &egui::Context) {
    let pal = wb.pal.clone();
    let resp = egui::SidePanel::left("sidebar")
        .resizable(true)
        .default_width(wb.sidebar_width.min((ctx.screen_rect().width() * 0.3).max(220.0)))
        .width_range(200.0..=(ctx.screen_rect().width() * 0.5).max(240.0))
        .frame(egui::Frame::NONE.fill(pal.base).inner_margin(egui::Margin { left: 0, right: style::GAP as i8, top: 0, bottom: style::GAP as i8 }))
        .show_separator_line(false)
        .show(ctx, |ui| {
            let card = ui.max_rect();
            style::card_bg(ui.painter(), card, pal.sidebar_bg);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(card).id_salt("sidebar-card"));
            child.set_clip_rect(card);
            child.spacing_mut().item_spacing = vec2(0.0, 0.0);
            match wb.view {
                View::Explorer => explorer(wb, &mut child),
                View::Search => search(wb, &mut child),
                View::Scm => scm(wb, &mut child),
                View::Debug => debug(wb, &mut child),
                View::Extensions => extensions(wb, &mut child),
            }
            style::card_finish(ui.painter(), card, pal.base, pal.card_border);
            // The content lives in a child ui; claim the card so the panel keeps its width.
            ui.expand_to_include_rect(card);
        });
    wb.sidebar_width = resp.response.rect.width();
    if resp.response.clicked() {
        wb.focus = Focus::Other;
    }
}

// ---------------------------------------------------------------------------------------------
// Explorer

fn explorer(wb: &mut Workbench, ui: &mut egui::Ui) {
    let pal = wb.pal.clone();
    let h = header(ui, &pal, "EXPLORADOR");
    let _ = h;
    if wb.tree.is_none() {
        let mut open = true;
        section(ui, &pal, "NENHUMA PASTA ABERTA", &mut open);
        ui.add_space(10.0);
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(20, 4)).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 10.0);
            ui.label(RichText::new("Você ainda não abriu uma pasta.").color(pal.sidebar_fg));
            if primary_button(ui, &pal, "Abrir pasta") {
                wb.actions.push(Action::Run("workbench.action.files.openFolder".into(), None));
            }
            ui.label(RichText::new("Abrir uma pasta fecha os editores abertos.").color(pal.desc).size(12.0));
        });
        return;
    }
    // Outline and Timeline sit at the bottom; reserve their room before the tree takes the rest.
    let outline = if wb.explorer_outline { wb.outline_items() } else { Vec::new() };
    let timeline = if wb.explorer_timeline { wb.timeline_commits() } else { Vec::new() };
    let row_h = style::LIST_ROW_HEIGHT;
    let cap = (ui.available_height() * 0.28).max(110.0);
    let body_h = |n: usize, open: bool| if open { (n.max(1) as f32 * row_h + 8.0).min(cap) } else { 0.0 };
    let outline_h = body_h(outline.len(), wb.explorer_outline);
    let timeline_h = body_h(timeline.len(), wb.explorer_timeline);
    let reserve = 2.0 * style::PANE_HEADER_HEIGHT + outline_h + timeline_h + 4.0;
    // Open editors.
    let mut open_editors = wb.explorer_open_editors;
    section(ui, &pal, "EDITORES ABERTOS", &mut open_editors);
    wb.explorer_open_editors = open_editors;
    if open_editors {
        let tabs: Vec<(usize, usize, super::Tab)> =
            wb.groups.iter().enumerate().flat_map(|(gi, g)| g.tabs.iter().cloned().enumerate().map(move |(ti, t)| (gi, ti, t))).collect();
        for (gi, ti, t) in tabs {
            if let super::Tab::Doc(id) = t {
                let Some(d) = wb.docs.get(&id) else { continue };
                let title = d.title();
                let dirty = d.is_dirty();
                let active = wb.active_group == gi && wb.groups[gi].active == ti;
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), style::LIST_ROW_HEIGHT), Sense::click());
                if active {
                    style::row_fill(ui.painter(), r, pal.list_active);
                } else if resp.hovered() {
                    style::row_fill(ui.painter(), r, pal.list_hover);
                }
                if dirty {
                    ui.painter().circle_filled(pos2(r.min.x + 14.0, r.center().y), 3.5, pal.sidebar_fg);
                }
                icons::file_icon(ui.painter(), pos2(r.min.x + 30.0 + 1.0, r.center().y), &title, 16.0);
                ui.painter().text(pos2(r.min.x + 44.0, r.center().y), Align2::LEFT_CENTER, &title, FontId::proportional(style::UI_FONT), pal.sidebar_fg);
                if resp.clicked() {
                    wb.active_group = gi;
                    wb.groups[gi].active = ti;
                    wb.editor_focus_request = true;
                }
                if resp.middle_clicked() {
                    wb.close_tab(gi, ti, false);
                    return;
                }
            }
        }
    }
    let folder_name = wb.folder.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().to_uppercase()).unwrap_or_default();
    let mut open = true;
    let r = section(ui, &pal, &folder_name, &mut open);
    if header_button(ui, &pal, r, 0, Icon::Collapse, "Recolher pastas") {
        if let Some(t) = &mut wb.tree {
            fn collapse(n: &mut rustide_files::tree::Node) {
                n.expanded = false;
                if let Some(c) = &mut n.children {
                    c.iter_mut().for_each(collapse);
                }
            }
            if let Some(c) = &mut t.root.children {
                c.iter_mut().for_each(collapse);
            }
        }
    }
    if header_button(ui, &pal, r, 1, Icon::Refresh, "Atualizar explorador") {
        if let Some(t) = &mut wb.tree {
            t.refresh();
        }
    }
    if header_button(ui, &pal, r, 2, Icon::NewFolder, "Nova pasta...") {
        wb.actions.push(Action::Run("explorer.newFolder".into(), None));
    }
    if header_button(ui, &pal, r, 3, Icon::NewFile, "Novo arquivo...") {
        wb.actions.push(Action::Run("explorer.newFile".into(), None));
    }
    let rows: Vec<(usize, PathBuf, String, bool, bool)> =
        wb.tree.as_ref().unwrap().visible().into_iter().map(|(d, n)| (d, n.path.clone(), n.name.clone(), n.is_dir, n.expanded)).collect();
    let mut toggle: Option<PathBuf> = None;
    let tree_h = (ui.available_height() - reserve).max(row_h * 3.0);
    egui::ScrollArea::vertical().id_salt("tree").max_height(tree_h).auto_shrink([false, false]).show_rows(
        ui,
        style::LIST_ROW_HEIGHT,
        rows.len(),
        |ui, range| {
            for (depth, path, name, is_dir, expanded) in rows[range].iter().cloned() {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), style::LIST_ROW_HEIGHT), Sense::click());
                let selected = wb.explorer_selected.as_deref() == Some(path.as_path());
                let active_file = wb.active_doc_id().and_then(|id| wb.docs.get(&id)).and_then(|d| d.path.as_deref()) == Some(path.as_path());
                if selected || active_file {
                    style::row_fill(ui.painter(), r, pal.list_active);
                    if selected && wb.focus == Focus::Other {
                        ui.painter().rect_stroke(r.shrink(0.5), 0.0, Stroke::new(1.0_f32, pal.focus), egui::StrokeKind::Inside);
                    }
                } else if resp.hovered() {
                    style::row_fill(ui.painter(), r, pal.list_hover);
                }
                let x = r.min.x + 8.0 + depth as f32 * 12.0;
                // Indent guides.
                for d in 0..depth {
                    // A thin guide under each ancestor's chevron, always on, brighter while hovering the tree.
                    let gx = (r.min.x + 8.0 + d as f32 * 12.0 + 8.0).round() + 0.5;
                    let strong = ui.rect_contains_pointer(ui.max_rect());
                    ui.painter().vline(gx, r.y_range(), Stroke::new(1.0_f32, pal.indent_guide.gamma_multiply(if strong { 1.0 } else { 0.55 })));
                }
                if is_dir {
                    icons::paint(
                        ui.painter(),
                        Rect::from_center_size(pos2(x + 8.0, r.center().y), vec2(14.0, 14.0)),
                        if expanded { Icon::ChevronDown } else { Icon::ChevronRight },
                        pal.desc,
                    );
                    icons::folder_icon(ui.painter(), pos2(x + 25.0, r.center().y), &name, expanded, 16.0);
                } else {
                    icons::file_icon(ui.painter(), pos2(x + 25.0, r.center().y), &name, 16.0);
                }
                let status = wb.scm.status_of(&path);
                let col = match status {
                    Some(rustide_git::Status::Modified) | Some(rustide_git::Status::Renamed) | Some(rustide_git::Status::TypeChanged) => pal.git_modified,
                    Some(rustide_git::Status::Untracked) => pal.git_untracked,
                    Some(rustide_git::Status::Added) => pal.git_added,
                    Some(rustide_git::Status::Deleted) | Some(rustide_git::Status::Conflict) => pal.git_deleted,
                    _ if is_dir && wb.scm.folder_dirty(&path) => pal.git_modified.gamma_multiply(0.85),
                    _ => pal.sidebar_fg,
                };
                let diag = wb.problems.get(&path).map(|v| v.iter().any(|d| d.severity == rustide_lsp::Severity::Error)).unwrap_or(false);
                let col = if diag { pal.error } else { col };
                ui.painter().text(pos2(x + 38.0, r.center().y), Align2::LEFT_CENTER, &name, FontId::proportional(style::UI_FONT), col);
                if let Some(s) = status {
                    ui.painter().text(pos2(r.max.x - 12.0, r.center().y), Align2::RIGHT_CENTER, s.letter(), FontId::proportional(12.0), col);
                } else if is_dir && wb.scm.folder_dirty(&path) {
                    ui.painter().circle_filled(pos2(r.max.x - 14.0, r.center().y), 3.0, col);
                }
                if resp.clicked() {
                    wb.explorer_selected = Some(path.clone());
                    wb.focus = Focus::Other;
                    if is_dir {
                        toggle = Some(path.clone());
                    } else {
                        wb.actions.push(Action::Open { path: path.clone(), pos: None, preview: true });
                    }
                }
                if resp.double_clicked() && !is_dir {
                    wb.actions.push(Action::Run("workbench.action.keepEditor".into(), None));
                }
                resp.context_menu(|ui| {
                    let target = if is_dir { path.clone() } else { path.parent().map(|p| p.to_path_buf()).unwrap_or_default() };
                    if ui.button("Novo arquivo...").clicked() {
                        wb.dialog =
                            Some(Dialog::Input { title: "Novo arquivo".into(), value: String::new(), action: "newFile".into(), target: target.clone() });
                        ui.close_menu();
                    }
                    if ui.button("Nova pasta...").clicked() {
                        wb.dialog =
                            Some(Dialog::Input { title: "Nova pasta".into(), value: String::new(), action: "newFolder".into(), target: target.clone() });
                        ui.close_menu();
                    }
                    if ui.button("Mostrar na pasta do sistema").clicked() {
                        super::commands::reveal_in_os(&path);
                        ui.close_menu();
                    }
                    if ui.button("Abrir no terminal").clicked() {
                        wb.actions.push(Action::Run("workbench.action.terminal.new".into(), Some(serde_json::json!({"cwd": target}))));
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Localizar na pasta...").clicked() {
                        let rel =
                            wb.folder.as_ref().and_then(|f| target.strip_prefix(f).ok()).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
                        wb.search.query.include = if rel.is_empty() { String::new() } else { format!("{rel}/**") };
                        wb.search.show_details = true;
                        wb.view = View::Search;
                        wb.search.focus_request = true;
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Copiar caminho").clicked() {
                        ui.ctx().copy_text(path.to_string_lossy().into_owned());
                        ui.close_menu();
                    }
                    if ui.button("Copiar caminho relativo").clicked() {
                        let rel = wb.folder.as_ref().and_then(|f| path.strip_prefix(f).ok()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                        ui.ctx().copy_text(rel);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Renomear...").clicked() {
                        wb.dialog = Some(Dialog::Input { title: "Renomear".into(), value: name.clone(), action: "rename".into(), target: path.clone() });
                        ui.close_menu();
                    }
                    if ui.button("Apagar").clicked() {
                        wb.dialog = Some(Dialog::Confirm {
                            title: format!("Apagar '{name}'?"),
                            detail: if is_dir {
                                "A pasta e tudo o que tem dentro serão apagados.".into()
                            } else {
                                "Dá para desfazer com Ctrl+Z no explorador.".into()
                            },
                            action: "delete".into(),
                            target: path.clone(),
                        });
                        ui.close_menu();
                    }
                });
            }
        },
    );
    if let Some(p) = toggle {
        if let Some(t) = &mut wb.tree {
            t.toggle(&p);
        }
    }
    let spare = ui.available_height() - reserve;
    if spare > 0.0 {
        ui.add_space(spare);
    }
    outline_section(wb, ui, &outline, outline_h);
    timeline_section(wb, ui, &timeline, timeline_h);
}

/// A grey line of text for an empty section.
fn empty_note(ui: &mut egui::Ui, pal: &Palette, text: &str) {
    egui::Frame::NONE.inner_margin(egui::Margin { left: 28, right: 12, top: 4, bottom: 4 }).show(ui, |ui| {
        ui.add(egui::Label::new(RichText::new(text).size(12.0).color(pal.desc)).wrap());
    });
}

/// Draws `text` from `x`, cut with an ellipsis before `max_x`.
fn row_text(ui: &egui::Ui, x: f32, y: f32, max_x: f32, text: &str, font: FontId, color: Color32) {
    let mut job = egui::text::LayoutJob::single_section(text.to_string(), egui::TextFormat::simple(font, color));
    job.wrap = egui::text::TextWrapping::truncate_at_width((max_x - x).max(20.0));
    let g = ui.painter().layout_job(job);
    ui.painter().galley(pos2(x, y - g.size().y / 2.0), g, color);
}

fn outline_section(wb: &mut Workbench, ui: &mut egui::Ui, items: &[super::outline::Item], h: f32) {
    let pal = wb.pal.clone();
    let mut open = wb.explorer_outline;
    section(ui, &pal, "ESTRUTURA", &mut open);
    wb.explorer_outline = open;
    if !open {
        return;
    }
    let Some(id) = wb.active_doc_id() else {
        empty_note(ui, &pal, "Abra um arquivo para ver a estrutura.");
        return;
    };
    if items.is_empty() {
        empty_note(ui, &pal, "Nenhuma função ou tipo encontrado neste arquivo.");
        return;
    }
    let cur = wb.docs.get(&id).map(|d| d.ed.primary().head.line).unwrap_or(0);
    let current = items.iter().rposition(|it| it.line <= cur);
    let mut goto: Option<usize> = None;
    egui::ScrollArea::vertical().id_salt("outline").max_height(h).auto_shrink([false, false]).show(ui, |ui| {
        for (k, it) in items.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), style::LIST_ROW_HEIGHT), Sense::click());
            if current == Some(k) {
                style::row_fill(ui.painter(), r, pal.list_active);
            } else if resp.hovered() {
                style::row_fill(ui.painter(), r, pal.list_hover);
            }
            let x = r.min.x + 20.0 + it.depth.min(8) as f32 * 12.0;
            icons::paint(ui.painter(), Rect::from_center_size(pos2(x + 6.0, r.center().y), vec2(15.0, 15.0)), it.kind.icon(), it.kind.color());
            row_text(ui, x + 18.0, r.center().y, r.max.x - 10.0, &it.name, FontId::proportional(style::UI_FONT), pal.sidebar_fg);
            if resp.clicked() {
                goto = Some(it.line);
            }
            resp.on_hover_text(format!("Linha {}", it.line + 1));
        }
    });
    if let Some(line) = goto {
        if let Some(d) = wb.docs.get_mut(&id) {
            d.goto(Position::new(line, 0));
        }
        wb.focus = Focus::Editor;
        wb.editor_focus_request = true;
    }
}

/// "há 3 dias" from a Unix time.
pub fn relative_time(unix: i64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(unix);
    let s = (now - unix).max(0);
    let plural = |n: i64, one: &str, many: &str| format!("há {n} {}", if n == 1 { one } else { many });
    match s {
        0..=59 => "agora".into(),
        60..=3599 => plural(s / 60, "minuto", "minutos"),
        3600..=86_399 => plural(s / 3600, "hora", "horas"),
        86_400..=2_591_999 => plural(s / 86_400, "dia", "dias"),
        2_592_000..=31_535_999 => plural(s / 2_592_000, "mês", "meses"),
        _ => plural(s / 31_536_000, "ano", "anos"),
    }
}

fn timeline_section(wb: &mut Workbench, ui: &mut egui::Ui, commits: &[rustide_git::Commit], h: f32) {
    let pal = wb.pal.clone();
    let mut open = wb.explorer_timeline;
    section(ui, &pal, "LINHA DO TEMPO", &mut open);
    wb.explorer_timeline = open;
    if !open {
        return;
    }
    if wb.current_location().is_none() {
        empty_note(ui, &pal, "Abra um arquivo para ver os commits dele.");
        return;
    }
    if commits.is_empty() {
        empty_note(ui, &pal, "Este arquivo ainda não tem commits no Git.");
        return;
    }
    egui::ScrollArea::vertical().id_salt("timeline").max_height(h).auto_shrink([false, false]).show(ui, |ui| {
        let n = commits.len();
        for (i, c) in commits.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), style::LIST_ROW_HEIGHT), Sense::hover());
            if resp.hovered() {
                style::row_fill(ui.painter(), r, pal.list_hover);
            }
            // A thin line through dots: newest on top.
            let x = r.min.x + 24.0;
            let st = Stroke::new(1.5_f32, pal.desc.gamma_multiply(0.6));
            if i > 0 {
                ui.painter().vline(x, r.min.y..=r.center().y - 4.0, st);
            }
            if i + 1 < n {
                ui.painter().vline(x, r.center().y + 4.0..=r.max.y, st);
            }
            ui.painter().circle_stroke(pos2(x, r.center().y), 3.5, Stroke::new(1.5_f32, if i == 0 { pal.accent } else { pal.desc }));
            let when = c.date.parse::<i64>().map(relative_time).unwrap_or_else(|_| c.date.clone());
            let wg = ui.painter().layout_no_wrap(when.clone(), FontId::proportional(11.5), pal.desc);
            let wx = r.max.x - 10.0 - wg.size().x;
            ui.painter().galley(pos2(wx, r.center().y - wg.size().y / 2.0), wg, pal.desc);
            row_text(ui, x + 12.0, r.center().y, wx - 8.0, &c.message, FontId::proportional(style::UI_FONT), pal.sidebar_fg);
            resp.on_hover_text(format!("{}\n{} · {} · {}", c.message, c.author, when, c.hash));
        }
    });
}

pub fn primary_button(ui: &mut egui::Ui, pal: &Palette, text: &str) -> bool {
    let b = egui::Button::new(RichText::new(text).color(pal.button_fg))
        .fill(pal.button_bg)
        .min_size(vec2(ui.available_width(), 32.0))
        .corner_radius(style::RADIUS_BUTTON);
    ui.add(b).clicked()
}

// ---------------------------------------------------------------------------------------------
// Search

fn search(wb: &mut Workbench, ui: &mut egui::Ui) {
    let pal = wb.pal.clone();
    let h = header(ui, &pal, "BUSCAR");
    if header_button(ui, &pal, h, 0, Icon::Collapse, "Limpar resultados") {
        wb.search.results.clear();
        wb.search.query.pattern.clear();
        wb.search.summary.clear();
    }
    if header_button(ui, &pal, h, 1, Icon::Refresh, "Atualizar") {
        wb.search.last_key.clear();
    }
    egui::Frame::NONE.inner_margin(egui::Margin { left: 8, right: 12, top: 0, bottom: 6 }).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        ui.spacing_mut().button_padding = vec2(4.0, 2.0);
        ui.horizontal(|ui| {
            let arrow = if wb.search.show_replace { "⌄" } else { "›" };
            if ui.add(egui::Button::new(arrow).frame(false)).on_hover_text("Mostrar substituir").clicked() {
                wb.search.show_replace = !wb.search.show_replace;
            }
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let te = ui.add(
                        egui::TextEdit::singleline(&mut wb.search.query.pattern)
                            .hint_text(egui::RichText::new("Buscar").color(pal.desc))
                            .desired_width((ui.available_width() - 3.0 * 30.0).max(60.0))
                            .id(egui::Id::new("search-input")),
                    );
                    if wb.search.focus_request {
                        te.request_focus();
                        wb.search.focus_request = false;
                    }
                    for (label, k, tip) in [("Aa", 0, "Diferenciar maiúsculas"), ("ab", 1, "Palavra inteira"), (".*", 2, "Expressão regular")] {
                        let on = match k {
                            0 => &mut wb.search.query.match_case,
                            1 => &mut wb.search.query.whole_word,
                            _ => &mut wb.search.query.regex,
                        };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(label).size(11.0))
                                    .fill(if *on { pal.accent_subtle } else { Color32::TRANSPARENT })
                                    .min_size(vec2(26.0, 24.0)),
                            )
                            .on_hover_text(tip)
                            .clicked()
                        {
                            *on = !*on;
                        }
                    }
                });
                if wb.search.show_replace {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut wb.search.replace)
                                .hint_text(egui::RichText::new("Substituir").color(pal.desc))
                                .desired_width(ui.available_width() - 30.0),
                        );
                        if ui.add(egui::Button::new("⇄").min_size(vec2(24.0, 20.0))).on_hover_text("Substituir tudo").clicked() {
                            wb.actions.push(Action::Run("search.action.replaceAll".into(), None));
                        }
                    });
                }
            });
        });
        if ui.add(egui::Button::new(RichText::new("⋯").color(pal.desc)).frame(false)).on_hover_text("Mostrar filtros").clicked() {
            wb.search.show_details = !wb.search.show_details;
        }
        if wb.search.show_details {
            ui.label(RichText::new("arquivos a incluir").size(11.5).color(pal.desc));
            ui.add(
                egui::TextEdit::singleline(&mut wb.search.query.include)
                    .hint_text(egui::RichText::new("e.g. *.ts, src/**/include").color(pal.desc))
                    .desired_width(f32::INFINITY),
            );
            ui.label(RichText::new("arquivos a ignorar").size(11.5).color(pal.desc));
            ui.add(
                egui::TextEdit::singleline(&mut wb.search.query.exclude)
                    .hint_text(egui::RichText::new("e.g. *.ts, src/**/exclude").color(pal.desc))
                    .desired_width(f32::INFINITY),
            );
        }
    });
    // Search as you type (VS Code `search.searchOnType`, debounced).
    let key = wb.search.key();
    if key != wb.search.last_key {
        wb.search.last_key = key;
        if let Some(root) = wb.folder.clone() {
            wb.search.query.max_results = wb.settings.get("search.maxResults").as_u64().unwrap_or(20_000) as usize;
            let mut ex = rustide_files::glob::GlobSet::from_map(&wb.settings.get("files.exclude"))
                .merge(rustide_files::glob::GlobSet::from_map(&wb.settings.get("search.exclude")));
            if wb.settings.bool("search.useIgnoreFiles", true) {
                ex = ex.merge(rustide_files::search::gitignore(&root));
            }
            wb.search.start(root, ex);
        }
    }
    if wb.folder.is_none() {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            ui.label(RichText::new("Nenhuma pasta aberta.").color(pal.desc));
        });
        return;
    }
    if !wb.search.summary.is_empty() || wb.search.running {
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            let t = if wb.search.running { "Buscando...".to_string() } else { wb.search.summary.clone() };
            ui.add(egui::Label::new(RichText::new(t).size(12.0).color(pal.desc)).wrap());
        });
        ui.add_space(4.0);
    }
    let root = wb.folder.clone().unwrap();
    let mut open: Option<(PathBuf, usize, usize)> = None;
    let mut toggle: Option<PathBuf> = None;
    let mut replace_file: Option<PathBuf> = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        for f in &wb.search.results {
            let collapsed = wb.search.collapsed.contains(&f.path);
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), style::LIST_ROW_HEIGHT), Sense::click());
            if resp.hovered() {
                style::row_fill(ui.painter(), r, pal.list_hover);
            }
            icons::paint(
                ui.painter(),
                Rect::from_center_size(pos2(r.min.x + 14.0, r.center().y), vec2(14.0, 14.0)),
                if collapsed { Icon::ChevronRight } else { Icon::ChevronDown },
                pal.sidebar_fg,
            );
            let name = f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            icons::file_icon(ui.painter(), pos2(r.min.x + 30.0 + 1.0, r.center().y), &name, 16.0);
            let nr = ui.painter().text(pos2(r.min.x + 44.0, r.center().y), Align2::LEFT_CENTER, &name, FontId::proportional(style::UI_FONT), pal.sidebar_fg);
            let dir = f.path.parent().and_then(|p| p.strip_prefix(&root).ok()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            ui.painter().text(pos2(nr.max.x + 6.0, r.center().y), Align2::LEFT_CENTER, &dir, FontId::proportional(12.0), pal.desc);
            let badge = Rect::from_center_size(pos2(r.max.x - 18.0, r.center().y), vec2(22.0, 16.0));
            ui.painter().rect_filled(badge, 8.0, pal.surface);
            ui.painter().text(badge.center(), Align2::CENTER_CENTER, f.matches.len().to_string(), style::semibold(10.5), pal.fg);
            if wb.search.show_replace && resp.hovered() {
                let b = Rect::from_center_size(pos2(r.max.x - 44.0, r.center().y), vec2(20.0, 20.0));
                if ui.interact(b, egui::Id::new(("replace-file", &f.path)), Sense::click()).on_hover_text("Substituir tudo no arquivo").clicked() {
                    replace_file = Some(f.path.clone());
                }
                ui.painter().text(b.center(), Align2::CENTER_CENTER, "⇄", FontId::proportional(12.0), pal.fg);
            }
            if resp.clicked() {
                toggle = Some(f.path.clone());
            }
            if collapsed {
                continue;
            }
            for m in &f.matches {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), style::LIST_ROW_HEIGHT), Sense::click());
                if resp.hovered() {
                    style::row_fill(ui.painter(), r, pal.list_hover);
                }
                // Show some context before the match, like VS Code's preview.
                let chars: Vec<char> = m.text.chars().collect();
                let pre_start = m.start_col.saturating_sub(26);
                let pre: String = chars[pre_start..m.start_col.min(chars.len())].iter().collect::<String>().trim_start().to_string();
                let hit: String = chars[m.start_col.min(chars.len())..m.end_col.min(chars.len())].iter().collect();
                let post: String = chars[m.end_col.min(chars.len())..].iter().take(80).collect();
                let mut job = egui::text::LayoutJob::default();
                let f1 = egui::TextFormat { font_id: FontId::proportional(style::UI_FONT), color: pal.sidebar_fg, ..Default::default() };
                let mut f2 = f1.clone();
                if wb.search.show_replace && !wb.search.replace.is_empty() {
                    f2.strikethrough = Stroke::new(1.0_f32, pal.error);
                    f2.background = pal.gutter_deleted.gamma_multiply(0.35);
                    job.append(&pre, 0.0, f1.clone());
                    job.append(&hit, 0.0, f2);
                    let mut f3 = f1.clone();
                    f3.background = pal.gutter_added.gamma_multiply(0.35);
                    job.append(&wb.search.replace, 0.0, f3);
                } else {
                    f2.background = pal.find_match_hl;
                    job.append(&pre, 0.0, f1.clone());
                    job.append(&hit, 0.0, f2);
                }
                job.append(&post, 0.0, f1);
                job.wrap.max_rows = 1;
                job.wrap.max_width = r.width() - 40.0;
                let g = ui.fonts(|fo| fo.layout_job(job));
                ui.painter().galley(pos2(r.min.x + 40.0, r.center().y - g.size().y / 2.0), g, pal.sidebar_fg);
                if resp.clicked() {
                    open = Some((f.path.clone(), m.line, m.start_col));
                }
            }
        }
    });
    if let Some(p) = toggle {
        if !wb.search.collapsed.remove(&p) {
            wb.search.collapsed.insert(p);
        }
    }
    if let Some((p, l, c)) = open {
        let end = wb
            .search
            .results
            .iter()
            .find(|f| f.path == p)
            .and_then(|f| f.matches.iter().find(|m| m.line == l && m.start_col == c))
            .map(|m| m.end_col)
            .unwrap_or(c);
        wb.open_path(&p, Some(Position::new(l, c)), true);
        if let Some(d) = wb.active_doc() {
            d.ed.selections = vec![rustide_text::Selection::new(Position::new(l, c), Position::new(l, end))];
            d.reveal = true;
        }
    }
    if let Some(p) = replace_file {
        match rustide_files::search::replace_in_file(&p, &wb.search.query, &wb.search.replace) {
            Ok(n) => wb.status(&format!("{n} ocorrências substituídas em {}", p.display())),
            Err(e) => wb.notify(Severity::Error, &e.to_string()),
        }
        wb.search.last_key.clear();
    }
}

// ---------------------------------------------------------------------------------------------
// Source Control

fn scm(wb: &mut Workbench, ui: &mut egui::Ui) {
    let pal = wb.pal.clone();
    let h = header(ui, &pal, "CONTROLE DE VERSÃO");
    if wb.scm.root.is_none() {
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(20, 8)).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 10.0);
            if wb.folder.is_none() {
                ui.label(RichText::new("Para usar o Git, abra uma pasta que tenha um repositório Git.").color(pal.sidebar_fg));
                if primary_button(ui, &pal, "Abrir pasta") {
                    wb.actions.push(Action::Run("workbench.action.files.openFolder".into(), None));
                }
            } else if rustide_rpc::which("git").is_none() {
                ui.label(RichText::new("O Git não foi encontrado. Instale o Git ou indique o caminho em \"git.path\".").color(pal.sidebar_fg));
            } else {
                ui.label(RichText::new("A pasta aberta não tem repositório Git.").color(pal.sidebar_fg));
                if primary_button(ui, &pal, "Criar repositório") {
                    wb.actions.push(Action::Run("git.init".into(), None));
                }
            }
        });
        return;
    }
    if header_button(ui, &pal, h, 0, Icon::Refresh, "Atualizar") {
        wb.scm.request_refresh();
    }
    if header_button(ui, &pal, h, 1, Icon::Sync, "Pull e push") {
        wb.actions.push(Action::Run("git.sync".into(), None));
    }
    if header_button(ui, &pal, h, 2, Icon::Check, "Commit (Ctrl+Enter)") {
        wb.actions.push(Action::Run("git.commit".into(), None));
    }
    egui::Frame::NONE.inner_margin(egui::Margin { left: 14, right: 14, top: 2, bottom: 10 }).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 8.0);
        let hint = format!("Mensagem do commit em {}", wb.scm.status.branch);
        let te = ui.add(
            egui::TextEdit::multiline(&mut wb.scm.message)
                .hint_text(RichText::new(hint).color(pal.desc))
                .margin(vec2(10.0, 7.0))
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
        wb.scm.input_focused = te.has_focus();
        let n = wb.scm.status.staged.len();
        let label = if n > 0 { format!("Fazer commit de {n}") } else { "Fazer commit de tudo".to_string() };
        if primary_button(ui, &pal, &label) {
            wb.actions.push(Action::Run("git.commit".into(), None));
        }
        if let Some(b) = &wb.scm.busy {
            if b != "status" {
                ui.label(RichText::new(format!("Rodando git {b}...")).size(12.0).color(pal.desc));
            }
        }
        if let Some(e) = wb.scm.error.clone() {
            ui.add(egui::Label::new(RichText::new(e).size(12.0).color(pal.error)).wrap());
        }
    });
    let root = wb.scm.root.clone().unwrap();
    let staged = wb.scm.status.staged.clone();
    let changes = wb.scm.status.changes.clone();
    let merge = wb.scm.status.merge.clone();
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        for (title, list, kind) in [("Alterações em conflito", merge, 2), ("Alterações preparadas", staged, 1), ("Alterações", changes, 0)] {
            if list.is_empty() && kind != 0 {
                continue;
            }
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), style::LIST_ROW_HEIGHT), Sense::hover());
            icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 12.0, r.center().y), vec2(14.0, 14.0)), Icon::ChevronDown, pal.sidebar_fg);
            ui.painter().text(pos2(r.min.x + 22.0, r.center().y), Align2::LEFT_CENTER, title, FontId::proportional(style::UI_FONT), pal.sidebar_fg);
            let badge = Rect::from_center_size(pos2(r.max.x - 18.0, r.center().y), vec2(22.0, 16.0));
            ui.painter().rect_filled(badge, 8.0, pal.badge_bg);
            ui.painter().text(badge.center(), Align2::CENTER_CENTER, list.len().to_string(), FontId::proportional(11.0), pal.badge_fg);
            if ui.rect_contains_pointer(r) {
                let b = Rect::from_center_size(pos2(r.max.x - 44.0, r.center().y), vec2(20.0, 20.0));
                let tip = if kind == 1 { "Tirar todas da preparação" } else { "Preparar todas" };
                if ui.interact(b, egui::Id::new(("stage-all", kind)), Sense::click()).on_hover_text(tip).clicked() {
                    wb.actions.push(Action::Run(if kind == 1 { "git.unstageAll" } else { "git.stageAll" }.into(), None));
                }
                icons::paint(ui.painter(), b.shrink(4.0), if kind == 1 { Icon::Minus } else { Icon::Plus }, pal.sidebar_fg);
            }
            for c in &list {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), style::LIST_ROW_HEIGHT), Sense::click());
                if resp.hovered() {
                    style::row_fill(ui.painter(), r, pal.list_hover);
                }
                let name = c.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let col = match c.status {
                    rustide_git::Status::Untracked | rustide_git::Status::Added => pal.git_untracked,
                    rustide_git::Status::Deleted | rustide_git::Status::Conflict => pal.git_deleted,
                    _ => pal.git_modified,
                };
                icons::file_icon(ui.painter(), pos2(r.min.x + 30.0 + 1.0, r.center().y), &name, 16.0);
                let nr = ui.painter().text(
                    pos2(r.min.x + 44.0, r.center().y),
                    Align2::LEFT_CENTER,
                    &name,
                    FontId::proportional(style::UI_FONT),
                    if c.status == rustide_git::Status::Deleted { pal.desc } else { col },
                );
                let dir = c.path.parent().and_then(|p| p.strip_prefix(&root).ok()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                ui.painter().text(pos2(nr.max.x + 6.0, r.center().y), Align2::LEFT_CENTER, dir, FontId::proportional(12.0), pal.desc);
                ui.painter().text(pos2(r.max.x - 12.0, r.center().y), Align2::RIGHT_CENTER, c.status.letter(), FontId::proportional(12.0), col);
                if resp.hovered() {
                    let mut slot = 0;
                    let mut btn = |ui: &mut egui::Ui, icon: Icon, tip: &str, cmd: &str| {
                        let b = Rect::from_center_size(pos2(r.max.x - 36.0 - slot as f32 * 22.0, r.center().y), vec2(20.0, 20.0));
                        slot += 1;
                        ui.painter().rect_filled(b, 3.0, pal.sidebar_bg);
                        icons::paint(ui.painter(), b.shrink(4.0), icon, pal.sidebar_fg);
                        if ui.interact(b, egui::Id::new((cmd, &c.path)), Sense::click()).on_hover_text(tip).clicked() {
                            wb.actions.push(Action::Run(cmd.into(), Some(serde_json::json!({"path": c.path}))));
                        }
                    };
                    if kind == 1 {
                        btn(ui, Icon::Minus, "Tirar da preparação", "git.unstage");
                    } else {
                        btn(ui, Icon::Plus, "Preparar", "git.stage");
                        btn(ui, Icon::Discard, "Descartar alterações", "git.clean");
                    }
                }
                // Changed files open as a diff; new and deleted ones have only one side.
                if resp.clicked() {
                    match c.status {
                        rustide_git::Status::Untracked | rustide_git::Status::Added => {
                            wb.actions.push(Action::Open { path: c.path.clone(), pos: None, preview: true })
                        }
                        _ => wb.actions.push(Action::Run("git.openChange".into(), Some(serde_json::json!({"path": c.path, "staged": kind == 1})))),
                    }
                }
                resp.context_menu(|ui| {
                    if ui.button("Ver alterações (diff)").clicked() {
                        wb.actions.push(Action::Run("git.openChange".into(), Some(serde_json::json!({"path": c.path, "staged": kind == 1}))));
                        ui.close_menu();
                    }
                    if ui.button("Abrir arquivo").clicked() {
                        wb.actions.push(Action::Open { path: c.path.clone(), pos: None, preview: false });
                        ui.close_menu();
                    }
                });
            }
        }
        // History (VS Code's Source Control Graph).
        if !wb.scm.log.is_empty() {
            ui.add_space(6.0);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), style::LIST_ROW_HEIGHT), Sense::hover());
            ui.painter().text(pos2(r.min.x + 12.0, r.center().y), Align2::LEFT_CENTER, "HISTÓRICO", FontId::proportional(11.0), pal.sidebar_fg);
            for (i, c) in wb.scm.log.clone().iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), style::LIST_ROW_HEIGHT), Sense::hover());
                if resp.hovered() {
                    style::row_fill(ui.painter(), r, pal.list_hover);
                }
                let x = r.min.x + 20.0;
                if i + 1 < wb.scm.log.len() {
                    ui.painter().vline(x, r.center().y..=r.max.y, Stroke::new(2.0_f32, pal.list_highlight));
                }
                if i > 0 {
                    ui.painter().vline(x, r.min.y..=r.center().y, Stroke::new(2.0_f32, pal.list_highlight));
                }
                ui.painter().circle(pos2(x, r.center().y), 4.0, pal.sidebar_bg, Stroke::new(2.0_f32, pal.list_highlight));
                let mut job =
                    egui::text::LayoutJob::single_section(c.message.clone(), egui::TextFormat::simple(FontId::proportional(style::UI_FONT), pal.sidebar_fg));
                job.wrap = egui::text::TextWrapping::truncate_at_width((r.width() - 140.0).max(40.0));
                let g = ui.painter().layout_job(job);
                ui.painter().galley(pos2(x + 12.0, r.center().y - g.size().y / 2.0), g, pal.sidebar_fg);
                ui.painter().text(pos2(r.max.x - 8.0, r.center().y), Align2::RIGHT_CENTER, &c.author, FontId::proportional(11.5), pal.desc);
                resp.on_hover_text(format!("{} {}\n{} — {}", c.hash, c.message, c.author, c.date));
            }
        }
    });
}

// ---------------------------------------------------------------------------------------------
// Run and Debug

fn debug(wb: &mut Workbench, ui: &mut egui::Ui) {
    let pal = wb.pal.clone();
    header(ui, &pal, "RODAR E DEPURAR");
    egui::Frame::NONE.inner_margin(egui::Margin::symmetric(12, 4)).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 8.0);
        if wb.debug.active() {
            ui.horizontal(|ui| {
                let stopped = wb.debug.stopped();
                let mut b = |ui: &mut egui::Ui, icon: Icon, tip: &str, cmd: &str, enabled: bool| {
                    let (r, resp) = ui.allocate_exact_size(vec2(26.0, 24.0), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(r, 4.0, pal.list_hover);
                    }
                    icons::paint(ui.painter(), r.shrink(5.0), icon, if enabled { pal.list_highlight } else { pal.desc });
                    if resp.on_hover_text(tip).clicked() && enabled {
                        wb.actions.push(Action::Run(cmd.into(), None));
                    }
                };
                b(
                    ui,
                    if stopped { Icon::Play } else { Icon::Pause },
                    if stopped { "Continuar (F5)" } else { "Pausar (F6)" },
                    if stopped { "workbench.action.debug.continue" } else { "workbench.action.debug.pause" },
                    true,
                );
                b(ui, Icon::StepOver, "Pular (F10)", "workbench.action.debug.stepOver", stopped);
                b(ui, Icon::StepInto, "Entrar (F11)", "workbench.action.debug.stepInto", stopped);
                b(ui, Icon::StepOut, "Sair (Shift+F11)", "workbench.action.debug.stepOut", stopped);
                b(ui, Icon::Stop, "Parar (Shift+F5)", "workbench.action.debug.stop", true);
            });
            if wb.debug.stopped() {
                ui.label(RichText::new(format!("Pausado em {}", wb.debug.stop_reason)).size(12.0).color(pal.desc));
            }
        } else {
            if !wb.debug.configs.is_empty() {
                let names: Vec<String> = wb.debug.configs.iter().map(|c| c["name"].as_str().unwrap_or("(unnamed)").to_string()).collect();
                let sel = wb.debug.selected.min(names.len() - 1);
                ui.horizontal(|ui| {
                    if ui
                        .add(egui::Button::new(RichText::new("▶").color(pal.gutter_added)).min_size(vec2(26.0, 22.0)))
                        .on_hover_text("Iniciar depuração (F5)")
                        .clicked()
                    {
                        wb.actions.push(Action::Run("workbench.action.debug.start".into(), None));
                    }
                    egui::ComboBox::from_id_salt("launch-config").selected_text(&names[sel]).width(ui.available_width() - 10.0).show_ui(ui, |ui| {
                        for (i, n) in names.iter().enumerate() {
                            ui.selectable_value(&mut wb.debug.selected, i, n);
                        }
                    });
                });
            } else {
                if primary_button(ui, &pal, "Rodar e depurar") {
                    wb.actions.push(Action::Run("workbench.action.debug.start".into(), None));
                }
                ui.add(egui::Label::new(RichText::new("Para configurar a depuração, crie um launch.json.").color(pal.sidebar_fg)).wrap());
                if ui.link("criar um launch.json").clicked() {
                    wb.actions.push(Action::Run("debug.addConfiguration".into(), None));
                }
                if primary_button(ui, &pal, "Rodar sem depurar (Ctrl+F5)") {
                    wb.actions.push(Action::Run("workbench.action.debug.run".into(), None));
                }
            }
            if let Some(e) = &wb.debug.launch_error {
                ui.add(egui::Label::new(RichText::new(e).size(12.0).color(pal.error)).wrap());
            }
        }
    });
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        // Variables.
        let mut open = true;
        section(ui, &pal, "VARIÁVEIS", &mut open);
        let scopes = wb.debug.scopes.clone();
        for s in scopes {
            var_tree(wb, ui, &pal, &s.name, None, s.reference, 0);
        }
        // Call stack.
        section(ui, &pal, "PILHA DE CHAMADAS", &mut open);
        let frames = wb.debug.frames.clone();
        let mut select = None;
        for (i, f) in frames.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), style::LIST_ROW_HEIGHT), Sense::click());
            if i == wb.debug.current_frame {
                style::row_fill(ui.painter(), r, pal.list_active);
            } else if resp.hovered() {
                style::row_fill(ui.painter(), r, pal.list_hover);
            }
            ui.painter().text(pos2(r.min.x + 20.0, r.center().y), Align2::LEFT_CENTER, &f.name, FontId::proportional(style::UI_FONT), pal.sidebar_fg);
            let loc = f.path.as_ref().and_then(|p| p.file_name()).map(|n| format!("{}:{}", n.to_string_lossy(), f.line + 1)).unwrap_or_default();
            ui.painter().text(pos2(r.max.x - 8.0, r.center().y), Align2::RIGHT_CENTER, loc, FontId::proportional(11.5), pal.desc);
            if resp.clicked() {
                select = Some(i);
            }
        }
        if let Some(i) = select {
            wb.select_frame(i);
        }
        // Breakpoints.
        section(ui, &pal, "BREAKPOINTS", &mut open);
        let bps: Vec<(PathBuf, usize)> = wb.debug.breakpoints.iter().flat_map(|(p, s)| s.iter().map(move |l| (p.clone(), *l))).collect();
        for (p, l) in bps {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), style::LIST_ROW_HEIGHT), Sense::click());
            if resp.hovered() {
                style::row_fill(ui.painter(), r, pal.list_hover);
            }
            let verified = wb.debug.verified.get(&p).map(|v| v.iter().any(|(vl, ok)| *vl == l && *ok)).unwrap_or(!wb.debug.active());
            ui.painter().circle_filled(pos2(r.min.x + 22.0, r.center().y), 4.5, if verified { pal.breakpoint } else { pal.desc });
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            ui.painter().text(pos2(r.min.x + 34.0, r.center().y), Align2::LEFT_CENTER, &name, FontId::proportional(style::UI_FONT), pal.sidebar_fg);
            ui.painter().text(pos2(r.max.x - 8.0, r.center().y), Align2::RIGHT_CENTER, (l + 1).to_string(), FontId::proportional(11.5), pal.desc);
            if resp.clicked() {
                wb.actions.push(Action::Open { path: p.clone(), pos: Some(Position::new(l, 0)), preview: true });
            }
            if resp.secondary_clicked() || resp.middle_clicked() {
                wb.toggle_breakpoint(&p, l);
            }
        }
    });
}

/// `name: value` in the same monospace style for every variable, expandable or not.
fn var_label(ui: &egui::Ui, r: Rect, x: f32, name: &str, value: &str, pal: &Palette) {
    let font = FontId::monospace(12.5);
    let nr = ui.painter().text(pos2(x, r.center().y), Align2::LEFT_CENTER, format!("{name}:"), font.clone(), Color32::from_rgb(0xc5, 0x86, 0xc0));
    row_text(ui, nr.max.x + 6.0, r.center().y, r.max.x - 8.0, value, font, pal.list_highlight);
}

fn var_tree(wb: &mut Workbench, ui: &mut egui::Ui, pal: &Palette, name: &str, value: Option<&str>, reference: i64, depth: usize) {
    let expanded = wb.debug.expanded.contains(&reference) || depth == 0;
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), style::LIST_ROW_HEIGHT), Sense::click());
    if resp.hovered() {
        style::row_fill(ui.painter(), r, pal.list_hover);
    }
    let x = r.min.x + 8.0 + depth as f32 * 12.0;
    icons::paint(
        ui.painter(),
        Rect::from_center_size(pos2(x + 6.0, r.center().y), vec2(12.0, 12.0)),
        if expanded { Icon::ChevronDown } else { Icon::ChevronRight },
        pal.sidebar_fg,
    );
    match value {
        Some(v) => var_label(ui, r, x + 16.0, name, v, pal),
        None => {
            ui.painter().text(pos2(x + 16.0, r.center().y), Align2::LEFT_CENTER, name, FontId::proportional(style::UI_FONT), pal.sidebar_fg);
        }
    }
    if resp.clicked() && depth > 0 && !wb.debug.expanded.remove(&reference) {
        wb.debug.expanded.insert(reference);
        if !wb.debug.variables.contains_key(&reference) {
            if let Some(c) = wb.debug.client.as_mut() {
                c.variables(reference);
            }
        }
    }
    if !expanded {
        return;
    }
    let vars = wb.debug.variables.get(&reference).cloned().unwrap_or_default();
    for v in vars {
        if v.reference > 0 {
            var_tree(wb, ui, pal, &v.name, Some(&v.value), v.reference, depth + 1);
        } else {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), style::LIST_ROW_HEIGHT), Sense::hover());
            if resp.hovered() {
                style::row_fill(ui.painter(), r, pal.list_hover);
            }
            var_label(ui, r, r.min.x + 8.0 + (depth + 1) as f32 * 12.0 + 16.0, &v.name, &v.value, pal);
            resp.on_hover_text(format!("{} = {}", v.name, v.value));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Extensions

fn extensions(wb: &mut Workbench, ui: &mut egui::Ui) {
    let pal = wb.pal.clone();
    let h = header(ui, &pal, "EXTENSÕES");
    if header_button(ui, &pal, h, 0, Icon::Refresh, "Atualizar") {
        wb.restart_ext_host();
    }
    if header_button(ui, &pal, h, 1, Icon::Plus, "Instalar de um arquivo .vsix...") {
        wb.actions.push(Action::Run("workbench.extensions.action.installVSIX".into(), None));
    }
    egui::Frame::NONE.inner_margin(egui::Margin { left: 12, right: 12, top: 0, bottom: 6 }).show(ui, |ui| {
        ui.add(egui::TextEdit::singleline(&mut wb.ext_query).hint_text(egui::RichText::new("Buscar extensões").color(pal.desc)).desired_width(f32::INFINITY));
    });
    let q = wb.ext_query.to_lowercase();
    let list: Vec<rustide_extensions::Extension> = wb
        .extensions
        .iter()
        .filter(|e| q.is_empty() || e.display_name.to_lowercase().contains(&q) || e.id.to_lowercase().contains(&q) || e.description.to_lowercase().contains(&q))
        .cloned()
        .collect();
    let running: std::collections::HashSet<String> =
        if wb.ext_host.as_ref().is_some_and(|h| h.alive) { super::ext_host::runnable(wb).into_iter().map(|e| e.id).collect() } else { Default::default() };
    let mut open = true;
    section(ui, &pal, &format!("INSTALADAS  ({})", list.len()), &mut open);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if list.is_empty() && !q.is_empty() {
            empty_note(ui, &pal, "Nenhuma extensão instalada com esse nome.");
        } else if list.is_empty() {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "Nenhuma extensão encontrada. Coloque as pastas de extensão em {} (as de ~/.vscode/extensions também são lidas).",
                            rustide_config::paths::extensions_dir().display()
                        ))
                        .color(pal.desc)
                        .size(12.0),
                    )
                    .wrap(),
                );
            });
        }
        for e in list {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::click());
            let selected = wb.selected_extension.as_deref() == Some(e.id.as_str());
            if selected {
                style::row_fill(ui.painter(), r, pal.list_active);
            } else if resp.hovered() {
                style::row_fill(ui.painter(), r, pal.list_hover);
            }
            let icon = Rect::from_min_size(pos2(r.min.x + 12.0, r.min.y + 11.0), vec2(40.0, 40.0));
            let hue = e.id.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
            let col = Color32::from_rgb(60 + (hue % 140) as u8, 60 + ((hue / 7) % 140) as u8, 90 + ((hue / 13) % 140) as u8);
            ui.painter().rect_filled(icon, 6.0, col);
            ui.painter().text(
                icon.center(),
                Align2::CENTER_CENTER,
                e.display_name.chars().next().unwrap_or('?').to_uppercase().to_string(),
                FontId::proportional(20.0),
                Color32::WHITE,
            );
            let x = icon.max.x + 10.0;
            ui.painter().text(pos2(x, r.min.y + 14.0), Align2::LEFT_CENTER, &e.display_name, FontId::proportional(13.5), pal.sidebar_fg);
            let desc: String = e.description.chars().take(60).collect();
            ui.painter().text(pos2(x, r.min.y + 31.0), Align2::LEFT_CENTER, desc, FontId::proportional(12.0), pal.desc);
            let mut chips = Vec::new();
            if !e.themes.is_empty() {
                chips.push(format!("{} temas", e.themes.len()));
            }
            if !e.languages.is_empty() {
                chips.push(format!("{} linguagens", e.languages.len()));
            }
            if running.contains(&e.id) {
                chips.push("código rodando".into());
            } else if e.has_code {
                chips.push("código não roda".into());
            }
            if let Some(l) = wb.market.updates.get(&e.id.to_lowercase()) {
                chips.push(format!("atualização: v{}", l.version));
            }
            ui.painter().text(
                pos2(x, r.min.y + 48.0),
                Align2::LEFT_CENTER,
                format!("{}  {}", e.publisher, chips.join(" · ")),
                FontId::proportional(11.5),
                pal.desc,
            );
            if resp.clicked() {
                wb.selected_extension = Some(e.id.clone());
                wb.show_tab(super::Tab::Extension(e.id.clone()), true);
            }
        }
        if !q.trim().is_empty() {
            registry_results(wb, ui, &pal);
        }
    });
}

/// Results of the open registry for the search box, each with its Install button.
fn registry_results(wb: &mut Workbench, ui: &mut egui::Ui, pal: &Palette) {
    let mut open = true;
    let n = wb.market.results.len();
    section(ui, pal, &format!("OPEN VSX  ({n})"), &mut open);
    let note = if wb.market.searching {
        Some("Buscando...".to_string())
    } else if let Some(e) = &wb.market.error {
        Some(e.clone())
    } else if wb.ext_query.trim().chars().count() < 2 {
        Some("Digite ao menos 2 letras para buscar no registro.".into())
    } else if n == 0 && !wb.market.searched.is_empty() {
        Some("Nada encontrado no registro.".into())
    } else {
        None
    };
    if let Some(t) = note {
        empty_note(ui, pal, &t);
    }
    let installed: std::collections::HashSet<String> = wb.extensions.iter().map(|e| e.id.to_lowercase()).collect();
    let mut install = None;
    for l in wb.market.results.clone() {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::hover());
        let x = r.min.x + 14.0;
        let right = r.max.x - 12.0;
        let btn = Rect::from_min_size(pos2(right - 74.0, r.min.y + 17.0), vec2(74.0, 26.0));
        let title = if l.verified { format!("{}  ✓", l.display_name) } else { l.display_name.clone() };
        row_text(ui, x, r.min.y + 14.0, btn.min.x - 8.0, &title, FontId::proportional(13.5), pal.sidebar_fg);
        row_text(ui, x, r.min.y + 31.0, btn.min.x - 8.0, &l.description, FontId::proportional(12.0), pal.desc);
        row_text(
            ui,
            x,
            r.min.y + 48.0,
            btn.min.x - 8.0,
            &format!("{}  ·  v{}  ·  {} downloads", l.id, l.version, super::marketplace::short_count(l.downloads)),
            FontId::proportional(11.5),
            pal.desc,
        );
        let busy = wb.market.installing.as_deref() == Some(l.id.as_str());
        let has_update = wb.market.updates.contains_key(&l.id.to_lowercase());
        let (label, enabled) = if busy {
            ("Baixando...", false)
        } else if has_update {
            ("Atualizar", wb.market.installing.is_none())
        } else if installed.contains(&l.id.to_lowercase()) {
            ("Instalada", false)
        } else {
            ("Instalar", wb.market.installing.is_none())
        };
        // Painted by hand: `ui.put` would move the layout cursor up to the button.
        let resp = ui.interact(btn, egui::Id::new(("registry-install", &l.id)), if enabled { Sense::click() } else { Sense::hover() });
        let fill = match (enabled, resp.hovered()) {
            (true, true) => pal.button_bg.gamma_multiply(0.85),
            (true, false) => pal.button_bg,
            _ => pal.surface,
        };
        ui.painter().rect_filled(btn, style::RADIUS_ROW, fill);
        ui.painter().text(btn.center(), Align2::CENTER_CENTER, label, FontId::proportional(12.0), if enabled { pal.button_fg } else { pal.desc });
        if resp.clicked() {
            install = Some(l.clone());
        }
    }
    if let Some(l) = install {
        wb.market_install(l);
    }
}
