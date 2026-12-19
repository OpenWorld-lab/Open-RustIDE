//! Command registry and dispatch (VS Code `CommandsRegistry` + `MenuRegistry`). Every menu,
//! keybinding, palette entry and button runs a command id through `run_command`.

use super::document::LANGUAGES;
use super::quick_input::PickItem;
use super::{Action, Focus, Group, PanelView, Severity, Tab, View, Workbench};
use eframe::egui::Context;
use rustide_text::Position;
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
    ("workbench.action.showCommands", "Mostrar todos os comandos"),
    ("workbench.action.openSnippets", "Preferências: configurar snippets do usuário"),
    ("workbench.extensions.action.installVSIX", "Extensões: Instalar de um arquivo .vsix..."),
    ("workbench.action.quickOpen", "Ir para o arquivo..."),
    ("workbench.action.gotoLine", "Ir para a linha..."),
    ("workbench.action.gotoSymbol", "Ir para o símbolo..."),
    ("workbench.action.files.newUntitledFile", "Arquivo: novo arquivo de texto"),
    ("workbench.action.files.openFile", "Arquivo: abrir arquivo..."),
    ("workbench.action.files.openFolder", "Arquivo: abrir pasta..."),
    ("workbench.action.closeFolder", "Projeto: fechar pasta"),
    ("workbench.action.files.save", "Arquivo: salvar"),
    ("workbench.action.files.saveAs", "Arquivo: salvar como..."),
    ("workbench.action.files.saveAll", "Arquivo: salvar todos"),
    ("workbench.action.files.revert", "Arquivo: voltar à versão salva"),
    ("workbench.action.closeActiveEditor", "Exibir: fechar editor"),
    ("workbench.action.closeAllEditors", "Exibir: fechar todos os editores"),
    ("workbench.action.closeEditorsInGroup", "Exibir: fechar os editores do grupo"),
    ("workbench.action.reopenClosedEditor", "Exibir: reabrir editor fechado"),
    ("workbench.action.keepEditor", "Exibir: manter editor aberto"),
    ("workbench.action.nextEditor", "Exibir: próximo editor"),
    ("workbench.action.navigateBack", "Ir: voltar"),
    ("workbench.action.navigateForward", "Ir: avançar"),
    ("workbench.action.previousEditor", "Exibir: editor anterior"),
    ("workbench.action.splitEditor", "Exibir: dividir editor"),
    ("workbench.action.toggleSidebarVisibility", "Exibir: barra lateral"),
    ("workbench.action.togglePanel", "Exibir: painel"),
    ("workbench.view.explorer", "Exibir: explorador"),
    ("workbench.view.search", "Exibir: buscar"),
    ("workbench.view.scm", "Exibir: controle de versão"),
    ("workbench.view.debug", "Exibir: rodar e depurar"),
    ("workbench.view.extensions", "Exibir: extensões"),
    ("workbench.actions.view.problems", "Exibir: problemas"),
    ("workbench.action.output.toggleOutput", "Exibir: saída"),
    ("workbench.files.action.showActiveFileInExplorer", "Arquivo: mostrar no explorador"),
    ("workbench.action.zoomIn", "Exibir: aumentar zoom"),
    ("workbench.action.zoomOut", "Exibir: diminuir zoom"),
    ("workbench.action.zoomReset", "Exibir: zoom normal"),
    ("workbench.action.openSettings", "Preferências: configurações"),
    ("workbench.action.openSettingsJson", "Preferências: configurações do usuário (JSON)"),
    ("workbench.action.openWorkspaceSettingsFile", "Preferências: configurações do projeto (JSON)"),
    ("workbench.action.openGlobalKeybindings", "Preferências: atalhos de teclado"),
    ("workbench.action.openGlobalKeybindingsFile", "Preferências: atalhos de teclado (JSON)"),
    ("workbench.action.selectTheme", "Preferências: tema de cor"),
    ("workbench.action.openWelcome", "Ajuda: boas-vindas"),
    ("workbench.action.editor.changeLanguageMode", "Mudar a linguagem"),
    ("workbench.action.editor.changeEOL", "Mudar o fim de linha"),
    ("editor.action.indentationToggle", "Trocar indentação (espaços ou tabs)"),
    ("editor.action.toggleWordWrap", "Exibir: quebra de linha"),
    ("editor.action.toggleMinimap", "Exibir: minimapa"),
    ("undo", "Desfazer"),
    ("redo", "Refazer"),
    ("actions.find", "Localizar"),
    ("editor.action.startFindReplaceAction", "Substituir"),
    ("editor.action.nextMatchFindAction", "Localizar próximo"),
    ("editor.action.previousMatchFindAction", "Localizar anterior"),
    ("editor.action.selectAll", "Selecionar tudo"),
    ("expandLineSelection", "Expandir seleção da linha"),
    ("editor.action.addSelectionToNextFindMatch", "Adicionar seleção à próxima ocorrência"),
    ("editor.action.insertCursorAbove", "Adicionar cursor acima"),
    ("editor.action.insertCursorBelow", "Adicionar cursor abaixo"),
    ("editor.action.moveLinesUpAction", "Mover linha para cima"),
    ("editor.action.moveLinesDownAction", "Mover linha para baixo"),
    ("editor.action.copyLinesUpAction", "Copiar linha para cima"),
    ("editor.action.copyLinesDownAction", "Copiar linha para baixo"),
    ("editor.action.deleteLines", "Apagar linha"),
    ("editor.action.commentLine", "Comentar linha"),
    ("editor.action.indentLines", "Indentar linha"),
    ("editor.action.outdentLines", "Desindentar linha"),
    ("editor.action.trimTrailingWhitespace", "Remover espaços no fim das linhas"),
    ("editor.action.triggerSuggest", "Mostrar sugestões"),
    ("editor.action.showHover", "Mostrar informações"),
    ("editor.action.revealDefinition", "Ir para a definição"),
    ("editor.action.goToReferences", "Ir para as referências"),
    ("editor.action.rename", "Renomear símbolo"),
    ("editor.action.formatDocument", "Formatar documento"),
    ("editor.action.quickFix", "Ações de código e correções rápidas"),
    ("editor.action.triggerParameterHints", "Mostrar a assinatura da função"),
    ("editor.action.marker.next", "Ir para o próximo problema"),
    ("editor.action.marker.prev", "Ir para o problema anterior"),
    ("workbench.action.terminal.new", "Terminal: novo terminal"),
    ("workbench.action.terminal.toggleTerminal", "Exibir: terminal"),
    ("workbench.action.terminal.kill", "Terminal: fechar o terminal ativo"),
    ("workbench.action.terminal.clear", "Terminal: limpar"),
    ("workbench.action.tasks.runTask", "Tarefas: rodar tarefa"),
    ("workbench.action.tasks.build", "Tarefas: rodar build"),
    ("workbench.action.debug.start", "Depurar: iniciar"),
    ("workbench.action.debug.run", "Depurar: rodar sem depurar"),
    ("workbench.action.debug.stop", "Depurar: parar"),
    ("workbench.action.debug.continue", "Depurar: continuar"),
    ("workbench.action.debug.pause", "Depurar: pausar"),
    ("workbench.action.debug.stepOver", "Depurar: pular"),
    ("workbench.action.debug.stepInto", "Depurar: entrar"),
    ("workbench.action.debug.stepOut", "Depurar: sair"),
    ("editor.debug.action.toggleBreakpoint", "Depurar: ligar ou desligar breakpoint"),
    ("debug.addConfiguration", "Depurar: adicionar configuração..."),
    ("git.init", "Git: criar repositório"),
    ("git.refresh", "Git: atualizar"),
    ("git.commit", "Git: commit"),
    ("git.stageAll", "Git: preparar todas as alterações"),
    ("git.unstageAll", "Git: tirar todas da preparação"),
    ("git.pull", "Git: pull"),
    ("git.push", "Git: push"),
    ("git.fetch", "Git: fetch"),
    ("git.sync", "Git: sincronizar"),
    ("git.checkout", "Git: trocar de branch..."),
    ("git.branch", "Git: criar branch..."),
    ("git.openChange", "Git: ver alterações"),
    ("git.stash", "Git: guardar alterações (stash)..."),
    ("git.stashPop", "Git: recuperar stash e apagar..."),
    ("git.stashApply", "Git: aplicar stash..."),
    ("git.stashDrop", "Git: apagar stash..."),
    ("git.merge", "Git: mesclar branch (merge)..."),
    ("git.mergeAbort", "Git: cancelar merge"),
    ("git.blame.toggleEditorDecoration", "Git: mostrar ou esconder o blame da linha"),
    ("explorer.newFile", "Arquivo: novo arquivo..."),
    ("explorer.newFolder", "Arquivo: nova pasta..."),
    ("workbench.action.quit", "Arquivo: sair"),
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
        use rustide_files::ops::{apply, FileOp};
        if let Some(id) = action.strip_prefix("extInput:") {
            if let (Some(h), Ok(id)) = (&self.ext_host, serde_json::from_str::<Value>(id)) {
                h.reply(&id, Value::String(value.to_string()));
            }
            return;
        }
        if action == "lspRename" {
            self.do_rename(value);
            return;
        }
        if action == "gitStash" {
            let msg = value.to_string();
            self.scm.run_op("stash", move |r| r.stash_push(&msg));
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
            if let Err(e) = rustide_files::ops::validate_name(value) {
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
                        if let Ok((t, _)) = rustide_files::read_text(&p) {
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
                let groups: Vec<usize> =
                    if cmd == "workbench.action.closeAllEditors" { (0..self.groups.len()).rev().collect() } else { vec![self.active_group] };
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
                let (g, keep) = args
                    .as_ref()
                    .map(|a| (a["group"].as_u64().unwrap_or(0) as usize, a["keep"].as_u64().unwrap_or(0) as usize))
                    .unwrap_or((self.active_group, self.groups[self.active_group].active));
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
            "workbench.action.navigateBack" => self.navigate(false),
            "workbench.action.navigateForward" => self.navigate(true),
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
                let f = rustide_config::paths::user_keybindings_file();
                if !f.exists() {
                    let _ = std::fs::create_dir_all(f.parent().unwrap());
                    let _ = std::fs::write(&f, "// Place your key bindings in this file to override the defaults\n[\n]\n");
                }
                self.open_path(&f, None, false);
            }
            "workbench.action.selectTheme" => {
                let items = self
                    .theme_labels()
                    .into_iter()
                    .map(|(l, _)| PickItem { label: l.clone(), detail: String::new(), action: Action::Run("rustide.setTheme".into(), Some(Value::String(l))) })
                    .collect();
                self.open_picker("Escolha o tema de cor", items);
            }
            "rustide.setTheme" => {
                if let Some(Value::String(t)) = args {
                    let _ = self.settings.set_user("workbench.colorTheme", Value::String(t));
                    self.pending_settings_apply = true;
                }
            }
            "workbench.action.openWelcome" => self.show_tab(Tab::Welcome, false),
            "workbench.action.editor.changeLanguageMode" => {
                let items = LANGUAGES
                    .iter()
                    .map(|l| PickItem {
                        label: super::document::language_name(l),
                        detail: format!("({l})"),
                        action: Action::Run("rustide.setLanguage".into(), Some(Value::String(l.to_string()))),
                    })
                    .collect();
                self.open_picker("Escolha a linguagem", items);
            }
            "rustide.setLanguage" => {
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
                    PickItem { label: "LF".into(), detail: String::new(), action: Action::Run("rustide.setEol".into(), Some(Value::String("LF".into()))) },
                    PickItem { label: "CRLF".into(), detail: String::new(), action: Action::Run("rustide.setEol".into(), Some(Value::String("CRLF".into()))) },
                ];
                self.open_picker("Escolha o fim de linha", items);
            }
            "rustide.setEol" => {
                let crlf = args.as_ref().and_then(|v| v.as_str()) == Some("CRLF");
                self.with_doc(|d| {
                    d.ed.model.eol = if crlf { rustide_text::Eol::CrLf } else { rustide_text::Eol::Lf };
                    d.ed.model.version += 1;
                });
            }
            "editor.action.indentationToggle" => self.with_doc(|d| d.ed.options.insert_spaces = !d.ed.options.insert_spaces),
            "editor.action.toggleMinimap" => {
                let v = self.settings.bool("editor.minimap.enabled", true);
                let _ = self.settings.set_user("editor.minimap.enabled", Value::Bool(!v));
            }
            "editor.action.toggleWordWrap" => self.status("A quebra de linha ainda não está disponível"),
            "undo" => self.with_doc(|d| d.ed.undo()),
            "redo" => self.with_doc(|d| d.ed.redo()),
            "actions.find" | "editor.action.startFindReplaceAction" => {
                self.find.visible = true;
                self.find.replace_visible = cmd != "actions.find";
                self.find.focus_request = true;
                if let Some(d) = self.active_doc() {
                    let s = d.ed.primary();
                    let q = if !s.is_empty() && s.anchor.line == s.head.line {
                        Some(d.ed.model.text_in(s.start(), s.end()))
                    } else {
                        d.ed.word_at_cursor().map(|w| w.2)
                    };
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
            "editor.action.quickFix" => self.request_code_actions(),
            "editor.action.triggerParameterHints" => {
                if let Some(id) = self.active_doc_id() {
                    self.request_signature(id);
                }
            }
            "editor.action.applyCodeAction" => {
                let i = args.as_ref().and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                if let Some(a) = self.code_actions.get(i).cloned() {
                    self.apply_code_action(a, false);
                }
            }
            "editor.action.rename" => self.start_rename(),
            "_rename.apply" => {
                let files = std::mem::take(&mut self.pending_rename);
                let n = self.apply_workspace_edit(files);
                self.status(&format!("{n} alterações aplicadas"));
            }
            "_lightbulb.open" => {
                if let Some(b) = self.lightbulb.take() {
                    self.show_code_actions(b.actions);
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
            "rustide.runCommandLine" => {
                if let Some(Value::String(c)) = args {
                    self.run_in_terminal(&c, None);
                }
            }
            "workbench.action.debug.start" => self.start_debugging(None),
            "workbench.action.debug.run" => {
                let line = self.run_command_line();
                match line {
                    Some(l) => self.run_in_terminal(&l, None),
                    None => self.status("Não sei como rodar este arquivo. Adicione uma tarefa em .vscode/tasks.json."),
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
                        None => self.status("Salve o arquivo para marcar breakpoints"),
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
                    self.dialog = Some(super::Dialog::Input {
                        title: if file { "Novo arquivo".into() } else { "Nova pasta".into() },
                        value: String::new(),
                        action: if file { "newFile".into() } else { "newFolder".into() },
                        target: t,
                    });
                }
            }
            "workbench.action.quit" => {
                self.save_session();
                ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
            }
            "notifications.toggleList" => {
                let n: Vec<String> = self.notifications.iter().rev().take(20).map(|n| n.text.clone()).collect();
                let items = n.into_iter().map(|t| PickItem { label: t, detail: String::new(), action: Action::Run("noop".into(), None) }).collect();
                self.open_picker("Notificações", items);
            }
            "workbench.extensions.action.installVSIX" => self.install_vsix_dialog(),
            "workbench.action.openSnippets" => self.open_user_snippets(),
            "_extensions.uninstall" => {
                if let Some(id) = args.as_ref().and_then(|a| a.as_str()).map(String::from) {
                    self.uninstall_extension(&id);
                }
            }
            "_extHost.reply" => {
                if let (Some(h), Some(a)) = (&self.ext_host, &args) {
                    h.reply(&a["id"], a["value"].clone());
                }
            }
            other if self.is_ext_command(other) => {
                if let Some(h) = self.ext_host.as_mut() {
                    h.execute(other, args);
                }
            }
            other => self.status(&format!("O comando '{other}' não existe")),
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
            if let Ok(v) = rustide_config::jsonc::parse(&t) {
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
            self.status("Nenhuma tarefa. Crie .vscode/tasks.json para configurar tarefas.");
            return;
        }
        let items = list
            .into_iter()
            .map(|(l, c, _)| PickItem { label: l, detail: c.clone(), action: Action::Run("rustide.runCommandLine".into(), Some(Value::String(c))) })
            .collect();
        self.open_picker(if build { "Escolha a tarefa de build" } else { "Escolha a tarefa" }, items);
    }

    fn git_command(&mut self, cmd: &str, args: Option<Value>) {
        let path = arg_path(&args, "path");
        match cmd {
            "git.init" => {
                if let Some(f) = self.folder.clone() {
                    let git = rustide_rpc::which("git").unwrap_or_else(|| "git".into());
                    let mut c = std::process::Command::new(git);
                    c.arg("init").current_dir(&f);
                    rustide_rpc::no_console_window(&mut c);
                    let _ = c.output();
                    self.scm.open(&f, &self.settings);
                }
            }
            "git.refresh" => self.scm.request_refresh(),
            "git.commit" => {
                let msg = self.scm.message.trim().to_string();
                if msg.is_empty() {
                    self.notify(Severity::Warning, "Escreva a mensagem do commit.");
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
                let mut items: Vec<PickItem> = self
                    .scm
                    .branches
                    .iter()
                    .map(|b| PickItem { label: b.clone(), detail: String::new(), action: Action::Run("git.checkoutTo".into(), Some(Value::String(b.clone()))) })
                    .collect();
                items.insert(0, PickItem { label: "+ Create new branch...".into(), detail: String::new(), action: Action::Run("git.branch".into(), None) });
                self.open_picker("Escolha o branch ou tag", items);
            }
            "git.checkoutTo" => {
                if let Some(Value::String(b)) = args {
                    self.scm.run_op("checkout", move |r| r.checkout(&b).map(|_| String::new()));
                }
            }
            "git.stash" => {
                self.dialog = Some(super::Dialog::Input {
                    title: "Mensagem do stash (opcional)".into(),
                    value: String::new(),
                    action: "gitStash".into(),
                    target: PathBuf::new(),
                })
            }
            "git.stashPop" | "git.stashApply" | "git.stashDrop" => {
                let op = &cmd["git.stash".len()..].to_lowercase();
                let list = self.scm.repo().map(|r| r.stash_list()).unwrap_or_default();
                if list.is_empty() {
                    self.notify(Severity::Info, "Não há nenhum stash.");
                    return;
                }
                let items = list
                    .into_iter()
                    .map(|(i, m)| PickItem {
                        label: m,
                        detail: format!("stash@{{{i}}}"),
                        action: Action::Run("git.stashOp".into(), Some(serde_json::json!({ "op": op, "index": i }))),
                    })
                    .collect();
                let title = match op.as_str() {
                    "pop" => "Escolha o stash para recuperar e apagar",
                    "apply" => "Escolha o stash para aplicar",
                    _ => "Escolha o stash para apagar",
                };
                self.open_picker(title, items);
            }
            "git.stashOp" => {
                if let Some(a) = args {
                    let op = a["op"].as_str().unwrap_or("").to_string();
                    let i = a["index"].as_u64().unwrap_or(0) as usize;
                    self.scm.run_op("stash", move |r| r.stash(&op, i));
                }
            }
            "git.merge" => {
                let current = self.scm.status.branch.clone();
                let items = self
                    .scm
                    .branches
                    .iter()
                    .filter(|b| **b != current)
                    .map(|b| PickItem {
                        label: b.clone(),
                        detail: format!("em {current}"),
                        action: Action::Run("git.mergeFrom".into(), Some(Value::String(b.clone()))),
                    })
                    .collect();
                self.open_picker("Escolha o branch para mesclar", items);
            }
            "git.mergeFrom" => {
                if let Some(Value::String(b)) = args {
                    self.scm.run_op("merge", move |r| r.merge(&b));
                }
            }
            "git.mergeAbort" => self.scm.run_op("merge --abort", |r| r.merge_abort()),
            "git.blame.toggleEditorDecoration" => {
                let on = self.settings.bool("git.blame.editorDecoration.enabled", true);
                let _ = self.settings.set_user("git.blame.editorDecoration.enabled", Value::Bool(!on));
                self.status(if on { "Blame da linha escondido" } else { "Blame da linha visível" });
            }
            "git.branch" => {
                self.dialog =
                    Some(super::Dialog::Input { title: "Nome do branch".into(), value: String::new(), action: "gitBranch".into(), target: PathBuf::new() })
            }
            "git.openChange" => {
                if let (Some(p), Some(repo)) = (path, self.scm.repo()) {
                    // Staged: HEAD against the index. Otherwise the index (or HEAD) against the file.
                    let staged = args.as_ref().map(|a| a["staged"] == true).unwrap_or(false);
                    let head = repo.show_head(&p).unwrap_or_default();
                    let (old, new, left, right) = if staged {
                        (head, repo.show_index(&p).unwrap_or_default(), "HEAD", "Preparado")
                    } else {
                        let base = repo.show_index(&p).unwrap_or(head);
                        (base, std::fs::read_to_string(&p).unwrap_or_default(), "Preparado / HEAD", "Arquivo atual")
                    };
                    let lang = self.language_for(&p);
                    // One diff tab per file: reopening refreshes it.
                    let id = match self.diffs.iter().find(|(_, d)| d.path == p).map(|(k, _)| *k) {
                        Some(k) => k,
                        None => {
                            self.next_doc += 1;
                            self.next_doc - 1
                        }
                    };
                    self.diffs.insert(id, super::diff_view::DiffTab::new(p.clone(), &lang, &old, &new, left, right));
                    self.show_tab(Tab::Diff(id), false);
                }
            }
            _ => self.status(&format!("O comando '{cmd}' não existe")),
        }
    }
}
