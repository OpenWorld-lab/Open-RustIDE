//! Title bar with menus and command center, activity bar, status bar, dialogs and
//! notification toasts (VS Code `parts/titlebar`, `activitybar`, `statusbar`, `notifications`).

use super::icons::{self, Icon};
use super::style;
use super::{Action, Dialog, Severity, View, Workbench};
use eframe::egui::{self, pos2, vec2, Align2, FontId, Rect, RichText, Sense, Stroke};
use std::time::Duration;

fn run(wb: &mut Workbench, ui: &mut egui::Ui, label: &str, cmd: &str) {
    let key = wb.keybindings.label_for(cmd).unwrap_or_default();
    let resp = ui.add(egui::Button::new(label).shortcut_text(key).frame(false).min_size(vec2(240.0, 22.0)));
    if resp.clicked() {
        wb.actions.push(Action::Run(cmd.into(), None));
        ui.close_menu();
    }
}

pub fn title_bar(wb: &mut Workbench, ctx: &egui::Context) {
    let pal = wb.pal.clone();
    egui::TopBottomPanel::top("titlebar").exact_height(style::TITLEBAR_HEIGHT).frame(egui::Frame::NONE.fill(pal.title_bg)).show_separator_line(false).show(
        ctx,
        |ui| {
            let r = ui.max_rect();
            ui.horizontal_centered(|ui| {
                ui.add_space(8.0);
                paint_mark(ui.painter(), Rect::from_center_size(pos2(r.min.x + 18.0, r.center().y), vec2(18.0, 18.0)));
                ui.add_space(26.0);
                ui.style_mut().visuals.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                ui.menu_button("File", |ui| {
                    run(wb, ui, "New Text File", "workbench.action.files.newUntitledFile");
                    ui.separator();
                    run(wb, ui, "Open File...", "workbench.action.files.openFile");
                    run(wb, ui, "Open Folder...", "workbench.action.files.openFolder");
                    run(wb, ui, "Close Folder", "workbench.action.closeFolder");
                    ui.separator();
                    run(wb, ui, "Save", "workbench.action.files.save");
                    run(wb, ui, "Save As...", "workbench.action.files.saveAs");
                    run(wb, ui, "Save All", "workbench.action.files.saveAll");
                    ui.separator();
                    run(wb, ui, "Settings", "workbench.action.openSettings");
                    run(wb, ui, "Keyboard Shortcuts", "workbench.action.openGlobalKeybindings");
                    run(wb, ui, "Color Theme", "workbench.action.selectTheme");
                    ui.separator();
                    run(wb, ui, "Revert File", "workbench.action.files.revert");
                    run(wb, ui, "Close Editor", "workbench.action.closeActiveEditor");
                    ui.separator();
                    run(wb, ui, "Exit", "workbench.action.quit");
                });
                ui.menu_button("Edit", |ui| {
                    run(wb, ui, "Undo", "undo");
                    run(wb, ui, "Redo", "redo");
                    ui.separator();
                    run(wb, ui, "Find", "actions.find");
                    run(wb, ui, "Replace", "editor.action.startFindReplaceAction");
                    run(wb, ui, "Find in Files", "workbench.view.search");
                    ui.separator();
                    run(wb, ui, "Toggle Line Comment", "editor.action.commentLine");
                });
                ui.menu_button("Selection", |ui| {
                    run(wb, ui, "Select All", "editor.action.selectAll");
                    run(wb, ui, "Expand Line Selection", "expandLineSelection");
                    ui.separator();
                    run(wb, ui, "Copy Line Up", "editor.action.copyLinesUpAction");
                    run(wb, ui, "Copy Line Down", "editor.action.copyLinesDownAction");
                    run(wb, ui, "Move Line Up", "editor.action.moveLinesUpAction");
                    run(wb, ui, "Move Line Down", "editor.action.moveLinesDownAction");
                    ui.separator();
                    run(wb, ui, "Add Cursor Above", "editor.action.insertCursorAbove");
                    run(wb, ui, "Add Cursor Below", "editor.action.insertCursorBelow");
                    run(wb, ui, "Add Next Occurrence", "editor.action.addSelectionToNextFindMatch");
                });
                ui.menu_button("View", |ui| {
                    run(wb, ui, "Command Palette...", "workbench.action.showCommands");
                    ui.separator();
                    run(wb, ui, "Explorer", "workbench.view.explorer");
                    run(wb, ui, "Search", "workbench.view.search");
                    run(wb, ui, "Source Control", "workbench.view.scm");
                    run(wb, ui, "Run", "workbench.view.debug");
                    run(wb, ui, "Extensions", "workbench.view.extensions");
                    ui.separator();
                    run(wb, ui, "Problems", "workbench.actions.view.problems");
                    run(wb, ui, "Output", "workbench.action.output.toggleOutput");
                    run(wb, ui, "Terminal", "workbench.action.terminal.toggleTerminal");
                    ui.separator();
                    run(wb, ui, "Toggle Primary Side Bar", "workbench.action.toggleSidebarVisibility");
                    run(wb, ui, "Toggle Panel", "workbench.action.togglePanel");
                    run(wb, ui, "Split Editor", "workbench.action.splitEditor");
                    run(wb, ui, "Toggle Word Wrap", "editor.action.toggleWordWrap");
                    run(wb, ui, "Toggle Minimap", "editor.action.toggleMinimap");
                    ui.separator();
                    run(wb, ui, "Zoom In", "workbench.action.zoomIn");
                    run(wb, ui, "Zoom Out", "workbench.action.zoomOut");
                    run(wb, ui, "Reset Zoom", "workbench.action.zoomReset");
                });
                ui.menu_button("Go", |ui| {
                    run(wb, ui, "Go to File...", "workbench.action.quickOpen");
                    run(wb, ui, "Go to Symbol in Editor...", "workbench.action.gotoSymbol");
                    run(wb, ui, "Go to Definition", "editor.action.revealDefinition");
                    run(wb, ui, "Go to References", "editor.action.goToReferences");
                    run(wb, ui, "Go to Line/Column...", "workbench.action.gotoLine");
                    ui.separator();
                    run(wb, ui, "Next Problem", "editor.action.marker.next");
                    run(wb, ui, "Previous Problem", "editor.action.marker.prev");
                });
                ui.menu_button("Run", |ui| {
                    run(wb, ui, "Start Debugging", "workbench.action.debug.start");
                    run(wb, ui, "Run Without Debugging", "workbench.action.debug.run");
                    run(wb, ui, "Stop Debugging", "workbench.action.debug.stop");
                    ui.separator();
                    run(wb, ui, "Step Over", "workbench.action.debug.stepOver");
                    run(wb, ui, "Step Into", "workbench.action.debug.stepInto");
                    run(wb, ui, "Step Out", "workbench.action.debug.stepOut");
                    run(wb, ui, "Continue", "workbench.action.debug.continue");
                    ui.separator();
                    run(wb, ui, "Toggle Breakpoint", "editor.debug.action.toggleBreakpoint");
                    run(wb, ui, "Add Configuration...", "debug.addConfiguration");
                });
                ui.menu_button("Terminal", |ui| {
                    run(wb, ui, "New Terminal", "workbench.action.terminal.new");
                    run(wb, ui, "Run Task...", "workbench.action.tasks.runTask");
                    run(wb, ui, "Run Build Task...", "workbench.action.tasks.build");
                    run(wb, ui, "Kill Terminal", "workbench.action.terminal.kill");
                });
                ui.menu_button("Help", |ui| {
                    run(wb, ui, "Welcome", "workbench.action.openWelcome");
                    run(wb, ui, "Show All Commands", "workbench.action.showCommands");
                    run(wb, ui, "Keyboard Shortcuts Reference", "workbench.action.openGlobalKeybindings");
                    run(wb, ui, "Toggle Developer Output", "workbench.action.output.toggleOutput");
                });
            });
            // Command center.
            let cw = 380.0f32.min(r.width() * 0.35);
            let cc = Rect::from_center_size(r.center(), vec2(cw, 22.0));
            if cc.min.x > r.min.x + 520.0 {
                let resp = ui.interact(cc, egui::Id::new("command-center"), Sense::click());
                ui.painter().rect(
                    cc,
                    6.0,
                    if resp.hovered() { pal.list_hover } else { pal.input_bg.gamma_multiply(0.6) },
                    Stroke::new(1.0_f32, pal.widget_border),
                    egui::StrokeKind::Inside,
                );
                icons::paint(ui.painter(), Rect::from_center_size(pos2(cc.min.x + 16.0, cc.center().y), vec2(14.0, 14.0)), Icon::Search, pal.desc);
                let name = wb.folder.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Open RustIDE".into());
                ui.painter().text(cc.center(), Align2::CENTER_CENTER, name, FontId::proportional(12.5), pal.title_fg);
                if resp.clicked() {
                    wb.actions.push(Action::Run("workbench.action.quickOpen".into(), None));
                }
            }
            // Layout toggles at the right.
            for (i, (icon, cmd, tip)) in [
                (Icon::Split, "workbench.action.togglePanel", "Toggle Panel (Ctrl+J)"),
                (Icon::Files, "workbench.action.toggleSidebarVisibility", "Toggle Primary Side Bar (Ctrl+B)"),
            ]
            .into_iter()
            .enumerate()
            {
                let b = Rect::from_center_size(pos2(r.max.x - 20.0 - i as f32 * 28.0, r.center().y), vec2(22.0, 22.0));
                let resp = ui.interact(b, egui::Id::new(("layout", i)), Sense::click()).on_hover_text(tip);
                if resp.hovered() {
                    ui.painter().rect_filled(b, 4.0, pal.list_hover);
                }
                icons::paint(ui.painter(), b.shrink(4.0), icon, pal.title_fg);
                if resp.clicked() {
                    wb.actions.push(Action::Run(cmd.into(), None));
                }
            }
        },
    );
}

