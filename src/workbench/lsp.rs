//! Language server management: one client per language id, started on demand from the
//! `lsp.servers` setting, documents synced as they open, change, save and close.

use super::{Action, Severity, Workbench};
use rustide_lsp::{LspClient, LspEvent};
use rustide_text::Position;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Default)]
pub struct LspManager {
    pub clients: HashMap<String, LspClient>,
    failed: HashSet<String>,
    root: Option<PathBuf>,
    pub progress: String,
    pub ready: HashSet<String>,
}

/// typescriptreact uses the typescript server, etc.
pub fn server_key(lang: &str) -> &str {
    match lang {
        "typescriptreact" => "typescript",
        "javascriptreact" => "javascript",
        "jsonc" => "json",
        other => other,
    }
}

impl LspManager {
    pub fn set_root(&mut self, root: &Path) {
        if self.root.as_deref() != Some(root) {
            self.shutdown_all();
            self.clients.clear();
            self.failed.clear();
            self.root = Some(root.to_path_buf());
        }
    }

    pub fn shutdown_all(&mut self) {
        for c in self.clients.values_mut() {
            c.shutdown();
        }
    }

    pub fn close(&mut self, p: &Path, lang: &str) {
        if let Some(c) = self.clients.get_mut(server_key(lang)) {
            c.did_close(p);
        }
    }

    pub fn saved(&mut self, p: &Path, lang: &str) {
        if let Some(c) = self.clients.get_mut(server_key(lang)) {
            c.did_save(p);
        }
    }

    pub fn client(&mut self, lang: &str) -> Option<&mut LspClient> {
        self.clients.get_mut(server_key(lang)).filter(|c| c.alive)
    }

    pub fn status_for(&self, lang: &str) -> Option<String> {
        let k = server_key(lang);
        if let Some(c) = self.clients.get(k) {
            return Some(if !c.alive {
                format!("{} (parado)", c.server_name)
            } else if self.ready.contains(k) {
                c.server_name.clone()
            } else {
                format!("{} (starting)", c.server_name)
            });
        }
        None
    }
}

