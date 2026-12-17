//! Command registry and dispatch (VS Code `CommandsRegistry` + `MenuRegistry`). Every menu,
//! keybinding, palette entry and button runs a command id through `run_command`.

use super::document::LANGUAGES;
use super::quick_input::PickItem;
use super::{Action, Focus, Group, PanelView, Severity, Tab, View, Workbench};
use eframe::egui::Context;
use ferrite_text::Position;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Commands a focused terminal lets through instead of sending the keys to the shell.
pub const SKIP_SHELL: &[&str] = &[
    "workbench.action.showCommands",
    "workbench.action.quickOpen",
    "workbench.action.togglePanel",
    "workbench.action.terminal.toggleTerminal",
    "workbench.action.terminal.new",
    "workbench.action.toggleSidebarVisibility",
    "workbench.view.explorer",
    "workbench.view.search",
    "workbench.view.scm",
    "workbench.view.debug",
    "workbench.view.extensions",
    "workbench.action.debug.start",
    "workbench.action.debug.continue",
    "workbench.action.debug.stop",
    "workbench.action.debug.stepOver",
    "workbench.action.debug.stepInto",
    "workbench.action.debug.stepOut",
    "workbench.action.openSettings",
    "workbench.action.nextEditor",
    "workbench.action.previousEditor",
];

