//! Language server management: one client per language id, started on demand from the
//! `lsp.servers` setting, documents synced as they open, change, save and close.

use super::{Action, Severity, Workbench};
use rustide_lsp::{LspClient, LspEvent};
use rustide_text::Position;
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
                format!("{} (stopped)", c.server_name)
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

    fn on_lsp_event(&mut self, lang: &str, e: LspEvent) {
        match e {
            LspEvent::Ready { server } => {
                self.lsp.ready.insert(lang.to_string());
                self.log("Servidores de linguagem", &format!("{server} is ready ({lang})"));
            }
            LspEvent::Diagnostics { path, diagnostics } => {
                let key = std::fs::canonicalize(&path).map(|p| rustide_git::strip_unc(&p)).unwrap_or(path);
                if let Some(id) = self.find_doc_by_path(&key) {
                    self.docs.get_mut(&id).unwrap().diagnostics = diagnostics.clone();
                }
                if diagnostics.is_empty() {
                    self.problems.remove(&key);
                } else {
                    self.problems.insert(key, diagnostics);
                }
            }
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
                self.status(&format!("Renomear fez {n} alterações"));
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
            LspEvent::Progress(p) => self.lsp.progress = p,
            LspEvent::Exited(name) => {
                self.log("Servidores de linguagem", &format!("{name} exited"));
                self.lsp.ready.remove(lang);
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
        self.flush_doc_to_lsp(id);
        if let Some((p, lang, l, c)) = self.lsp_pos(id) {
            if let Some(cl) = self.lsp.client(&lang) {
                cl.completion(&p, l, c);
                return;
            }
        }
        // Without a server: words of the document (VS Code's wordBasedSuggestions).
        let Some(d) = self.docs.get(&id) else { return };
        let anchor = self.word_prefix_start(id);
        let mut words: Vec<String> = d.ed.model.text().split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| w.len() > 2).map(String::from).collect();
        words.sort();
        words.dedup();
        let prefix: String = d.ed.model.line(anchor.line).chars().skip(anchor.col).take(d.ed.primary().head.col - anchor.col).collect();
        let items: Vec<rustide_lsp::CompletionItem> = words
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
            })
            .collect();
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