pub fn activity_bar(wb: &mut Workbench, ctx: &egui::Context) {
    let pal = wb.pal.clone();
    egui::SidePanel::left("activitybar")
        .exact_width(style::ACTIVITYBAR_WIDTH)
        .resizable(false)
        .frame(egui::Frame::NONE.fill(pal.activity_bg))
        .show_separator_line(false)
        .show(ctx, |ui| {
            let r = ui.max_rect();
            let items = [
                (View::Explorer, Icon::Files, "Explorer (Ctrl+Shift+E)"),
                (View::Search, Icon::Search, "Search (Ctrl+Shift+F)"),
                (View::Scm, Icon::Scm, "Source Control (Ctrl+Shift+G)"),
                (View::Debug, Icon::Debug, "Run and Debug (Ctrl+Shift+D)"),
                (View::Extensions, Icon::Extensions, "Extensions (Ctrl+Shift+X)"),
            ];
            for (i, (view, icon, tip)) in items.into_iter().enumerate() {
                let a = Rect::from_min_size(
                    pos2(r.min.x, r.min.y + i as f32 * style::ACTIVITY_ACTION_HEIGHT),
                    vec2(style::ACTIVITYBAR_WIDTH, style::ACTIVITY_ACTION_HEIGHT),
                );
                let resp = ui.interact(a, egui::Id::new(("activity", i)), Sense::click()).on_hover_text(tip);
                let active = wb.sidebar_visible && wb.view == view;
                if active {
                    ui.painter().vline(a.min.x + 1.0, a.y_range(), Stroke::new(2.0_f32, pal.activity_border));
                }
                let col = if active || resp.hovered() { pal.activity_fg } else { pal.activity_inactive };
                icons::paint(ui.painter(), Rect::from_center_size(a.center(), vec2(24.0, 24.0)), icon, col);
                let badge = match view {
                    View::Scm => wb.scm.change_count(),
                    _ => 0,
                };
                if badge > 0 {
                    let b = Rect::from_center_size(pos2(a.center().x + 10.0, a.center().y + 10.0), vec2(16.0 + if badge > 9 { 6.0 } else { 0.0 }, 16.0));
                    ui.painter().rect_filled(b, 8.0, pal.badge_bg);
                    ui.painter().text(b.center(), Align2::CENTER_CENTER, badge.to_string(), FontId::proportional(9.5), pal.badge_fg);
                }
                if resp.clicked() {
                    if wb.view == view && wb.sidebar_visible {
                        wb.sidebar_visible = false;
                    } else {
                        wb.view = view;
                        wb.sidebar_visible = true;
                    }
                }
            }
            for (i, (icon, tip)) in [(Icon::Gear, "Manage"), (Icon::Account, "Accounts")].into_iter().enumerate() {
                let a = Rect::from_min_size(
                    pos2(r.min.x, r.max.y - (i + 1) as f32 * style::ACTIVITY_ACTION_HEIGHT),
                    vec2(style::ACTIVITYBAR_WIDTH, style::ACTIVITY_ACTION_HEIGHT),
                );
                let resp = ui.interact(a, egui::Id::new(("activity-bottom", i)), Sense::click()).on_hover_text(tip);
                icons::paint(
                    ui.painter(),
                    Rect::from_center_size(a.center(), vec2(24.0, 24.0)),
                    icon,
                    if resp.hovered() { pal.activity_fg } else { pal.activity_inactive },
                );
                if i == 0 {
                    resp.context_menu(|ui| {
                        run(wb, ui, "Command Palette...", "workbench.action.showCommands");
                        run(wb, ui, "Settings", "workbench.action.openSettings");
                        run(wb, ui, "Keyboard Shortcuts", "workbench.action.openGlobalKeybindings");
                        run(wb, ui, "Themes", "workbench.action.selectTheme");
                    });
                    if resp.clicked() {
                        wb.actions.push(Action::Run("workbench.action.openSettings".into(), None));
                    }
                }
            }
        });
}