/// (id, palette title).
pub const COMMANDS: &[(&str, &str)] = &[
    ("workbench.action.showCommands", "Show All Commands"),
    ("workbench.action.quickOpen", "Go to File..."),
    ("workbench.action.gotoLine", "Go to Line/Column..."),
    ("workbench.action.gotoSymbol", "Go to Symbol in Editor..."),
    ("workbench.action.files.newUntitledFile", "File: New Untitled Text File"),
    ("workbench.action.files.openFile", "File: Open File..."),
    ("workbench.action.files.openFolder", "File: Open Folder..."),
    ("workbench.action.closeFolder", "Workspaces: Close Folder"),
    ("workbench.action.files.save", "File: Save"),
    ("workbench.action.files.saveAs", "File: Save As..."),
    ("workbench.action.files.saveAll", "File: Save All Files"),
    ("workbench.action.files.revert", "File: Revert File"),
    ("workbench.action.closeActiveEditor", "View: Close Editor"),
    ("workbench.action.closeAllEditors", "View: Close All Editors"),
    ("workbench.action.closeEditorsInGroup", "View: Close All Editors in Group"),
    ("workbench.action.reopenClosedEditor", "View: Reopen Closed Editor"),
    ("workbench.action.keepEditor", "View: Keep Editor"),
    ("workbench.action.nextEditor", "View: Open Next Editor"),
    ("workbench.action.previousEditor", "View: Open Previous Editor"),
    ("workbench.action.splitEditor", "View: Split Editor"),
    ("workbench.action.toggleSidebarVisibility", "View: Toggle Primary Side Bar Visibility"),
    ("workbench.action.togglePanel", "View: Toggle Panel Visibility"),
    ("workbench.view.explorer", "View: Show Explorer"),
    ("workbench.view.search", "View: Show Search"),
    ("workbench.view.scm", "View: Show Source Control"),
    ("workbench.view.debug", "View: Show Run and Debug"),
    ("workbench.view.extensions", "View: Show Extensions"),
    ("workbench.actions.view.problems", "View: Toggle Problems"),
    ("workbench.action.output.toggleOutput", "View: Toggle Output"),
    ("workbench.files.action.showActiveFileInExplorer", "File: Reveal Active File in Explorer View"),
    ("workbench.action.zoomIn", "View: Zoom In"),
    ("workbench.action.zoomOut", "View: Zoom Out"),
    ("workbench.action.zoomReset", "View: Reset Zoom"),
    ("workbench.action.openSettings", "Preferences: Open Settings (UI)"),
    ("workbench.action.openSettingsJson", "Preferences: Open User Settings (JSON)"),
    ("workbench.action.openWorkspaceSettingsFile", "Preferences: Open Workspace Settings (JSON)"),
    ("workbench.action.openGlobalKeybindings", "Preferences: Open Keyboard Shortcuts"),
    ("workbench.action.openGlobalKeybindingsFile", "Preferences: Open Keyboard Shortcuts (JSON)"),
    ("workbench.action.selectTheme", "Preferences: Color Theme"),
    ("workbench.action.openWelcome", "Help: Welcome"),
    ("workbench.action.editor.changeLanguageMode", "Change Language Mode"),
    ("workbench.action.editor.changeEOL", "Change End of Line Sequence"),
    ("editor.action.indentationToggle", "Toggle Indentation (Spaces/Tabs)"),
    ("editor.action.toggleWordWrap", "View: Toggle Word Wrap"),
    ("editor.action.toggleMinimap", "View: Toggle Minimap"),
    ("undo", "Undo"),
    ("redo", "Redo"),
    ("actions.find", "Find"),
    ("editor.action.startFindReplaceAction", "Replace"),
    ("editor.action.nextMatchFindAction", "Find Next"),
    ("editor.action.previousMatchFindAction", "Find Previous"),
    ("editor.action.selectAll", "Select All"),
    ("expandLineSelection", "Expand Line Selection"),
    ("editor.action.addSelectionToNextFindMatch", "Add Selection to Next Find Match"),
    ("editor.action.insertCursorAbove", "Add Cursor Above"),
    ("editor.action.insertCursorBelow", "Add Cursor Below"),
    ("editor.action.moveLinesUpAction", "Move Line Up"),
    ("editor.action.moveLinesDownAction", "Move Line Down"),
    ("editor.action.copyLinesUpAction", "Copy Line Up"),
    ("editor.action.copyLinesDownAction", "Copy Line Down"),
    ("editor.action.deleteLines", "Delete Line"),
    ("editor.action.commentLine", "Toggle Line Comment"),
    ("editor.action.indentLines", "Indent Line"),
    ("editor.action.outdentLines", "Outdent Line"),
    ("editor.action.trimTrailingWhitespace", "Trim Trailing Whitespace"),
    ("editor.action.triggerSuggest", "Trigger Suggest"),
    ("editor.action.showHover", "Show or Focus Hover"),
    ("editor.action.revealDefinition", "Go to Definition"),
    ("editor.action.goToReferences", "Go to References"),
    ("editor.action.rename", "Rename Symbol"),
    ("editor.action.formatDocument", "Format Document"),
    ("editor.action.marker.next", "Go to Next Problem (Error, Warning, Info)"),
    ("editor.action.marker.prev", "Go to Previous Problem (Error, Warning, Info)"),
    ("workbench.action.terminal.new", "Terminal: Create New Terminal"),
    ("workbench.action.terminal.toggleTerminal", "View: Toggle Terminal"),
    ("workbench.action.terminal.kill", "Terminal: Kill the Active Terminal Instance"),
    ("workbench.action.terminal.clear", "Terminal: Clear"),
    ("workbench.action.tasks.runTask", "Tasks: Run Task"),
    ("workbench.action.tasks.build", "Tasks: Run Build Task"),
    ("workbench.action.debug.start", "Debug: Start Debugging"),
    ("workbench.action.debug.run", "Debug: Start Without Debugging"),
    ("workbench.action.debug.stop", "Debug: Stop"),
    ("workbench.action.debug.continue", "Debug: Continue"),
    ("workbench.action.debug.pause", "Debug: Pause"),
    ("workbench.action.debug.stepOver", "Debug: Step Over"),
    ("workbench.action.debug.stepInto", "Debug: Step Into"),
    ("workbench.action.debug.stepOut", "Debug: Step Out"),
    ("editor.debug.action.toggleBreakpoint", "Debug: Toggle Breakpoint"),
    ("debug.addConfiguration", "Debug: Add Configuration..."),
    ("git.init", "Git: Initialize Repository"),
    ("git.refresh", "Git: Refresh"),
    ("git.commit", "Git: Commit"),
    ("git.stageAll", "Git: Stage All Changes"),
    ("git.unstageAll", "Git: Unstage All Changes"),
    ("git.pull", "Git: Pull"),
    ("git.push", "Git: Push"),
    ("git.fetch", "Git: Fetch"),
    ("git.sync", "Git: Sync"),
    ("git.checkout", "Git: Checkout to..."),
    ("git.branch", "Git: Create Branch..."),
    ("git.openChange", "Git: Open Changes"),
    ("explorer.newFile", "File: New File..."),
    ("explorer.newFolder", "File: New Folder..."),
    ("workbench.action.quit", "File: Exit"),
];

pub fn save_file_dialog(folder: Option<&Path>, name: &str) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new().set_file_name(name);
    if let Some(f) = folder {
        d = d.set_directory(f);
    }
    d.save_file()
}

pub fn reveal_in_os(p: &Path) {
    let mut c = if cfg!(windows) {
        let mut c = std::process::Command::new("explorer");
        c.arg(format!("/select,{}", p.display()));
        c
    } else if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.arg("-R").arg(p);
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(p.parent().unwrap_or(p));
        c
    };
    let _ = c.spawn();
}

fn arg_path(args: &Option<Value>, key: &str) -> Option<PathBuf> {
    args.as_ref().and_then(|a| a[key].as_str()).map(PathBuf::from)
}

