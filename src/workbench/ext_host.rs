//! Extension host: runs extension code (`package.json` "main") in Node, in its own process,
//! with `extension-host/host.js` giving it the `vscode` API. The editor and the host talk over
//! stdin/stdout with the same framing as language servers.
//!
//! Only extensions installed in Open RustIDE's own folder run code by default
//! (`extensions.runCode`): the VS Code folder is scanned for themes and languages, not run.

use super::{Action, Severity, Workbench};
use rustide_rpc::{Incoming, Process};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const HOST_JS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/extension-host/host.js"));

#[derive(Clone, Debug, PartialEq)]
pub struct StatusItem {
    pub id: String,
    pub text: String,
    pub tooltip: String,
    pub command: Option<String>,
    pub right: bool,
}

pub struct ExtHost {
    proc: Process,
    next_id: i64,
    /// Our requests waiting for an answer: id -> command name.
    pending: HashMap<i64, String>,
    pub registered: HashSet<String>,
    pub status_items: Vec<StatusItem>,
    /// Documents the host knows: id -> (path, version sent, when it was sent).
    docs: HashMap<u64, (PathBuf, u64, Instant)>,
    /// Last active editor sent: (doc, anchor and cursor in UTF-16 columns).
    active: Option<(u64, [usize; 4])>,
    /// Completion items extensions gave for the last request: (doc, items).
    pub completion: Option<(u64, Vec<rustide_lsp::CompletionItem>)>,
    pub alive: bool,
    pub node: String,
}

impl ExtHost {
    fn send(&self, v: Value) {
        let _ = self.proc.send(&v);
    }

    fn request(&mut self, method: &str, params: Value, what: &str) {
        let id = self.next_id;
        self.next_id += 1;
        self.pending.insert(id, what.to_string());
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
    }

    pub fn execute(&mut self, command: &str, args: Option<Value>) {
        let args = match args {
            Some(Value::Array(a)) => Value::Array(a),
            Some(v) => json!([v]),
            None => json!([]),
        };
        self.request("executeCommand", json!({"command": command, "args": args}), command);
    }

    pub fn notify(&self, method: &str, params: Value) {
        self.send(json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }

    pub fn reply(&self, id: &Value, result: Value) {
        self.send(json!({"jsonrpc": "2.0", "id": id, "result": result}));
    }

    pub fn shutdown(&mut self) {
        self.send(json!({"jsonrpc": "2.0", "method": "shutdown", "params": {}}));
        self.alive = false;
    }
}

/// Extensions whose code may run under the current `extensions.runCode` setting.
pub fn runnable(wb: &Workbench) -> Vec<rustide_extensions::Extension> {
    let mode = wb.settings.string("extensions.runCode");
    if mode == "off" {
        return Vec::new();
    }
    let own = rustide_config::paths::extensions_dir();
    wb.extensions.iter().filter(|e| e.main.as_ref().is_some_and(|m| m.exists()) && (mode == "all" || e.path.starts_with(&own))).cloned().collect()
}

impl Workbench {
    /// Starts the host once there are extensions with code to run; then routes its messages.
    pub fn ext_host_tick(&mut self) {
        if self.ext_host.is_none() && !self.ext_host_tried {
            self.ext_host_tried = true;
            self.start_ext_host();
        }
        if !self.ext_host.as_ref().is_some_and(|h| h.alive) {
            return;
        }
        self.ext_sync_docs(false);
        let Some(h) = self.ext_host.as_mut() else { return };
        let mut msgs = Vec::new();
        while let Ok(m) = h.proc.rx.try_recv() {
            msgs.push(m);
        }
        for m in msgs {
            match m {
                Incoming::Exited => {
                    if let Some(h) = self.ext_host.as_mut() {
                        h.alive = false;
                        h.status_items.clear();
                    }
                    self.log("Extensões", "O processo das extensões terminou.");
                }
                Incoming::Stderr(s) => self.log("Extensões", &s),
                Incoming::Message(v) => self.on_ext_message(v),
            }
        }
    }