pub fn status_bar(wb: &mut Workbench, ctx: &egui::Context) {
    if !wb.settings.bool("workbench.statusBar.visible", true) {
        return;
    }
    let pal = wb.pal.clone();
    let bg = if wb.debug.active() { pal.status_debug_bg } else { pal.status_bg };
    let fg = if wb.debug.active() { pal.button_fg } else { pal.status_fg };
    egui::TopBottomPanel::bottom("statusbar").exact_height(style::STATUSBAR_HEIGHT).frame(egui::Frame::NONE.fill(bg)).show_separator_line(false).show(
        ctx,
        |ui| {
            let r = ui.max_rect();
            ui.painter().hline(r.x_range(), r.min.y, Stroke::new(1.0_f32, pal.panel_border));
            let font = FontId::proportional(style::STATUSBAR_FONT);
            let pending: std::cell::RefCell<Vec<Action>> = Default::default();
            let item = |ui: &mut egui::Ui, x: &mut f32, right: bool, text: String, tip: &str, cmd: Option<&str>| {
                let g = ui.painter().layout_no_wrap(text.clone(), font.clone(), fg);
                let w = g.size().x + 16.0;
                let rr = if right {
                    Rect::from_min_size(pos2(*x - w, r.min.y), vec2(w, r.height()))
                } else {
                    Rect::from_min_size(pos2(*x, r.min.y), vec2(w, r.height()))
                };
                let resp = ui.interact(rr, egui::Id::new(("status", text.clone(), right)), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(rr, 0.0, pal.list_hover);
                }
                ui.painter().galley(pos2(rr.min.x + 8.0, rr.center().y - g.size().y / 2.0), g, fg);
                if !tip.is_empty() {
                    resp.clone().on_hover_text(tip);
                }
                if resp.clicked() {
                    if let Some(c) = cmd {
                        pending.borrow_mut().push(Action::Run(c.into(), None));
                    }
                }
                if right {
                    *x -= w;
                } else {
                    *x += w;
                }
            };
            // Remote indicator.
            let rem = Rect::from_min_size(r.min, vec2(34.0, r.height()));
            ui.painter().rect_filled(rem, 0.0, pal.remote_bg);
            icons::paint(ui.painter(), Rect::from_center_size(rem.center(), vec2(14.0, 14.0)), Icon::Remote, pal.remote_fg);
            let mut x = rem.max.x + 2.0;
            if wb.scm.root.is_some() {
                let st = &wb.scm.status;
                let sync = if st.ahead + st.behind > 0 { format!("  ↓{} ↑{}", st.behind, st.ahead) } else { String::new() };
                item(ui, &mut x, false, format!("⎇ {}{}", st.branch, sync), "Checkout Branch/Tag...", Some("git.checkout"));
            }
            let (e, w) = wb.problems.values().flatten().fold((0, 0), |(e, w), d| match d.severity {
                rustide_lsp::Severity::Error => (e + 1, w),
                rustide_lsp::Severity::Warning => (e, w + 1),
                _ => (e, w),
            });
            item(ui, &mut x, false, format!("⊗ {e}  ⚠ {w}"), "No Problems", Some("workbench.actions.view.problems"));
            if wb.debug.active() {
                item(ui, &mut x, false, "▶ Debugging".into(), "", Some("workbench.view.debug"));
            }
            if let Some((m, t)) = &wb.status_message {
                if t.elapsed() < Duration::from_secs(5) {
                    let m = m.clone();
                    item(ui, &mut x, false, m, "", None);
                }
            }
            if !wb.lsp.progress.is_empty() {
                let p: String = wb.lsp.progress.chars().take(60).collect();
                item(ui, &mut x, false, format!("⟳ {p}"), "", None);
            }
            let mut rx = r.max.x - 4.0;
            item(ui, &mut rx, true, "🔔".into(), "Notifications", Some("notifications.toggleList"));
            if let Some(id) = wb.active_doc_id() {
                let (pos, sels, tab, spaces, enc, eol, lang, selected) = {
                    let d = &wb.docs[&id];
                    let p = d.ed.primary();
                    let selected: usize = d.ed.selections.iter().map(|s| d.ed.model.text_in(s.start(), s.end()).chars().count()).sum();
                    (
                        p.head,
                        d.ed.selections.len(),
                        d.ed.options.tab_size,
                        d.ed.options.insert_spaces,
                        d.encoding,
                        d.ed.model.eol.label(),
                        d.language.clone(),
                        selected,
                    )
                };
                if let Some(s) = wb.lsp.status_for(&lang) {
                    item(ui, &mut rx, true, format!("{{}} {s}"), "Language server", Some("workbench.action.output.toggleOutput"));
                }
                item(ui, &mut rx, true, super::document::language_name(&lang), "Select Language Mode", Some("workbench.action.editor.changeLanguageMode"));
                item(ui, &mut rx, true, eol.into(), "Select End of Line Sequence", Some("workbench.action.editor.changeEOL"));
                item(ui, &mut rx, true, enc.into(), "Select Encoding", None);
                item(
                    ui,
                    &mut rx,
                    true,
                    if spaces { format!("Spaces: {tab}") } else { format!("Tab Size: {tab}") },
                    "Select Indentation",
                    Some("editor.action.indentationToggle"),
                );
                let text = if sels > 1 {
                    format!("{sels} selections ({selected} characters selected)")
                } else if selected > 0 {
                    format!("Ln {}, Col {} ({selected} selected)", pos.line + 1, pos.col + 1)
                } else {
                    format!("Ln {}, Col {}", pos.line + 1, pos.col + 1)
                };
                item(ui, &mut rx, true, text, "Go to Line/Column", Some("workbench.action.gotoLine"));
            }
            let _ = item;
            wb.actions.extend(pending.into_inner());
        },
    );
}