impl Workbench {
    fn with_doc(&mut self, f: impl FnOnce(&mut super::document::Document)) {
        if let Some(id) = self.active_doc_id() {
            if let Some(d) = self.docs.get_mut(&id) {
                let before = d.ed.selections.iter().map(|s| s.start().line).min().unwrap_or(0);
                let v = d.version();
                f(d);
                if d.version() != v {
                    let after = d.ed.selections.iter().map(|s| s.start().line).min().unwrap_or(0);
                    d.changed_from(before.min(after).saturating_sub(1));
                    d.seen_version = d.version();
                }
                d.reveal = true;
            }
        }
    }

    pub fn file_dialog_result(&mut self, action: &str, target: &Path, value: &str) {
        use ferrite_files::ops::{apply, FileOp};
        if action == "lspRename" {
            self.lsp_request("rename", Some(value.to_string()));
            return;
        }
        if action == "gitBranch" {
            let b = value.trim().replace(' ', "-");
            if !b.is_empty() {
                self.scm.run_op("checkout -b", move |r| r.create_branch(&b).map(|_| String::new()));
            }
            return;
        }
        if action != "delete" {
            if let Err(e) = ferrite_files::ops::validate_name(value) {
                self.notify(Severity::Error, &e);
                return;
            }
        }
        let op = match action {
            "newFile" => FileOp::CreateFile(target.join(value)),
            "newFolder" => FileOp::CreateFolder(target.join(value)),
            "rename" => FileOp::Rename(target.to_path_buf(), target.with_file_name(value)),
            _ => FileOp::Delete(target.to_path_buf(), None),
        };
        match apply(&op) {
            Ok(undo) => {
                if let Some(u) = undo {
                    self.file_undo.push(u);
                }
                if let Some(t) = &mut self.tree {
                    t.refresh();
                }
                match &op {
                    FileOp::CreateFile(p) => self.open_path(p, None, false),
                    FileOp::Rename(a, b) => {
                        if let Some(id) = self.find_doc_by_path(a) {
                            let lang = self.language_for(b);
                            let d = self.docs.get_mut(&id).unwrap();
                            d.path = Some(b.clone());
                            d.set_language(&lang);
                        }
                    }
                    _ => {}
                }
                self.scm.request_refresh();
            }
            Err(e) => self.notify(Severity::Error, &e.to_string()),
        }
    }