    fn start_ext_host(&mut self) {
        let exts = runnable(self);
        if exts.is_empty() {
            return;
        }
        let Some(node) = rustide_rpc::which("node") else {
            self.log("Extensões", "Node.js não encontrado: as extensões com código não vão rodar. Instale o Node.js para usá-las.");
            return;
        };
        let dir = rustide_config::paths::user_data_dir().join("extension-host");
        let script = dir.join("host.js");
        if std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&script, HOST_JS)).is_err() {
            self.log("Extensões", "Não deu para preparar o processo das extensões.");
            return;
        }
        let cmd = vec![node.to_string_lossy().into_owned(), script.to_string_lossy().into_owned()];
        let proc = match Process::spawn(&cmd, self.folder.as_deref()) {
            Ok(p) => p,
            Err(e) => {
                self.notify(Severity::Warning, &format!("Não deu para iniciar as extensões: {e}"));
                return;
            }
        };
        let mut h = ExtHost {
            proc,
            next_id: 1,
            pending: HashMap::new(),
            registered: HashSet::new(),
            status_items: Vec::new(),
            docs: HashMap::new(),
            active: None,
            completion: None,
            alive: true,
            node: node.to_string_lossy().into_owned(),
        };
        let list: Vec<Value> = exts.iter().map(|e| json!({"id": e.id, "path": e.path, "main": e.main, "activationEvents": e.activation_events})).collect();
        let folders: Vec<PathBuf> = self.folder.iter().cloned().collect();
        h.request("init", json!({"workspaceFolders": folders, "settings": self.settings.all(), "extensions": list}), "init");
        let names: Vec<String> = exts.iter().map(|e| e.display_name.clone()).collect();
        self.log("Extensões", &format!("Rodando {} extensão(ões) com código: {}", names.len(), names.join(", ")));
        self.ext_host = Some(h);
    }

    /// Sends opened, changed and closed documents and the active editor to the host. Typing is
    /// sent at most every 300 ms per document unless `now` asks for it right away.
    pub fn ext_sync_docs(&mut self, now: bool) {
        let active_id = self.active_doc_id();
        let Some(h) = self.ext_host.as_mut().filter(|h| h.alive) else { return };
        let mut seen = HashSet::new();
        for (id, d) in &self.docs {
            let Some(p) = d.path.clone() else { continue };
            seen.insert(*id);
            let v = d.version();
            match h.docs.get(id) {
                None => {
                    h.notify("didOpen", json!({"path": p, "languageId": d.language, "version": v, "text": d.ed.model.text()}));
                    h.docs.insert(*id, (p, v, Instant::now()));
                }
                Some((_, sent, at)) if *sent != v && (now || at.elapsed() > Duration::from_millis(300)) => {
                    h.notify("didChange", json!({"path": p, "version": v, "text": d.ed.model.text()}));
                    h.docs.insert(*id, (p, v, Instant::now()));
                }
                _ => {}
            }
        }
        let gone: Vec<u64> = h.docs.keys().filter(|id| !seen.contains(id)).copied().collect();
        for id in gone {
            if let Some((p, _, _)) = h.docs.remove(&id) {
                h.notify("didClose", json!({"path": p}));
            }
        }
        let active = active_id.filter(|id| h.docs.contains_key(id)).map(|id| {
            let d = &self.docs[&id];
            let s = d.ed.primary();
            let u16 = |p: rustide_text::Position| rustide_rpc::char_to_utf16(&d.ed.model.line(p.line), p.col);
            (id, [s.anchor.line, u16(s.anchor), s.head.line, u16(s.head)])
        });
        if active != h.active {
            h.active = active;
            match active {
                Some((id, [al, ac, hl, hc])) => h.notify(
                    "activeEditor",
                    json!({"path": h.docs[&id].0, "selection": {"anchor": {"line": al, "character": ac}, "active": {"line": hl, "character": hc}}}),
                ),
                None => h.notify("activeEditor", json!({"path": null})),
            }
        }
    }

    /// Asks extensions for completion items at the cursor; they join the language server's.
    pub fn ext_request_completion(&mut self, id: u64) {
        self.ext_sync_docs(true);
        let Some(pos) = self.ext_cursor(id) else { return };
        if let Some(h) = self.ext_host.as_mut().filter(|h| h.alive) {
            h.completion = None;
            h.request("provideCompletion", pos, &format!("completion:{id}"));
        }
    }

    pub fn ext_request_hover(&mut self, id: u64, at: rustide_text::Position) {
        self.ext_sync_docs(true);
        let Some(d) = self.docs.get(&id) else { return };
        let Some(p) = d.path.clone() else { return };
        let c = rustide_rpc::char_to_utf16(&d.ed.model.line(at.line), at.col);
        if let Some(h) = self.ext_host.as_mut().filter(|h| h.alive) {
            h.request("provideHover", json!({"path": p, "line": at.line, "character": c}), &format!("hover:{id}"));
        }
    }

    /// Asks extensions for a definition or a formatting of the document. False when the host
    /// is not running, so the caller can say nothing can answer.
    pub fn ext_provide(&mut self, what: &str, id: u64, lang: &str, tab: usize, spaces: bool) -> bool {
        if !self.ext_host.as_ref().is_some_and(|h| h.alive) {
            return false;
        }
        self.ext_sync_docs(true);
        let Some(mut params) = self.ext_cursor(id) else { return false };
        let h = self.ext_host.as_mut().unwrap();
        match what {
            "definition" => h.request("provideDefinition", params, &format!("definition:{lang}")),
            "prepareRename" => h.request("prepareRename", params, &format!("prepareRename:{lang}")),
            _ => {
                params["tabSize"] = json!(tab);
                params["insertSpaces"] = json!(spaces);
                h.request("provideFormatting", params, &format!("format:{id}"));
            }
        }
        true
    }

    /// Rename through an extension (when no language server is running).
    pub fn ext_rename(&mut self, id: u64, lang: &str, new_name: &str) {
        let Some((_, at)) = self.rename_at.take() else { return };
        if !self.ext_host.as_ref().is_some_and(|h| h.alive) {
            self.status(&format!("Nenhum servidor de linguagem rodando para {lang}"));
            return;
        }
        self.ext_sync_docs(true);
        let Some(d) = self.docs.get(&id) else { return };
        let Some(p) = d.path.clone() else { return };
        let c16 = rustide_rpc::char_to_utf16(&d.ed.model.line(at.line), at.col);
        let params = json!({"path": p, "line": at.line, "character": c16, "newName": new_name});
        self.ext_host.as_mut().unwrap().request("provideRename", params, "rename");
    }

    /// Code actions from extensions for a range (when no language server is running).
    pub fn ext_code_actions(&mut self, id: u64, start: (usize, usize), end: (usize, usize), silent: bool) -> bool {
        if !self.ext_host.as_ref().is_some_and(|h| h.alive) {
            return false;
        }
        self.ext_sync_docs(true);
        let Some(d) = self.docs.get(&id) else { return false };
        let Some(p) = d.path.clone() else { return false };
        let wire = |(l, c): (usize, usize)| json!({"line": l, "character": c});
        let diags: Vec<Value> = d
            .diagnostics
            .iter()
            .filter(|x| x.range.start.0 <= end.0 && x.range.end.0 >= start.0)
            .map(|x| {
                let sev = match x.severity {
                    rustide_lsp::Severity::Error => 0,
                    rustide_lsp::Severity::Warning => 1,
                    rustide_lsp::Severity::Information => 2,
                    rustide_lsp::Severity::Hint => 3,
                };
                json!({"range": {"start": wire(x.range.start), "end": wire(x.range.end)}, "message": x.message, "severity": sev, "source": x.source})
            })
            .collect();
        let params = json!({"path": p, "range": {"start": wire(start), "end": wire(end)}, "diagnostics": diags, "silent": silent});
        self.ext_host.as_mut().unwrap().request("provideCodeActions", params, &format!("codeActions:{}:{}", silent, p.display()));
        true
    }

    fn ext_range(v: &Value) -> rustide_lsp::Range {
        let pos = |v: &Value| (v["line"].as_u64().unwrap_or(0) as usize, v["character"].as_u64().unwrap_or(0) as usize);
        rustide_lsp::Range { start: pos(&v["start"]), end: pos(&v["end"]) }
    }

    fn ext_cursor(&self, id: u64) -> Option<Value> {
        let d = self.docs.get(&id)?;
        let p = d.path.clone()?;
        let h = d.ed.primary().head;
        Some(json!({"path": p, "line": h.line, "character": rustide_rpc::char_to_utf16(&d.ed.model.line(h.line), h.col)}))
    }

    /// Edits an extension asked for, in UTF-16 columns like the language server's.
    fn ext_apply_edits(&mut self, edits: &Value) -> usize {
        let files = Self::ext_files(edits);
        self.apply_workspace_edit(files)
    }

    /// Wire edits (`[{path, range, newText}]`) grouped by file.
    fn ext_files(edits: &Value) -> Vec<(PathBuf, Vec<rustide_lsp::TextEdit>)> {
        let mut files: Vec<(PathBuf, Vec<rustide_lsp::TextEdit>)> = Vec::new();
        for e in edits.as_array().into_iter().flatten() {
            let Some(p) = e["path"].as_str().map(PathBuf::from) else { continue };
            let pos = |v: &Value| (v["line"].as_u64().unwrap_or(0) as usize, v["character"].as_u64().unwrap_or(0) as usize);
            let edit = rustide_lsp::TextEdit {
                range: rustide_lsp::Range { start: pos(&e["range"]["start"]), end: pos(&e["range"]["end"]) },
                new_text: e["newText"].as_str().unwrap_or("").to_string(),
            };
            match files.iter_mut().find(|(f, _)| *f == p) {
                Some((_, v)) => v.push(edit),
                None => files.push((p, vec![edit])),
            }
        }
        files
    }

    fn ext_completion_items(v: &Value) -> Vec<rustide_lsp::CompletionItem> {
        v.as_array()
            .into_iter()
            .flatten()
            .map(|i| {
                let s = |k: &str| i[k].as_str().unwrap_or("").to_string();
                rustide_lsp::CompletionItem {
                    label: s("label"),
                    kind: i["kind"].as_u64().unwrap_or(1),
                    detail: s("detail"),
                    insert_text: s("insertText"),
                    range: None,
                    sort_text: s("sortText"),
                    filter_text: s("filterText"),
                    snippet: i["snippet"] == true,
                }
            })
            .filter(|i| !i.label.is_empty())
            .collect()
    }

    /// Rescans extensions and starts the host again, after an install or uninstall.
    pub fn restart_ext_host(&mut self) {
        if let Some(h) = self.ext_host.as_mut() {
            h.shutdown();
        }
        self.ext_host = None;
        self.ext_host_tried = false;
        self.extensions = rustide_extensions::scan(&rustide_extensions::default_dirs());
        self.snippet_cache.clear();
        self.keybindings = super::load_keybindings(&self.extensions);
    }

    /// Asks for a `.vsix` file and installs it (Extensions › Install from VSIX...).
    pub fn install_vsix_dialog(&mut self) {
        let Some(file) = rfd::FileDialog::new().set_title("Instalar extensão").add_filter("Pacote de extensão", &["vsix"]).pick_file() else { return };
        self.install_vsix(&file);
    }

    pub fn install_vsix(&mut self, file: &std::path::Path) {
        let root = rustide_config::paths::extensions_dir();
        let _ = std::fs::create_dir_all(&root);
        match rustide_extensions::install_vsix(file, &root) {
            Ok(e) => {
                self.restart_ext_host();
                self.selected_extension = Some(e.id.clone());
                self.notify(Severity::Info, &format!("{} {} instalada.", e.display_name, e.version));
            }
            Err(err) => self.notify(Severity::Error, &format!("Não deu para instalar a extensão: {err}")),
        }
    }

    pub fn uninstall_extension(&mut self, id: &str) {
        let Some(e) = self.extensions.iter().find(|x| x.id == id).cloned() else { return };
        let ok = rfd::MessageDialog::new()
            .set_title("Desinstalar extensão")
            .set_description(format!("Desinstalar {}? A pasta {} será apagada.", e.display_name, e.path.display()))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if ok != rfd::MessageDialogResult::Yes {
            return;
        }
        match rustide_extensions::uninstall(&e, &rustide_config::paths::extensions_dir()) {
            Ok(()) => {
                self.restart_ext_host();
                self.notify(Severity::Info, &format!("{} desinstalada.", e.display_name));
            }
            Err(err) => self.notify(Severity::Error, &format!("Não deu para desinstalar: {err}")),
        }
    }

    /// True if a command belongs to an extension that can run (registered or contributed).
    pub fn is_ext_command(&self, cmd: &str) -> bool {
        let Some(h) = self.ext_host.as_ref().filter(|h| h.alive) else { return false };
        h.registered.contains(cmd) || runnable(self).iter().any(|e| e.commands.iter().any(|(c, _)| c == cmd))
    }

    fn on_ext_message(&mut self, v: Value) {
        let method = v["method"].as_str().unwrap_or("").to_string();
        let p = &v["params"];
        let id = v.get("id").cloned();
        match (method.as_str(), id) {
            // Answers to our requests.
            ("", Some(id)) => {
                let what = id.as_i64().and_then(|i| self.ext_host.as_mut().and_then(|h| h.pending.remove(&i))).unwrap_or_default();
                if let Some(err) = v.get("error") {
                    let msg = err["message"].as_str().unwrap_or("erro").to_string();
                    self.log("Extensões", &format!("{what}: {msg}"));
                    if what != "init" {
                        self.notify(Severity::Error, &format!("O comando '{what}' falhou: {msg}"));
                    }
                } else if let Some(doc) = what.strip_prefix("completion:").and_then(|s| s.parse::<u64>().ok()) {
                    let items = Self::ext_completion_items(&v["result"]);
                    if items.is_empty() {
                        return;
                    }
                    if let Some(h) = self.ext_host.as_mut() {
                        h.completion = Some((doc, items.clone()));
                    }
                    match &mut self.completion {
                        Some(c) if c.doc == doc => c.items.extend(items),
                        _ => {
                            let anchor = self.word_prefix_start(doc);
                            let screen = self.cursor_screen.unwrap_or_default();
                            self.completion = Some(super::editor_view::Completion { doc, items, selected: 0, anchor, screen });
                        }
                    }
                } else if let Some(rest) = what.strip_prefix("codeActions:") {
                    let (silent, path) = rest.split_once(':').unwrap_or(("false", ""));
                    let actions: Vec<rustide_lsp::CodeAction> = v["result"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|a| rustide_lsp::CodeAction {
                            title: a["title"].as_str().unwrap_or("").to_string(),
                            kind: a["kind"].as_str().unwrap_or("").to_string(),
                            preferred: a["preferred"] == true,
                            edit: Self::ext_files(&a["edits"]),
                            // Marked so applying runs it in the extension host, not a server.
                            command: a["command"]
                                .is_object()
                                .then(|| json!({"ext": true, "command": a["command"]["command"], "arguments": a["command"]["arguments"]})),
                            raw: Value::Null,
                        })
                        .collect();
                    let lang = self.active_doc().map(|d| d.language.clone()).unwrap_or_default();
                    self.on_lsp_event(&lang, rustide_lsp::LspEvent::CodeActions { path: PathBuf::from(path), actions, silent: silent == "true" });
                } else if what.starts_with("prepareRename:") {
                    let r = &v["result"];
                    if let Some(e) = r["error"].as_str() {
                        self.status(e);
                        self.rename_at = None;
                    } else if r.is_null() {
                        self.on_prepare_rename(std::path::Path::new(""), None);
                    } else {
                        let placeholder = r["placeholder"].as_str().map(String::from);
                        self.on_prepare_rename(std::path::Path::new(""), Some((Self::ext_range(&r["range"]), placeholder)));
                    }
                } else if what == "rename" {
                    if let Some(e) = v["result"]["error"].as_str() {
                        self.status(e);
                    } else {
                        let files = Self::ext_files(&v["result"]);
                        self.preview_rename(files);
                    }
                } else if let Some(lang) = what.strip_prefix("definition:") {
                    let locs: Vec<rustide_lsp::Location> = v["result"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|l| Some(rustide_lsp::Location { path: PathBuf::from(l["path"].as_str()?), range: Self::ext_range(&l["range"]) }))
                        .collect();
                    if locs.is_empty() {
                        self.status("Nenhuma definição encontrada");
                    } else {
                        self.on_lsp_event(lang, rustide_lsp::LspEvent::Definition(locs));
                    }
                } else if let Some(doc) = what.strip_prefix("format:").and_then(|s| s.parse::<u64>().ok()) {
                    let edits: Vec<rustide_lsp::TextEdit> = v["result"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|e| rustide_lsp::TextEdit { range: Self::ext_range(&e["range"]), new_text: e["newText"].as_str().unwrap_or("").to_string() })
                        .collect();
                    if edits.is_empty() {
                        self.status("Nada a formatar");
                    } else {
                        self.apply_lsp_edits(doc, &edits);
                    }
                } else if let Some(doc) = what.strip_prefix("hover:").and_then(|s| s.parse::<u64>().ok()) {
                    let text = v["result"].as_str().unwrap_or("").trim().to_string();
                    if let Some(h) = self.hover.as_mut().filter(|h| h.doc == doc && !text.is_empty()) {
                        h.text = if h.text.is_empty() { text } else { format!("{}\n---\n{text}", h.text) };
                    }
                } else if what == "init" {
                    let node = self.ext_host.as_ref().map(|h| h.node.clone()).unwrap_or_default();
                    self.log("Extensões", &format!("Processo das extensões pronto (Node {} em {node}).", v["result"]["node"].as_str().unwrap_or("?")));
                }
            }
            // Requests from extensions.
            ("executeCommand", Some(id)) => {
                let cmd = p["command"].as_str().unwrap_or("").to_string();
                let args = p["args"].as_array().and_then(|a| a.first().cloned());
                self.actions.push(Action::Run(cmd, args));
                if let Some(h) = &self.ext_host {
                    h.reply(&id, Value::Null);
                }
            }
            ("showMessage" | "quickPick", Some(id)) => {
                let items: Vec<String> = p["items"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                let title = p["text"].as_str().unwrap_or("Escolha uma opção").to_string();
                let picks = items
                    .into_iter()
                    .map(|i| super::quick_input::PickItem {
                        label: i.clone(),
                        detail: String::new(),
                        action: Action::Run("_extHost.reply".into(), Some(json!({"id": id, "value": i}))),
                    })
                    .collect();
                self.open_picker(&title, picks);
            }
            ("inputBox", Some(id)) => {
                self.dialog = Some(super::Dialog::Input {
                    title: p["prompt"].as_str().filter(|s| !s.is_empty()).unwrap_or("Digite um valor").to_string(),
                    value: p["value"].as_str().unwrap_or("").to_string(),
                    action: format!("extInput:{id}"),
                    target: PathBuf::new(),
                });
            }
            ("applyEdit", Some(id)) => {
                let n = self.ext_apply_edits(&p["edits"]);
                if let Some(h) = &self.ext_host {
                    h.reply(&id, json!(n > 0));
                }
            }
            ("openDocument", Some(id)) => {
                if let Some(path) = p["path"].as_str() {
                    self.open_path(std::path::Path::new(path), None, false);
                    self.ext_sync_docs(true);
                }
                if let Some(h) = &self.ext_host {
                    h.reply(&id, Value::Null);
                }
            }
            ("saveDocument", Some(id)) => {
                let doc = p["path"].as_str().and_then(|s| self.find_doc_by_path(std::path::Path::new(s)));
                let ok = doc.is_some_and(|d| self.save_doc(d, false));
                if let Some(h) = &self.ext_host {
                    h.reply(&id, json!(ok));
                }
            }
            ("clipboardRead", Some(id)) => {
                if let Some(h) = &self.ext_host {
                    h.reply(&id, json!(""));
                }
            }
            (_, Some(id)) => {
                if let Some(h) = &self.ext_host {
                    h.send(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("não suportado: {method}")}}));
                }
            }
            // Notifications.
            ("showMessage", None) => {
                let sev = match p["level"].as_str() {
                    Some("error") => Severity::Error,
                    Some("warning") => Severity::Warning,
                    _ => Severity::Info,
                };
                self.notify(sev, p["text"].as_str().unwrap_or(""));
            }
            ("registerCommand", None) => {
                if let (Some(h), Some(c)) = (self.ext_host.as_mut(), p["command"].as_str()) {
                    h.registered.insert(c.to_string());
                }
            }
            ("statusBar", None) => {
                let Some(h) = self.ext_host.as_mut() else { return };
                let sid = p["id"].as_str().unwrap_or("").to_string();
                h.status_items.retain(|s| s.id != sid);
                if p["remove"] != true && p["visible"] == true {
                    h.status_items.push(StatusItem {
                        id: sid,
                        text: p["text"].as_str().unwrap_or("").to_string(),
                        tooltip: p["tooltip"].as_str().unwrap_or("").to_string(),
                        command: p["command"].as_str().map(String::from),
                        right: p["right"] == true,
                    });
                }
            }
            ("output", None) => {
                let ch = p["channel"].as_str().unwrap_or("Extensões").to_string();
                let text = p["text"].as_str().unwrap_or("");
                if !text.is_empty() {
                    self.log(&ch, text.trim_end());
                }
            }
            ("diagnostics", None) => {
                let Some(path) = p["path"].as_str().map(PathBuf::from) else { return };
                let list = p["items"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|d| rustide_lsp::Diagnostic {
                        range: Self::ext_range(&d["range"]),
                        severity: match d["severity"].as_u64() {
                            Some(0) => rustide_lsp::Severity::Error,
                            Some(1) => rustide_lsp::Severity::Warning,
                            Some(2) => rustide_lsp::Severity::Information,
                            _ => rustide_lsp::Severity::Hint,
                        },
                        message: d["message"].as_str().unwrap_or("").to_string(),
                        source: d["source"].as_str().unwrap_or("").to_string(),
                        code: d["code"].as_str().unwrap_or("").to_string(),
                        raw: d.clone(),
                    })
                    .collect();
                self.set_diagnostics(&path, &format!("ext:{}", p["owner"].as_str().unwrap_or("")), list);
            }
            ("statusMessage", None) => self.status(p["text"].as_str().unwrap_or("")),
            ("activated", None) => {
                let ext = p["id"].as_str().unwrap_or("?");
                match p["error"].as_str() {
                    Some(err) => {
                        self.log("Extensões", &format!("{ext} falhou ao ativar:\n{err}"));
                        self.notify(Severity::Error, &format!("A extensão {ext} falhou ao ativar. Detalhes em Saída › Extensões."));
                    }
                    None => self.log("Extensões", &format!("{ext} ativada")),
                }
            }
            ("log", None) => self.log("Extensões", p["text"].as_str().unwrap_or("")),
            (m, None) => self.log("Extensões", &format!("Mensagem não suportada do processo das extensões: {m}")),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Starts the host with one extension and returns it, or None without Node.
    fn start(name: &str, code: &str) -> Option<(Process, PathBuf)> {
        let node = rustide_rpc::which("node")?;
        let dir = std::env::temp_dir().join(format!("rustide-exthost-{name}-{}", std::process::id()));
        let ext = dir.join("ext");
        std::fs::create_dir_all(&ext).unwrap();
        std::fs::write(dir.join("host.js"), HOST_JS).unwrap();
        std::fs::write(ext.join("main.js"), code).unwrap();
        let cmd = vec![node.to_string_lossy().into_owned(), dir.join("host.js").to_string_lossy().into_owned()];
        let p = Process::spawn(&cmd, None).unwrap();
        p.send(&json!({"jsonrpc": "2.0", "id": 1, "method": "init", "params": {"workspaceFolders": [], "settings": {},
            "extensions": [{"id": "t.t", "path": ext, "main": ext.join("main.js"), "activationEvents": ["onStartupFinished"]}]}}))
            .unwrap();
        Some((p, dir))
    }

    /// Waits for the first message that `pick` accepts.
    fn wait(p: &Process, mut pick: impl FnMut(&Value) -> bool) -> Option<Value> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            match p.rx.recv_timeout(Duration::from_millis(200)) {
                Ok(Incoming::Message(m)) if pick(&m) => return Some(m),
                Ok(Incoming::Message(m)) => eprintln!("host: {m}"),
                Ok(Incoming::Stderr(s)) => eprintln!("host stderr: {s}"),
                Ok(Incoming::Exited) => {
                    eprintln!("host exited");
                    return None;
                }
                Err(_) => {}
            }
        }
        None
    }

    /// Documents, completion, hover and an edit an extension asks for, through the real host.
    #[test]
    fn host_documents_providers_and_edits() {
        let code = r#"
const vscode = require('vscode');
exports.activate = (c) => {
  vscode.languages.registerCompletionItemProvider('rust', { provideCompletionItems: (doc, pos) => [new vscode.CompletionItem('println_ext', vscode.CompletionItemKind.Function), { label: doc.lineAt(pos.line).text.trim() }] });
  vscode.languages.registerHoverProvider({ language: 'rust' }, { provideHover: (doc, pos) => new vscode.Hover(new vscode.MarkdownString('palavra: ' + doc.getText(doc.getWordRangeAtPosition(pos)))) });
  vscode.languages.registerDefinitionProvider('rust', { provideDefinition: (doc) => new vscode.Location(doc.uri, new vscode.Position(0, 3)) });
  vscode.languages.registerDocumentFormattingEditProvider('rust', { provideDocumentFormattingEdits: (doc, o) => [vscode.TextEdit.replace(doc.lineAt(1).range, ' '.repeat(o.tabSize) + 'let total = 2;')] });
  const diags = vscode.languages.createDiagnosticCollection('verif');
  vscode.workspace.onDidOpenTextDocument((doc) => diags.set(doc.uri, [new vscode.Diagnostic(new vscode.Range(1, 8, 1, 13), 'nome curto', vscode.DiagnosticSeverity.Warning)]));
  vscode.commands.registerCommand('t.edit', () => vscode.window.activeTextEditor.edit((b) => b.insert(new vscode.Position(0, 0), '// ' + vscode.window.activeTextEditor.document.lineCount + '\n')));
};
"#;
        let Some((mut p, dir)) = start("docs", code) else { return };
        let path = dir.join("a.rs");
        assert!(wait(&p, |m| m["method"] == "registerCommand").is_some(), "the extension never activated");
        p.send(&json!({"jsonrpc": "2.0", "method": "didOpen", "params": {"path": path, "languageId": "rust", "version": 1, "text": "fn main() {\n    let total = 1;\n}"}})).unwrap();
        let diag = wait(&p, |m| m["method"] == "diagnostics").expect("no diagnostics");
        assert_eq!(diag["params"]["owner"], "verif");
        assert_eq!(diag["params"]["items"][0]["message"], "nome curto");
        assert_eq!(diag["params"]["items"][0]["severity"], 1);
        assert_eq!(diag["params"]["items"][0]["range"]["start"], json!({"line": 1, "character": 8}));
        p.send(&json!({"jsonrpc": "2.0", "id": 5, "method": "provideDefinition", "params": {"path": path, "line": 1, "character": 8}})).unwrap();
        let def = wait(&p, |m| m["id"] == 5).expect("no definition");
        assert_eq!(def["result"][0]["range"]["start"], json!({"line": 0, "character": 3}));
        assert!(def["result"][0]["path"].as_str().unwrap().ends_with("a.rs"));
        p.send(&json!({"jsonrpc": "2.0", "id": 6, "method": "provideFormatting", "params": {"path": path, "line": 0, "character": 0, "tabSize": 2, "insertSpaces": true}})).unwrap();
        let fmt = wait(&p, |m| m["id"] == 6).expect("no formatting");
        assert_eq!(fmt["result"][0]["newText"], "  let total = 2;");
        p.send(&json!({"jsonrpc": "2.0", "method": "activeEditor", "params": {"path": path, "selection": {"anchor": {"line": 1, "character": 8}, "active": {"line": 1, "character": 8}}}})).unwrap();
        p.send(&json!({"jsonrpc": "2.0", "id": 2, "method": "provideCompletion", "params": {"path": path, "line": 1, "character": 8}})).unwrap();
        let c = wait(&p, |m| m["id"] == 2).expect("no completion answer");
        let labels: Vec<&str> = c["result"].as_array().unwrap().iter().filter_map(|i| i["label"].as_str()).collect();
        assert_eq!(labels, ["println_ext", "let total = 1;"]);
        assert_eq!(c["result"][0]["kind"], 3, "function kind in LSP numbering");
        p.send(&json!({"jsonrpc": "2.0", "id": 3, "method": "provideHover", "params": {"path": path, "line": 1, "character": 10}})).unwrap();
        assert_eq!(wait(&p, |m| m["id"] == 3).expect("no hover")["result"], "palavra: total");
        p.send(&json!({"jsonrpc": "2.0", "id": 4, "method": "executeCommand", "params": {"command": "t.edit", "args": []}})).unwrap();
        let e = wait(&p, |m| m["method"] == "applyEdit").expect("no edit request");
        assert_eq!(e["params"]["edits"][0]["newText"], "// 3\n");
        assert_eq!(e["params"]["edits"][0]["range"]["start"], json!({"line": 0, "character": 0}));
        p.kill();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Code actions (with an edit and with a command) and rename from an extension.
    #[test]
    fn host_code_actions_and_rename() {
        let code = r#"
const vscode = require('vscode');
exports.activate = (c) => {
  vscode.languages.registerCodeActionsProvider('rust', { provideCodeActions: (doc, range, ctx) => {
    const fix = new vscode.CodeAction('Trocar por total_geral', vscode.CodeActionKind.QuickFix);
    fix.isPreferred = true;
    fix.edit = new vscode.WorkspaceEdit();
    fix.edit.replace(doc.uri, ctx.diagnostics[0].range, 'total_geral');
    return [fix, { title: 'Contar', command: 't.contar', arguments: [1] }];
  } });
  vscode.languages.registerRenameProvider('rust', { provideRenameEdits: (doc, pos, name) => {
    const e = new vscode.WorkspaceEdit();
    e.replace(doc.uri, doc.getWordRangeAtPosition(pos), name);
    return e;
  } });
  vscode.commands.registerCommand('t.pronto', () => 1);
};
"#;
        let Some((mut p, dir)) = start("actions", code) else { return };
        let path = dir.join("b.rs");
        assert!(wait(&p, |m| m["method"] == "registerCommand").is_some(), "the extension never activated");
        p.send(&json!({"jsonrpc": "2.0", "method": "didOpen", "params": {"path": path, "languageId": "rust", "version": 1, "text": "fn main() {\n    let total = 1;\n}"}})).unwrap();
        let r = json!({"start": {"line": 1, "character": 8}, "end": {"line": 1, "character": 13}});
        p.send(&json!({"jsonrpc": "2.0", "id": 7, "method": "provideCodeActions", "params": {"path": path, "range": r, "diagnostics": [{"range": r, "message": "nome", "severity": 1}]}})).unwrap();
        let a = wait(&p, |m| m["id"] == 7).expect("no code actions")["result"].clone();
        assert_eq!(a[0]["title"], "Trocar por total_geral");
        assert_eq!((a[0]["kind"].as_str(), a[0]["preferred"].as_bool()), (Some("quickfix"), Some(true)));
        assert_eq!(a[0]["edits"][0]["newText"], "total_geral");
        assert_eq!(a[0]["edits"][0]["range"]["start"], json!({"line": 1, "character": 8}));
        assert_eq!(a[1]["command"], json!({"command": "t.contar", "arguments": [1]}));
        p.send(&json!({"jsonrpc": "2.0", "id": 8, "method": "prepareRename", "params": {"path": path, "line": 1, "character": 10}})).unwrap();
        let pr = wait(&p, |m| m["id"] == 8).expect("no prepareRename")["result"].clone();
        assert_eq!((pr["placeholder"].as_str(), pr["range"]["end"].clone()), (Some("total"), json!({"line": 1, "character": 13})));
        p.send(&json!({"jsonrpc": "2.0", "id": 9, "method": "provideRename", "params": {"path": path, "line": 1, "character": 10, "newName": "soma"}}))
            .unwrap();
        let rn = wait(&p, |m| m["id"] == 9).expect("no rename")["result"].clone();
        assert_eq!(rn[0]["newText"], "soma");
        assert!(rn[0]["path"].as_str().unwrap().ends_with("b.rs"));
        p.kill();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Runs the real host in Node with a tiny extension: it activates, registers a command,
    /// and the command's result comes back. Skipped where Node is not installed.
    #[test]
    fn host_runs_an_extension_command() {
        let code = "const vscode = require('vscode');\nexports.activate = (c) => { c.subscriptions.push(vscode.commands.registerCommand('t.soma', (a, b) => a + b)); };\n";
        let Some((mut p, dir)) = start("cmd", code) else { return };
        let registered = wait(&p, |m| m["method"] == "registerCommand").is_some();
        if registered {
            p.send(&json!({"jsonrpc": "2.0", "id": 2, "method": "executeCommand", "params": {"command": "t.soma", "args": [2, 3]}})).unwrap();
        }
        let answer = registered.then(|| wait(&p, |m| m["id"] == 2)).flatten().map(|m| m["result"].clone());
        p.kill();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(registered, "the extension never registered its command");
        assert_eq!(answer, Some(json!(5)));
    }
}