pub fn dialogs(wb: &mut Workbench, ctx: &egui::Context) {
    let Some(d) = wb.dialog.take() else { return };
    let pal = wb.pal.clone();
    let mut keep = true;
    let mut result: Option<(String, std::path::PathBuf, String)> = None;
    let mut save_choice: Option<u8> = None;
    let enter = ctx.input(|i| i.key_pressed(egui::Key::Enter));
    let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let mut dialog = d;
    egui::Window::new("dialog")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .anchor(egui::Align2::CENTER_TOP, vec2(0.0, 80.0))
        .fixed_size(vec2(420.0, 0.0))
        .frame(egui::Frame::window(&ctx.style()).fill(pal.widget_bg))
        .show(ctx, |ui| match &mut dialog {
            Dialog::Input { title, value, action, target } => {
                ui.label(RichText::new(title.as_str()).strong());
                let te = ui.add(egui::TextEdit::singleline(value).desired_width(f32::INFINITY));
                te.request_focus();
                if let Err(e) = rustide_files::ops::validate_name(value) {
                    if !value.is_empty() {
                        ui.label(RichText::new(e).color(pal.error).size(12.0));
                    }
                }
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() || enter {
                        result = Some((action.clone(), target.clone(), value.clone()));
                    }
                    if ui.button("Cancel").clicked() || esc {
                        keep = false;
                    }
                });
            }
            Dialog::Confirm { title, detail, action, target } => {
                ui.label(RichText::new(title.as_str()).strong());
                ui.label(RichText::new(detail.as_str()).color(pal.desc));
                ui.horizontal(|ui| {
                    if ui.button("Delete").clicked() || enter {
                        result = Some((action.clone(), target.clone(), String::new()));
                    }
                    if ui.button("Cancel").clicked() || esc {
                        keep = false;
                    }
                });
            }
            Dialog::SaveChanges { tab_group, tab_index } => {
                let name = wb
                    .groups
                    .get(*tab_group)
                    .and_then(|g| g.tabs.get(*tab_index))
                    .and_then(|t| if let super::Tab::Doc(id) = t { wb.docs.get(id).map(|d| d.title()) } else { None })
                    .unwrap_or_default();
                ui.label(RichText::new(format!("Do you want to save the changes you made to {name}?")).strong());
                ui.label(RichText::new("Your changes will be lost if you don't save them.").color(pal.desc));
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() || enter {
                        save_choice = Some(0);
                    }
                    if ui.button("Don't Save").clicked() {
                        save_choice = Some(1);
                    }
                    if ui.button("Cancel").clicked() || esc {
                        save_choice = Some(2);
                    }
                });
            }
        });
    if let Dialog::SaveChanges { tab_group, tab_index } = &dialog {
        let (g, t) = (*tab_group, *tab_index);
        match save_choice {
            Some(0) => {
                if let Some(super::Tab::Doc(id)) = wb.groups.get(g).and_then(|gr| gr.tabs.get(t)).cloned() {
                    if wb.save_doc(id, false) {
                        wb.close_tab(g, t, true);
                    }
                }
                return;
            }
            Some(1) => {
                wb.close_tab(g, t, true);
                return;
            }
            Some(_) => return,
            None => {}
        }
    }
    if let Some((action, target, value)) = result {
        wb.file_dialog_result(&action, &target, &value);
        return;
    }
    if keep {
        wb.dialog = Some(dialog);
    }
}