    pub fn run_command(&mut self, ctx: &Context, cmd: &str, args: Option<Value>) {
        match cmd {
            "noop" => {}
            "workbench.action.showCommands" => self.open_quick(">"),
            "workbench.action.quickOpen" => self.open_quick(""),
            "workbench.action.gotoLine" => self.open_quick(":"),
            "workbench.action.gotoSymbol" => {
                self.symbols_picker_pending = true;
                self.lsp_request("symbols", None);
            }
            "workbench.action.files.newUntitledFile" => {
                let id = self.new_doc(None, "", "UTF-8", "plaintext");
                self.show_tab(Tab::Doc(id), false);
                self.editor_focus_request = true;
            }
            "workbench.action.files.openFile" => {
                let mut d = rfd::FileDialog::new();
                if let Some(f) = &self.folder {
                    d = d.set_directory(f);
                }
                if let Some(files) = d.pick_files() {
                    for f in files {
                        self.open_path(&f, None, false);
                    }
                }
            }
            "workbench.action.files.openFolder" => {
                if let Some(f) = rfd::FileDialog::new().pick_folder() {
                    self.groups = vec![Group::default()];
                    self.docs.retain(|_, d| d.is_dirty());
                    let ids: Vec<u64> = self.docs.keys().copied().collect();
                    for id in ids {
                        self.groups[0].tabs.push(Tab::Doc(id));
                    }
                    self.open_folder(f);
                }
            }
            "workbench.action.closeFolder" => {
                self.close_folder();
                self.groups = vec![Group { tabs: vec![Tab::Welcome], active: 0, preview: None }];
                self.docs.retain(|_, d| d.is_dirty());
            }
            "workbench.action.files.save" => {
                if let Some(id) = self.active_doc_id() {
                    if self.settings.bool_for("editor.formatOnSave", self.docs.get(&id).map(|d| d.language.as_str()), false) {
                        self.lsp_request("format", None);
                    }
                    self.save_doc(id, false);
                }
            }
            "workbench.action.files.saveAs" => {
                if let Some(id) = self.active_doc_id() {
                    self.save_doc(id, true);
                }
            }
            "workbench.action.files.saveAll" => {
                let ids: Vec<u64> = self.docs.iter().filter(|(_, d)| d.is_dirty() && d.path.is_some()).map(|(i, _)| *i).collect();
                for id in ids {
                    self.save_doc(id, false);
                }
            }
            "workbench.action.files.revert" => {
                if let Some(d) = self.active_doc() {
                    if let Some(p) = d.path.clone() {
                        if let Ok((t, _)) = ferrite_files::read_text(&p) {
                            d.ed.set_text(&t);
                            d.ed.model.mark_saved();
                            d.changed_from(0);
                        }
                    }
                }
            }
            "workbench.action.closeActiveEditor" => {
                let g = self.active_group;
                if !self.groups[g].tabs.is_empty() {
                    let a = self.groups[g].active;
                    self.close_tab(g, a, false);
                }
            }
            "workbench.action.closeAllEditors" | "workbench.action.closeEditorsInGroup" => {
                let groups: Vec<usize> = if cmd == "workbench.action.closeAllEditors" { (0..self.groups.len()).rev().collect() } else { vec![self.active_group] };
                for g in groups {
                    if g >= self.groups.len() {
                        continue;
                    }
                    for t in (0..self.groups[g].tabs.len()).rev() {
                        if g < self.groups.len() && t < self.groups[g].tabs.len() {
                            self.close_tab(g, t, false);
                            if self.dialog.is_some() {
                                return;
                            }
                        }
                    }
                }
            }
            "workbench.action.closeOtherEditors" => {
                let (g, keep) = args.as_ref().map(|a| (a["group"].as_u64().unwrap_or(0) as usize, a["keep"].as_u64().unwrap_or(0) as usize)).unwrap_or((self.active_group, self.groups[self.active_group].active));
                for t in (0..self.groups[g].tabs.len()).rev() {
                    if t != keep {
                        self.close_tab(g, t, false);
                    }
                }
            }
            "workbench.action.reopenClosedEditor" => {
                if let Some(p) = self.closed.pop() {
                    self.open_path(&p, None, false);
                }
            }
            "workbench.action.keepEditor" => self.pin_active(),
            "workbench.action.nextEditor" | "workbench.action.previousEditor" => {
                let g = &mut self.groups[self.active_group];
                let n = g.tabs.len();
                if n > 0 {
                    g.active = if cmd.ends_with("nextEditor") { (g.active + 1) % n } else { (g.active + n - 1) % n };
                }
                self.editor_focus_request = true;
            }
            "workbench.action.splitEditor" => {
                if let Some(tab) = self.groups[self.active_group].active_tab().cloned() {
                    if self.groups.len() < 3 {
                        self.groups.insert(self.active_group + 1, Group { tabs: vec![tab], active: 0, preview: None });
                        self.active_group += 1;
                    }
                }
            }
            "workbench.action.toggleSidebarVisibility" => self.sidebar_visible = !self.sidebar_visible,
            "workbench.action.togglePanel" => self.panel_visible = !self.panel_visible,
            "workbench.view.explorer" | "workbench.view.search" | "workbench.view.scm" | "workbench.view.debug" | "workbench.view.extensions" => {
                self.view = match cmd {
                    "workbench.view.explorer" => View::Explorer,
                    "workbench.view.search" => View::Search,
                    "workbench.view.scm" => View::Scm,
                    "workbench.view.debug" => View::Debug,
                    _ => View::Extensions,
                };
                self.sidebar_visible = true;
                self.focus = Focus::Other;
                if self.view == View::Search {
                    if let Some(d) = self.active_doc() {
                        let s = d.ed.primary();
                        if !s.is_empty() && s.anchor.line == s.head.line {
                            let t = d.ed.model.text_in(s.start(), s.end());
                            self.search.query.pattern = t;
                        }
                    }
                    self.search.focus_request = true;
                }
            }
            "workbench.actions.view.problems" | "workbench.action.output.toggleOutput" => {
                let v = if cmd.contains("problems") { PanelView::Problems } else { PanelView::Output };
                if self.panel_visible && self.panel_view == v {
                    self.panel_visible = false;
                } else {
                    self.panel_visible = true;
                    self.panel_view = v;
                }
            }
            "workbench.files.action.showActiveFileInExplorer" => {
                if let Some(p) = self.active_doc().and_then(|d| d.path.clone()) {
                    if let Some(t) = &mut self.tree {
                        t.reveal(&p);
                    }
                    self.explorer_selected = Some(p);
                    self.view = View::Explorer;
                    self.sidebar_visible = true;
                }
            }
            "workbench.action.zoomIn" | "workbench.action.zoomOut" | "workbench.action.zoomReset" => {
                self.zoom_level = match cmd {
                    "workbench.action.zoomIn" => (self.zoom_level + 1.0).min(8.0),
                    "workbench.action.zoomOut" => (self.zoom_level - 1.0).max(-8.0),
                    _ => 0.0,
                };
                ctx.set_zoom_factor(1.2f32.powf(self.zoom_level));
                let _ = self.settings.set_user("window.zoomLevel", serde_json::json!(self.zoom_level));
            }
            "workbench.action.openSettings" => self.show_tab(Tab::Settings, false),
            "workbench.action.openSettingsJson" => {
                let f = self.settings.user_file.clone();
                if !f.exists() {
                    let _ = std::fs::create_dir_all(f.parent().unwrap());
                    let _ = std::fs::write(&f, "{\n}\n");
                }
                self.open_path(&f, None, false);
            }
            "workbench.action.openWorkspaceSettingsFile" => {
                if let Some(f) = self.settings.workspace_file.clone() {
                    if !f.exists() {
                        let _ = std::fs::create_dir_all(f.parent().unwrap());
                        let _ = std::fs::write(&f, "{\n}\n");
                    }
                    self.open_path(&f, None, false);
                }
            }
            "workbench.action.openGlobalKeybindings" => self.show_tab(Tab::Keybindings, false),
            "workbench.action.openGlobalKeybindingsFile" => {
                let f = ferrite_config::paths::user_keybindings_file();
                if !f.exists() {
                    let _ = std::fs::create_dir_all(f.parent().unwrap());
                    let _ = std::fs::write(&f, "// Place your key bindings in this file to override the defaults\n[\n]\n");
                }
                self.open_path(&f, None, false);
            }
            "workbench.action.selectTheme" => {
                let items = self.theme_labels().into_iter().map(|(l, _)| PickItem { label: l.clone(), detail: String::new(), action: Action::Run("ferrite.setTheme".into(), Some(Value::String(l))) }).collect();
                self.open_picker("Select Color Theme", items);
            }
            "ferrite.setTheme" => {
                if let Some(Value::String(t)) = args {
                    let _ = self.settings.set_user("workbench.colorTheme", Value::String(t));
                    self.pending_settings_apply = true;
                }
            }
            "workbench.action.openWelcome" => self.show_tab(Tab::Welcome, false),
            "workbench.action.editor.changeLanguageMode" => {
                let items = LANGUAGES.iter().map(|l| PickItem { label: super::document::language_name(l), detail: format!("({l})"), action: Action::Run("ferrite.setLanguage".into(), Some(Value::String(l.to_string()))) }).collect();
                self.open_picker("Select Language Mode", items);
            }
            "ferrite.setLanguage" => {
                if let (Some(Value::String(l)), Some(id)) = (args, self.active_doc_id()) {
                    if let Some(d) = self.docs.get_mut(&id) {
                        if let Some(p) = d.path.clone() {
                            let old = d.language.clone();
                            self.lsp.close(&p, &old);
                        }
                    }
                    self.docs.get_mut(&id).unwrap().set_language(&l);
                    self.apply_editor_options(id);
                }
            }
            "workbench.action.editor.changeEOL" => {
                let items = vec![
                    PickItem { label: "LF".into(), detail: String::new(), action: Action::Run("ferrite.setEol".into(), Some(Value::String("LF".into()))) },
                    PickItem { label: "CRLF".into(), detail: String::new(), action: Action::Run("ferrite.setEol".into(), Some(Value::String("CRLF".into()))) },
                ];
                self.open_picker("Select End of Line Sequence", items);
            }
            "ferrite.setEol" => {
                let crlf = args.as_ref().and_then(|v| v.as_str()) == Some("CRLF");
                self.with_doc(|d| {
                    d.ed.model.eol = if crlf { ferrite_text::Eol::CrLf } else { ferrite_text::Eol::Lf };
                    d.ed.model.version += 1;
                });
            }
            "editor.action.indentationToggle" => self.with_doc(|d| d.ed.options.insert_spaces = !d.ed.options.insert_spaces),
            "editor.action.toggleMinimap" => {
                let v = self.settings.bool("editor.minimap.enabled", true);
                let _ = self.settings.set_user("editor.minimap.enabled", Value::Bool(!v));
            }
            "editor.action.toggleWordWrap" => self.status("Word wrap is not implemented yet in this version"),
            "undo" => self.with_doc(|d| d.ed.undo()),
            "redo" => self.with_doc(|d| d.ed.redo()),
            "actions.find" | "editor.action.startFindReplaceAction" => {
                self.find.visible = true;
                self.find.replace_visible = cmd != "actions.find";
                self.find.focus_request = true;
                if let Some(d) = self.active_doc() {
                    let s = d.ed.primary();
                    let q = if !s.is_empty() && s.anchor.line == s.head.line { Some(d.ed.model.text_in(s.start(), s.end())) } else { d.ed.word_at_cursor().map(|w| w.2) };
                    if let Some(q) = q {
                        self.find.opts.query = q;
                    }
                }
            }
            "editor.action.nextMatchFindAction" | "editor.action.previousMatchFindAction" => {
                if let Some(id) = self.active_doc_id() {
                    if !self.find.visible {
                        self.run_command(ctx, "actions.find", None);
                    }
                    self.find_step(id, cmd == "editor.action.nextMatchFindAction");
                }
            }
            "closeFindWidget" => {
                self.find.visible = false;
                self.editor_focus_request = true;
            }
            "editor.action.selectAll" => self.with_doc(|d| d.ed.select_all()),
            "expandLineSelection" => self.with_doc(|d| d.ed.expand_line_selection()),
            "editor.action.addSelectionToNextFindMatch" => self.with_doc(|d| d.ed.add_next_occurrence()),
            "editor.action.insertCursorAbove" => self.with_doc(|d| d.ed.add_cursor_vertical(false)),
            "editor.action.insertCursorBelow" => self.with_doc(|d| d.ed.add_cursor_vertical(true)),
            "editor.action.moveLinesUpAction" => self.with_doc(|d| d.ed.move_lines(false)),
            "editor.action.moveLinesDownAction" => self.with_doc(|d| d.ed.move_lines(true)),
            "editor.action.copyLinesUpAction" => self.with_doc(|d| d.ed.copy_lines(false)),
            "editor.action.copyLinesDownAction" => self.with_doc(|d| d.ed.copy_lines(true)),
            "editor.action.deleteLines" => self.with_doc(|d| d.ed.delete_lines()),
            "editor.action.commentLine" => self.with_doc(|d| d.ed.toggle_line_comment()),
            "editor.action.indentLines" => self.with_doc(|d| d.ed.indent_lines(true)),
            "editor.action.outdentLines" | "outdent" => self.with_doc(|d| d.ed.indent_lines(false)),
            "editor.action.trimTrailingWhitespace" => self.with_doc(|d| d.ed.trim_trailing_whitespace()),
            "editor.action.triggerSuggest" => {
                if let Some(id) = self.active_doc_id() {
                    self.request_completion(id);
                }
            }
            "editor.action.showHover" => {
                if let (Some(id), Some(sp)) = (self.active_doc_id(), self.cursor_screen) {
                    let p = self.docs[&id].ed.primary().head;
                    self.hover = Some(super::editor_view::Hover { doc: id, text: String::new(), at: sp, pos: p });
                    self.request_hover(id, p);
                }
            }
            "editor.action.revealDefinition" => self.lsp_request("definition", None),
            "editor.action.goToReferences" => self.lsp_request("references", None),
            "editor.action.formatDocument" => self.lsp_request("format", None),
            "editor.action.rename" => {
                if let Some(w) = self.active_doc().and_then(|d| d.ed.word_at_cursor()) {
                    self.dialog = Some(super::Dialog::Input { title: format!("Rename '{}' to", w.2), value: w.2, action: "lspRename".into(), target: PathBuf::new() });
                }
            }
            "editor.action.marker.next" | "editor.action.marker.prev" => {
                let fwd = cmd.ends_with("next");
                if let Some(d) = self.active_doc() {
                    let cur = d.ed.primary().head;
                    let mut ds: Vec<Position> = d.diagnostics.iter().map(|g| Position::new(g.range.start.0, g.range.start.1)).collect();
                    ds.sort();
                    let target = if fwd { ds.iter().find(|p| **p > cur).or(ds.first()) } else { ds.iter().rev().find(|p| **p < cur).or(ds.last()) };
                    if let Some(p) = target.copied() {
                        d.goto(p);
                    }
                }
            }
            "workbench.action.terminal.new" => {
                let cwd = arg_path(&args, "cwd");
                self.new_terminal(cwd);
            }
            "workbench.action.terminal.toggleTerminal" => {
                if self.panel_visible && self.panel_view == PanelView::Terminal {
                    self.panel_visible = false;
                    self.editor_focus_request = true;
                    self.focus = Focus::Editor;
                } else {
                    self.panel_visible = true;
                    self.panel_view = PanelView::Terminal;
                    self.focus = Focus::Terminal;
                    self.terminal_focus_request = true;
                }
            }
            "workbench.action.terminal.kill" => {
                if self.active_terminal < self.terminals.len() {
                    self.terminals.remove(self.active_terminal);
                    self.active_terminal = self.active_terminal.saturating_sub(1);
                    if self.terminals.is_empty() {
                        self.panel_visible = false;
                    }
                }
            }
            "workbench.action.tasks.runTask" | "workbench.action.tasks.build" => self.run_task(cmd.ends_with("build")),
            "ferrite.runCommandLine" => {
                if let Some(Value::String(c)) = args {
                    self.run_in_terminal(&c, None);
                }
            }
            "workbench.action.debug.start" => self.start_debugging(None),
            "workbench.action.debug.run" => {
                let line = self.run_command_line();
                match line {
                    Some(l) => self.run_in_terminal(&l, None),
                    None => self.status("Don't know how to run this file; add a task in .vscode/tasks.json"),
                }
            }
            "workbench.action.debug.stop" => {
                if let Some(c) = self.debug.client.as_mut() {
                    c.disconnect();
                }
                self.debug.frames.clear();
            }
            "workbench.action.debug.continue" => {
                if let Some(c) = self.debug.client.as_mut() {
                    c.continue_();
                }
            }
            "workbench.action.debug.pause" => {
                if let Some(c) = self.debug.client.as_mut() {
                    c.pause();
                }
            }
            "workbench.action.debug.stepOver" => {
                if let Some(c) = self.debug.client.as_mut() {
                    c.next();
                }
            }
            "workbench.action.debug.stepInto" => {
                if let Some(c) = self.debug.client.as_mut() {
                    c.step_in();
                }
            }
            "workbench.action.debug.stepOut" => {
                if let Some(c) = self.debug.client.as_mut() {
                    c.step_out();
                }
            }
            "editor.debug.action.toggleBreakpoint" => {
                let (doc, line) = match &args {
                    Some(a) => (a["doc"].as_u64(), a["line"].as_u64().map(|l| l as usize)),
                    None => (self.active_doc_id(), self.active_doc().map(|d| d.ed.primary().head.line)),
                };
                if let (Some(id), Some(line)) = (doc, line) {
                    match self.docs.get(&id).and_then(|d| d.path.clone()) {
                        Some(p) => self.toggle_breakpoint(&p, line),
                        None => self.status("Save the file to set breakpoints"),
                    }
                }
            }
            "debug.addConfiguration" => {
                if let Some(f) = self.folder.clone() {
                    let p = f.join(".vscode").join("launch.json");
                    if !p.exists() {
                        let _ = std::fs::create_dir_all(p.parent().unwrap());
                        let _ = std::fs::write(&p, super::debug::LAUNCH_TEMPLATE);
                    }
                    self.debug.load_launch(&f);
                    self.open_path(&p, None, false);
                }
            }
            c if c.starts_with("git.") => self.git_command(c, args),
            "explorer.newFile" | "explorer.newFolder" => {
                let target = self.explorer_selected.clone().map(|p| if p.is_dir() { p } else { p.parent().unwrap().to_path_buf() }).or(self.folder.clone());
                if let Some(t) = target {
                    let file = cmd.ends_with("File");
                    self.dialog = Some(super::Dialog::Input { title: if file { "New File".into() } else { "New Folder".into() }, value: String::new(), action: if file { "newFile".into() } else { "newFolder".into() }, target: t });
                }
            }
            "workbench.action.quit" => {
                self.save_session();
                ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
            }
            "notifications.toggleList" => {
                let n: Vec<String> = self.notifications.iter().rev().take(20).map(|n| n.text.clone()).collect();
                let items = n.into_iter().map(|t| PickItem { label: t, detail: String::new(), action: Action::Run("noop".into(), None) }).collect();
                self.open_picker("Notifications", items);
            }
            other => self.status(&format!("command '{other}' not found")),
        }
    }