impl Workbench {
    fn ensure_client(&mut self, lang: &str) -> bool {
        let key = server_key(lang).to_string();
        if self.lsp.clients.contains_key(&key) {
            return true;
        }
        if self.lsp.failed.contains(&key) || !self.settings.bool("lsp.enabled", true) {
            return false;
        }
        let Some(root) = self.lsp.root.clone() else { return false };
        let servers = self.settings.get("lsp.servers");
        let Some(cmd) = servers.get(&key).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>()) else {
            self.lsp.failed.insert(key);
            return false;
        };
        if cmd.is_empty() || rustide_rpc::which(&cmd[0]).is_none() && !Path::new(&cmd[0]).exists() {
            self.lsp.failed.insert(key.clone());
            self.log(
                "Servidores de linguagem",
                &format!(
                    "Sem servidor de linguagem para '{key}': '{}' não está no PATH (indique em \"lsp.servers\").",
                    cmd.first().cloned().unwrap_or_default()
                ),
            );
            return false;
        }
        match LspClient::start(&key, &cmd, &root) {
            Ok(c) => {
                self.log("Servidores de linguagem", &format!("Iniciando {} para {key}", cmd.join(" ")));
                self.lsp.clients.insert(key, c);
                true
            }
            Err(e) => {
                self.lsp.failed.insert(key.clone());
                self.notify(Severity::Warning, &format!("Não deu para iniciar o servidor de linguagem de {key}: {e}"));
                false
            }
        }
    }

    /// Syncs open documents and turns server events into UI state; called every frame.
    pub fn lsp_tick(&mut self) {
        // Open and change notifications (debounced 150 ms after typing).
        let ids: Vec<u64> = self.docs.keys().copied().collect();
        for id in ids {
            let (path, lang, version, settled) = {
                let d = &self.docs[&id];
                let Some(p) = d.path.clone() else { continue };
                (p, d.language.clone(), d.version(), d.last_edit.map(|t| t.elapsed() > Duration::from_millis(150)).unwrap_or(true))
            };
            if lang == "plaintext" || self.lsp.root.is_none() || !path.starts_with(self.lsp.root.as_ref().unwrap()) {
                continue;
            }
            if !self.ensure_client(&lang) {
                continue;
            }
            let sent = self.docs[&id].lsp_version;
            let c = self.lsp.clients.get_mut(server_key(&lang)).unwrap();
            if !c.is_open(&path) {
                let text = self.docs[&id].ed.model.text();
                c.did_open(&path, &lang, &text);
                self.docs.get_mut(&id).unwrap().lsp_version = version;
            } else if sent != version && settled {
                let text = self.docs[&id].ed.model.text();
                c.did_change(&path, &text);
                self.docs.get_mut(&id).unwrap().lsp_version = version;
            }
        }
        if let Some(id) = self.active_doc_id() {
            self.lsp_live_requests(id);
        }
        let mut events = Vec::new();
        for c in self.lsp.clients.values_mut() {
            for e in c.poll() {
                events.push((c.language.clone(), e));
            }
        }
        for (lang, e) in events {
            self.on_lsp_event(&lang, e);
        }
    }

    /// Stores one source's diagnostics for a file (a language server, an extension) and shows
    /// all sources together in the editor and in Problems.
    pub fn set_diagnostics(&mut self, path: &Path, source: &str, list: Vec<rustide_lsp::Diagnostic>) {
        let key = std::fs::canonicalize(path).map(|p| rustide_git::strip_unc(&p)).unwrap_or_else(|_| path.to_path_buf());
        let by_source = self.diag_sources.entry(key.clone()).or_default();
        if list.is_empty() {
            by_source.remove(source);
        } else {
            by_source.insert(source.to_string(), list);
        }
        let all: Vec<rustide_lsp::Diagnostic> = by_source.values().flatten().cloned().collect();
        if by_source.is_empty() {
            self.diag_sources.remove(&key);
        }
        if let Some(id) = self.find_doc_by_path(&key) {
            self.docs.get_mut(&id).unwrap().diagnostics = all.clone();
        }
        if all.is_empty() {
            self.problems.remove(&key);
        } else {
            self.problems.insert(key, all);
        }
    }

    pub(super) fn on_lsp_event(&mut self, lang: &str, e: LspEvent) {
        match e {
            LspEvent::Ready { server } => {
                self.lsp.ready.insert(lang.to_string());
                self.log("Servidores de linguagem", &format!("{server} is ready ({lang})"));
            }
            LspEvent::Diagnostics { path, diagnostics } => self.set_diagnostics(&path, &format!("lsp:{lang}"), diagnostics),
            LspEvent::Hover { text, .. } => {
                if let Some(h) = &mut self.hover {
                    if !text.trim().is_empty() {
                        if h.text.is_empty() {
                            h.text = text;
                        } else {
                            h.text = format!("{}\n---\n{}", h.text, text);
                        }
                    }
                }
            }
            LspEvent::Completion { path, items } => {
                let Some(id) = self.find_doc_by_path(&path).or(self.active_doc_id()) else { return };
                // Items extensions already gave for this request join the server's, and snippets.
                let mut items = items;
                let lang = self.docs.get(&id).map(|d| d.language.clone()).unwrap_or_default();
                items.extend(self.snippet_items(&lang));
                if let Some((doc, ext)) = self.ext_host.as_ref().and_then(|h| h.completion.clone()) {
                    if doc == id {
                        items.extend(ext);
                    }
                }
                if items.is_empty() {
                    self.completion = None;
                    return;
                }
                let anchor = self.word_prefix_start(id);
                let screen = self.cursor_screen.unwrap_or_default();
                self.completion = Some(super::editor_view::Completion { doc: id, items, selected: 0, anchor, screen });
            }
            LspEvent::Definition(locs) | LspEvent::References(locs) => {
                if locs.len() == 1 {
                    let l = &locs[0];
                    let pos = self.lsp_to_pos(&l.path, l.range.start);
                    self.actions.push(Action::Open { path: l.path.clone(), pos: Some(pos), preview: false });
                } else if locs.is_empty() {
                    self.status("Nada encontrado");
                } else {
                    let items = locs
                        .iter()
                        .map(|l| {
                            let rel = self
                                .folder
                                .as_ref()
                                .and_then(|f| l.path.strip_prefix(f).ok())
                                .map(|p| p.to_string_lossy().into_owned())
                                .unwrap_or(l.path.to_string_lossy().into_owned());
                            super::quick_input::PickItem {
                                label: format!("{}:{}", rel, l.range.start.0 + 1),
                                detail: String::new(),
                                action: Action::Open { path: l.path.clone(), pos: Some(Position::new(l.range.start.0, l.range.start.1)), preview: false },
                            }
                        })
                        .collect();
                    self.open_picker(&format!("{} locations", locs.len()), items);
                }
            }
            LspEvent::Edits { path, edits } => {
                if let Some(id) = self.find_doc_by_path(&path) {
                    self.apply_lsp_edits(id, &edits);
                }
            }
            LspEvent::WorkspaceEdit(files) => {
                let n = self.apply_workspace_edit(files);
                self.status(&format!("{n} alterações aplicadas"));
            }
            LspEvent::CodeActions { mut actions, .. } => {
                if actions.is_empty() {
                    self.status("Nenhuma ação de código aqui");
                    return;
                }
                actions.sort_by_key(|a| !a.preferred);
                let items = actions
                    .iter()
                    .enumerate()
                    .map(|(i, a)| super::quick_input::PickItem {
                        label: if a.preferred { format!("★ {}", a.title) } else { a.title.clone() },
                        detail: action_kind_label(&a.kind).into(),
                        action: Action::Run("editor.action.applyCodeAction".into(), Some(json!(i))),
                    })
                    .collect();
                self.code_actions = actions;
                self.open_picker("Ações de código", items);
            }
            LspEvent::ResolvedAction(a) => self.apply_code_action(a, true),
            LspEvent::SignatureHelp(s) => {
                let at = self.active_doc_id().and_then(|id| self.docs.get(&id).map(|d| (id, d.ed.primary().head.line)));
                self.signature = match (s, at) {
                    (Some(s), Some((id, line))) if !s.label.is_empty() => Some((id, line, s)),
                    _ => None,
                };
            }
            LspEvent::InlayHints { path, hints } => {
                let Some(id) = self.find_doc_by_path(&path) else { return };
                let d = self.docs.get_mut(&id).unwrap();
                let n = d.ed.model.line_count();
                d.inlay = hints
                    .into_iter()
                    .filter(|h| h.line < n)
                    .map(|h| {
                        let text = d.ed.model.line(h.line);
                        let col = rustide_rpc::utf16_to_char(&text, h.col16);
                        let mut label: String = h.label.trim().chars().take(40).collect();
                        if h.pad_left {
                            label.insert(0, ' ');
                        }
                        if h.pad_right {
                            label.push(' ');
                        }
                        (h.line, col, label)
                    })
                    .collect();
            }
            LspEvent::Highlights { path, ranges } => {
                let Some(id) = self.find_doc_by_path(&path) else { return };
                let conv: Vec<(Position, Position)> = ranges.iter().map(|r| (self.lsp_to_pos(&path, r.start), self.lsp_to_pos(&path, r.end))).collect();
                self.docs.get_mut(&id).unwrap().highlights.2 = conv;
            }
            LspEvent::Symbols { path, symbols } => {
                self.symbols_doc = self.find_doc_by_path(&path);
                self.symbols = symbols;
                if self.symbols_picker_pending {
                    self.symbols_picker_pending = false;
                    let items = self
                        .symbols
                        .iter()
                        .map(|s| super::quick_input::PickItem {
                            label: format!("{}{}", "  ".repeat(s.depth), s.name),
                            detail: symbol_kind(s.kind).into(),
                            action: Action::Open { path: path.clone(), pos: Some(Position::new(s.range.start.0, s.range.start.1)), preview: false },
                        })
                        .collect();
                    self.open_picker("Ir para o símbolo", items);
                }
            }
            LspEvent::Log(l) => self.log("Servidores de linguagem", &l),
            LspEvent::Progress(p) => {
                // Servers answer hints with nothing while indexing: ask again when work ends.
                if p.is_empty() {
                    for d in self.docs.values_mut() {
                        d.inlay_asked = u64::MAX;
                        d.highlights.0 = u64::MAX;
                    }
                }
                self.lsp.progress = p;
            }
            LspEvent::Exited(name) => {
                self.log("Servidores de linguagem", &format!("{name} parou"));
                let was_ready = self.lsp.ready.remove(lang);
                let hint =
                    if name.contains("rust-analyzer") && !was_ready { " Se ele não estiver instalado, rode: rustup component add rust-analyzer" } else { "" };
                self.notify(Severity::Warning, &format!("O servidor de linguagem {name} parou. Detalhes em Saída › Servidores de linguagem.{hint}"));
            }
        }
    }

    /// Inlay hints after typing settles, and highlights of the symbol under the cursor.
    fn lsp_live_requests(&mut self, id: u64) {
        let hints_on = self.settings.string("editor.inlayHints.enabled") != "off";
        let Some(d) = self.docs.get(&id) else { return };
        let Some(path) = d.path.clone() else { return };
        let lang = d.language.clone();
        let (ver, s) = (d.version(), d.ed.primary());
        if d.lsp_version != ver || !self.lsp.ready.contains(server_key(&lang)) {
            return;
        }
        let settled = d.last_edit.map(|t| t.elapsed() > Duration::from_millis(400)).unwrap_or(true);
        let want_hints = hints_on && settled && d.inlay_asked != ver;
        let want_hl = s.is_empty() && (d.highlights.0 != ver || d.highlights.1 != s.head);
        let last = d.ed.model.line_count().saturating_sub(1);
        let last_len16 = d.ed.model.line(last).encode_utf16().count();
        let col16 = rustide_rpc::char_to_utf16(&d.ed.model.line(s.head.line), s.head.col);
        let Some(c) = self.lsp.client(&lang) else { return };
        if want_hints && c.supports("inlayHintProvider") {
            c.inlay_hints(&path, 0, last, last_len16);
        }
        if want_hl && c.supports("documentHighlightProvider") {
            c.document_highlight(&path, s.head.line, col16);
        }
        let d = self.docs.get_mut(&id).unwrap();
        if !hints_on {
            d.inlay.clear();
        }
        if want_hints {
            d.inlay_asked = ver;
        }
        if want_hl {
            d.highlights = (ver, s.head, Vec::new());
        }
    }

    /// Applies edits across files, opening the ones not open yet. Returns the number of edits.
    pub fn apply_workspace_edit(&mut self, files: Vec<(PathBuf, Vec<rustide_lsp::TextEdit>)>) -> usize {
        let mut n = 0;
        for (p, edits) in files {
            if self.find_doc_by_path(&p).is_none() {
                self.open_path(&p, None, false);
            }
            if let Some(id) = self.find_doc_by_path(&p) {
                n += edits.len();
                self.apply_lsp_edits(id, &edits);
            }
        }
        n
    }

    /// Asks for quick fixes and refactorings at the selection (Ctrl+.).
    pub fn request_code_actions(&mut self) {
        let Some(id) = self.active_doc_id() else { return };
        self.flush_doc_to_lsp(id);
        let Some(d) = self.docs.get(&id) else { return };
        let Some(p) = d.path.clone() else { return };
        let s = d.ed.primary();
        let (a, b) = (s.start(), s.end());
        let c16 = |pos: Position| rustide_rpc::char_to_utf16(&d.ed.model.line(pos.line), pos.col);
        let (start, end) = ((a.line, c16(a)), (b.line, c16(b)));
        let diags: Vec<Value> = d.diagnostics.iter().filter(|x| x.range.start.0 <= b.line && x.range.end.0 >= a.line).map(|x| x.raw.clone()).collect();
        let lang = d.language.clone();
        match self.lsp.client(&lang) {
            Some(c) => c.code_actions(&p, start, end, Value::Array(diags)),
            None => self.status(&format!("Nenhum servidor de linguagem rodando para {lang}")),
        }
    }

    /// Applies a picked action: its edit, then its command; resolves it first if it came bare.
    pub fn apply_code_action(&mut self, a: rustide_lsp::CodeAction, resolved: bool) {
        let Some(lang) = self.active_doc().map(|d| d.language.clone()) else { return };
        if a.edit.is_empty() && a.command.is_none() {
            if !resolved {
                if let Some(c) = self.lsp.client(&lang) {
                    c.resolve_code_action(&a.raw);
                }
            }
            return;
        }
        if !a.edit.is_empty() {
            self.apply_workspace_edit(a.edit.clone());
        }
        if let Some(cmd) = &a.command {
            if let Some(c) = self.lsp.client(&lang) {
                c.execute_command(cmd);
            }
        }
    }

    /// Signature help after typing `(` or `,`.
    pub fn request_signature(&mut self, id: u64) {
        self.flush_doc_to_lsp(id);
        if let Some((p, lang, l, c)) = self.lsp_pos(id) {
            if let Some(cl) = self.lsp.client(&lang) {
                if cl.supports("signatureHelpProvider") {
                    cl.signature_help(&p, l, c);
                }
            }
        }
    }

    fn lsp_to_pos(&self, path: &Path, (line, c16): (usize, usize)) -> Position {
        let text = match self.find_doc_by_path(path) {
            Some(id) => self.docs[&id].ed.model.line(line),
            None => std::fs::read_to_string(path).ok().and_then(|t| t.lines().nth(line).map(String::from)).unwrap_or_default(),
        };
        Position::new(line, rustide_rpc::utf16_to_char(&text, c16))
    }

    pub fn apply_lsp_edits(&mut self, id: u64, edits: &[rustide_lsp::TextEdit]) {
        let Some(d) = self.docs.get_mut(&id) else { return };
        let conv = |d: &super::document::Document, (l, c16): (usize, usize)| {
            let line = d.ed.model.line(l);
            d.ed.model.offset_of(Position::new(l, rustide_rpc::utf16_to_char(&line, c16)))
        };
        let ranges: Vec<(usize, usize, String)> =
            edits.iter().map(|e| (conv(d, e.range.start), conv(d, e.range.end), e.new_text.replace("\r\n", "\n"))).collect();
        if !ranges.is_empty() {
            d.ed.replace_ranges(ranges);
            d.changed_from(0);
        }
    }

    fn lsp_pos(&self, id: u64) -> Option<(PathBuf, String, usize, usize)> {
        let d = self.docs.get(&id)?;
        let p = d.path.clone()?;
        let h = d.ed.primary().head;
        let line = d.ed.model.line(h.line);
        Some((p, d.language.clone(), h.line, rustide_rpc::char_to_utf16(&line, h.col)))
    }

    pub fn flush_doc_to_lsp(&mut self, id: u64) {
        let Some(d) = self.docs.get(&id) else { return };
        let (Some(p), lang, v) = (d.path.clone(), d.language.clone(), d.version()) else { return };
        if d.lsp_version == v {
            return;
        }
        let text = d.ed.model.text();
        if let Some(c) = self.lsp.client(&lang) {
            if c.is_open(&p) {
                c.did_change(&p, &text);
                self.docs.get_mut(&id).unwrap().lsp_version = v;
            }
        }
    }

    pub fn request_hover(&mut self, id: u64, pos: Position) {
        self.ext_request_hover(id, pos);
        self.flush_doc_to_lsp(id);
        let Some(d) = self.docs.get(&id) else { return };
        let (Some(p), lang) = (d.path.clone(), d.language.clone()) else { return };
        let line = d.ed.model.line(pos.line);
        let c16 = rustide_rpc::char_to_utf16(&line, pos.col);
        if let Some(c) = self.lsp.client(&lang) {
            c.hover(&p, pos.line, c16);
        }
    }

    pub fn request_completion(&mut self, id: u64) {
        self.ext_request_completion(id);
        self.flush_doc_to_lsp(id);
        if let Some((p, lang, l, c)) = self.lsp_pos(id) {
            if let Some(cl) = self.lsp.client(&lang) {
                cl.completion(&p, l, c);
                return;
            }
        }
        // Without a server: words of the document (VS Code's wordBasedSuggestions).
        let lang = self.docs.get(&id).map(|d| d.language.clone()).unwrap_or_default();
        let snippets = self.snippet_items(&lang);
        let Some(d) = self.docs.get(&id) else { return };
        let anchor = self.word_prefix_start(id);
        let mut words: Vec<String> = d.ed.model.text().split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| w.len() > 2).map(String::from).collect();
        words.sort();
        words.dedup();
        let prefix: String = d.ed.model.line(anchor.line).chars().skip(anchor.col).take(d.ed.primary().head.col - anchor.col).collect();
        let mut items: Vec<rustide_lsp::CompletionItem> = words
            .into_iter()
            .filter(|w| *w != prefix)
            .map(|w| rustide_lsp::CompletionItem {
                label: w.clone(),
                kind: 1,
                detail: String::new(),
                insert_text: w.clone(),
                range: None,
                sort_text: w.clone(),
                filter_text: w,
                snippet: false,
            })
            .collect();
        items.extend(snippets);
        if prefix.is_empty() || items.is_empty() {
            self.completion = None;
            return;
        }
        let screen = self.cursor_screen.unwrap_or_default();
        self.completion = Some(super::editor_view::Completion { doc: id, items, selected: 0, anchor, screen });
    }

    pub fn lsp_request(&mut self, what: &str, extra: Option<String>) {
        let Some(id) = self.active_doc_id() else { return };
        self.flush_doc_to_lsp(id);
        let Some((p, lang, l, c)) = self.lsp_pos(id) else { return };
        let (tab, spaces) = {
            let d = &self.docs[&id];
            (d.ed.options.tab_size, d.ed.options.insert_spaces)
        };
        let Some(cl) = self.lsp.client(&lang) else {
            // Without a server, extensions may still go to a definition or format the file.
            if matches!(what, "definition" | "format") && self.ext_provide(what, id, &lang, tab, spaces) {
                return;
            }
            self.status(&format!("Nenhum servidor de linguagem rodando para {lang}"));
            return;
        };
        match what {
            "definition" => cl.definition(&p, l, c),
            "references" => cl.references(&p, l, c),
            "format" => cl.formatting(&p, tab, spaces),
            "rename" => cl.rename(&p, l, c, &extra.unwrap_or_default()),
            "symbols" => cl.document_symbols(&p),
            _ => {}
        }
    }
}

fn action_kind_label(kind: &str) -> &'static str {
    if kind.starts_with("quickfix") {
        "Correção rápida"
    } else if kind.starts_with("refactor") {
        "Refatorar"
    } else if kind.starts_with("source") {
        "Código-fonte"
    } else {
        ""
    }
}

pub fn symbol_kind(k: u64) -> &'static str {
    match k {
        2 => "module",
        5 => "class",
        6 => "method",
        8 => "field",
        9 => "constructor",
        10 => "enum",
        11 => "interface",
        12 => "function",
        13 => "variable",
        14 => "constant",
        23 => "struct",
        _ => "symbol",
    }
}