pub fn notifications(wb: &mut Workbench, ctx: &egui::Context) {
    let pal = wb.pal.clone();
    let live: Vec<usize> = wb
        .notifications
        .iter()
        .enumerate()
        .filter(|(_, n)| n.at.elapsed() < Duration::from_secs(if matches!(n.severity, Severity::Error) { 12 } else { 6 }))
        .map(|(i, _)| i)
        .collect();
    if live.is_empty() || wb.screenshot.is_some() {
        return;
    }
    let screen = ctx.screen_rect();
    let mut y = screen.max.y - style::STATUSBAR_HEIGHT - 10.0;
    for i in live.into_iter().rev().take(3) {
        let n = &wb.notifications[i];
        let (icon, col) = match n.severity {
            Severity::Error => (Icon::Error, pal.error),
            Severity::Warning => (Icon::Warning, pal.warning),
            Severity::Info => (Icon::Info, pal.info),
        };
        let text = n.text.clone();
        let h = 56.0;
        y -= h + 6.0;
        egui::Area::new(egui::Id::new(("toast", i))).fixed_pos(pos2(screen.max.x - 460.0, y)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::NONE.fill(pal.widget_bg).stroke(Stroke::new(1.0_f32, pal.widget_border)).corner_radius(style::RADIUS_POPOVER).inner_margin(12).show(
                ui,
                |ui| {
                    ui.set_width(430.0);
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                        icons::paint(ui.painter(), r, icon, col);
                        ui.add(egui::Label::new(RichText::new(text).color(pal.fg)).wrap());
                    });
                },
            );
        });
    }
}

/// Draws the Open RustIDE mark (see `brand.rs`) as vector shapes in `r`.
fn paint_mark(p: &egui::Painter, r: Rect) {
    use crate::brand::{BRACKETS, CANVAS, CORNER, CREAM, CURSOR, CYAN, INK, STROKE};
    let k = r.width() / CANVAS;
    let at = |(x, y): (f32, f32)| pos2(r.min.x + x * k, r.min.y + y * k);
    let rgb = |c: [u8; 3]| egui::Color32::from_rgb(c[0], c[1], c[2]);
    p.rect_filled(r, CORNER * k, rgb(CREAM));
    let capsule = |a: (f32, f32), b: (f32, f32), c: egui::Color32| {
        p.line_segment([at(a), at(b)], Stroke::new(STROKE * k, c));
        p.circle_filled(at(a), STROKE * k / 2.0, c);
        p.circle_filled(at(b), STROKE * k / 2.0, c);
    };
    for l in BRACKETS {
        for s in l.windows(2) {
            capsule(s[0], s[1], rgb(INK));
        }
    }
    capsule(CURSOR[0], CURSOR[1], rgb(CYAN));
}