    fn run_command_line(&self) -> Option<String> {
        let d = self.active_doc_id().and_then(|id| self.docs.get(&id))?;
        let p = d.path.as_ref()?.to_string_lossy().into_owned();
        Some(match d.language.as_str() {
            "rust" => "cargo run".into(),
            "python" => format!("python \"{p}\""),
            "javascript" => format!("node \"{p}\""),
            "typescript" => format!("npx tsx \"{p}\""),
            "go" => format!("go run \"{p}\""),
            "shellscript" => format!("bash \"{p}\""),
            "powershell" => format!("& \"{p}\""),
            _ => return None,
        })
    }

    /// Tasks from `.vscode/tasks.json` (`label`, `command`, `args`, `group`), plus detected
    /// ones (cargo, npm scripts) like VS Code's task providers.
    fn run_task(&mut self, build: bool) {
        let Some(f) = self.folder.clone() else { return };
        let mut tasks: Vec<(String, String, bool)> = Vec::new();
        if let Ok(t) = std::fs::read_to_string(f.join(".vscode").join("tasks.json")) {
            if let Ok(v) = ferrite_config::jsonc::parse(&t) {
                for t in v["tasks"].as_array().into_iter().flatten() {
                    let mut c = t["command"].as_str().unwrap_or("").to_string();
                    for a in t["args"].as_array().into_iter().flatten() {
                        c.push(' ');
                        c.push_str(a.as_str().unwrap_or(""));
                    }
                    let is_build = t["group"] == "build" || t["group"]["kind"] == "build";
                    tasks.push((t["label"].as_str().unwrap_or(&c).to_string(), c, is_build));
                }
            }
        }
        if f.join("Cargo.toml").exists() {
            tasks.push(("cargo: build".into(), "cargo build".into(), true));
            tasks.push(("cargo: test".into(), "cargo test".into(), false));
            tasks.push(("cargo: run".into(), "cargo run".into(), false));
        }
        if let Ok(t) = std::fs::read_to_string(f.join("package.json")) {
            if let Ok(v) = serde_json::from_str::<Value>(&t) {
                for (k, _) in v["scripts"].as_object().into_iter().flatten() {
                    tasks.push((format!("npm: {k}"), format!("npm run {k}"), k == "build"));
                }
            }
        }
        let list: Vec<_> = tasks.into_iter().filter(|t| !build || t.2).collect();
        if list.is_empty() {
            self.status("No tasks found. Add .vscode/tasks.json to configure tasks.");
            return;
        }
        let items = list.into_iter().map(|(l, c, _)| PickItem { label: l, detail: c.clone(), action: Action::Run("ferrite.runCommandLine".into(), Some(Value::String(c))) }).collect();
        self.open_picker(if build { "Select the build task to run" } else { "Select the task to run" }, items);
    }

    fn git_command(&mut self, cmd: &str, args: Option<Value>) {
        let path = arg_path(&args, "path");
        match cmd {
            "git.init" => {
                if let Some(f) = self.folder.clone() {
                    let git = ferrite_rpc::which("git").unwrap_or_else(|| "git".into());
                    let mut c = std::process::Command::new(git);
                    c.arg("init").current_dir(&f);
                    ferrite_rpc::no_console_window(&mut c);
                    let _ = c.output();
                    self.scm.open(&f, &self.settings);
                }
            }
            "git.refresh" => self.scm.request_refresh(),
            "git.commit" => {
                let msg = self.scm.message.trim().to_string();
                if msg.is_empty() {
                    self.notify(Severity::Warning, "Please provide a commit message.");
                    self.view = View::Scm;
                    self.sidebar_visible = true;
                    return;
                }
                let all = self.scm.status.staged.is_empty();
                self.scm.message.clear();
                self.scm.run_op("commit", move |r| r.commit(&msg, all));
            }
            "git.stage" => {
                if let Some(p) = path {
                    self.scm.run_op("add", move |r| r.stage(&[p]).map(|_| String::new()));
                }
            }
            "git.unstage" => {
                if let Some(p) = path {
                    self.scm.run_op("reset", move |r| r.unstage(&[p]).map(|_| String::new()));
                }
            }
            "git.stageAll" => {
                let ps: Vec<PathBuf> = self.scm.status.changes.iter().map(|c| c.path.clone()).collect();
                self.scm.run_op("add", move |r| r.stage(&ps).map(|_| String::new()));
            }
            "git.unstageAll" => {
                let ps: Vec<PathBuf> = self.scm.status.staged.iter().map(|c| c.path.clone()).collect();
                self.scm.run_op("reset", move |r| r.unstage(&ps).map(|_| String::new()));
            }
            "git.clean" => {
                if let Some(c) = path.and_then(|p| self.scm.status.changes.iter().find(|c| c.path == p).cloned()) {
                    self.scm.run_op("checkout", move |r| r.discard(&c).map(|_| String::new()));
                }
            }
            "git.pull" => self.scm.run_op("pull", |r| r.pull()),
            "git.push" => self.scm.run_op("push", |r| r.push()),
            "git.fetch" => self.scm.run_op("fetch", |r| r.fetch()),
            "git.sync" => self.scm.run_op("pull+push", |r| {
                let a = r.pull()?;
                let b = r.push()?;
                Ok(a + &b)
            }),
            "git.checkout" => {
                let mut items: Vec<PickItem> = self.scm.branches.iter().map(|b| PickItem { label: b.clone(), detail: String::new(), action: Action::Run("git.checkoutTo".into(), Some(Value::String(b.clone()))) }).collect();
                items.insert(0, PickItem { label: "+ Create new branch...".into(), detail: String::new(), action: Action::Run("git.branch".into(), None) });
                self.open_picker("Select a ref to checkout", items);
            }
            "git.checkoutTo" => {
                if let Some(Value::String(b)) = args {
                    self.scm.run_op("checkout", move |r| r.checkout(&b).map(|_| String::new()));
                }
            }
            "git.branch" => self.dialog = Some(super::Dialog::Input { title: "Branch name".into(), value: String::new(), action: "gitBranch".into(), target: PathBuf::new() }),
            "git.openChange" => {
                if let (Some(p), Some(repo)) = (path, self.scm.repo()) {
                    let diff = repo.diff(&p, args.as_ref().map(|a| a["staged"] == true).unwrap_or(false));
                    let id = self.new_doc(None, &diff, "UTF-8", "plaintext");
                    if let Some(d) = self.docs.get_mut(&id) {
                        d.untitled = format!("{} (Working Tree)", p.file_name().unwrap_or_default().to_string_lossy());
                        d.ed.model.mark_saved();
                    }
                    self.show_tab(Tab::Doc(id), false);
                }
            }
            _ => self.status(&format!("command '{cmd}' not found")),
        }
    }
}
