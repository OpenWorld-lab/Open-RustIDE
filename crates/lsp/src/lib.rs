//! LSP client. In VS Code the language client lives inside each extension
//! (`vscode-languageclient`) and talks to the server; Open RustIDE has one native client that
//! any server can use, chosen per language id by the `lsp.servers` setting.
//!
//! Positions here are LSP positions (line, UTF-16 column); the workbench converts.
#![forbid(unsafe_code)]

use rustide_rpc::{path_to_uri, uri_to_path, Incoming, Process};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error = 1,
    Warning = 2,
    Information = 3,
    Hint = 4,
}

#[derive(Clone, Debug)]
pub struct Range {
    pub start: (usize, usize),
    pub end: (usize, usize),
}

fn range(v: &Value) -> Range {
    let p = |x: &Value| (x["line"].as_u64().unwrap_or(0) as usize, x["character"].as_u64().unwrap_or(0) as usize);
    Range { start: p(&v["start"]), end: p(&v["end"]) }
}

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub range: Range,
    pub severity: Severity,
    pub message: String,
    pub source: String,
    pub code: String,
}

#[derive(Clone, Debug)]
pub struct CompletionItem {
    pub label: String,
    pub kind: u64,
    pub detail: String,
    pub insert_text: String,
    /// Replace range from a textEdit, if the server gave one.
    pub range: Option<Range>,
    pub sort_text: String,
    pub filter_text: String,
}

#[derive(Clone, Debug)]
pub struct Location {
    pub path: PathBuf,
    pub range: Range,
}

#[derive(Clone, Debug)]
pub struct TextEdit {
    pub range: Range,
    pub new_text: String,
}

#[derive(Clone, Debug)]
pub struct Symbol {
    pub name: String,
    pub kind: u64,
    pub range: Range,
    pub depth: usize,
}

#[derive(Debug)]
pub enum LspEvent {
    Ready { server: String },
    Diagnostics { path: PathBuf, diagnostics: Vec<Diagnostic> },
    Hover { path: PathBuf, text: String },
    Completion { path: PathBuf, items: Vec<CompletionItem> },
    Definition(Vec<Location>),
    References(Vec<Location>),
    Edits { path: PathBuf, edits: Vec<TextEdit> },
    WorkspaceEdit(Vec<(PathBuf, Vec<TextEdit>)>),
    Symbols { path: PathBuf, symbols: Vec<Symbol> },
    Log(String),
    Progress(String),
    Exited(String),
}

enum Pending {
    Initialize,
    Hover(PathBuf),
    Completion(PathBuf),
    Definition,
    References,
    Format(PathBuf),
    Rename,
    Symbols(PathBuf),
    Shutdown,
}

pub struct LspClient {
    proc: Process,
    pub language: String,
    pub server_name: String,
    next_id: i64,
    pending: HashMap<i64, Pending>,
    initialized: bool,
    queue: Vec<Value>,
    versions: HashMap<PathBuf, i64>,
    pub capabilities: Value,
    pub alive: bool,
}

fn parse_markup(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(parse_markup).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n"),
        Value::Object(o) => {
            if let Some(Value::String(s)) = o.get("value") {
                if let Some(Value::String(lang)) = o.get("language") {
                    return format!("```{lang}\n{s}\n```");
                }
                return s.clone();
            }
            String::new()
        }
        _ => String::new(),
    }
}

fn locations(v: &Value) -> Vec<Location> {
    let one = |l: &Value| -> Option<Location> {
        let uri = l["uri"].as_str().or_else(|| l["targetUri"].as_str())?;
        let r = if l.get("targetSelectionRange").is_some() { &l["targetSelectionRange"] } else { &l["range"] };
        Some(Location { path: uri_to_path(uri), range: range(r) })
    };
    match v {
        Value::Array(a) => a.iter().filter_map(one).collect(),
        Value::Object(_) => one(v).into_iter().collect(),
        _ => Vec::new(),
    }
}

fn text_edits(v: &Value) -> Vec<TextEdit> {
    v.as_array()
        .map(|a| a.iter().map(|e| TextEdit { range: range(&e["range"]), new_text: e["newText"].as_str().unwrap_or("").to_string() }).collect())
        .unwrap_or_default()
}

impl LspClient {
    pub fn start(language: &str, cmd: &[String], root: &Path) -> std::io::Result<LspClient> {
        let proc = Process::spawn(cmd, Some(root))?;
        let mut c = LspClient {
            proc,
            language: language.to_string(),
            server_name: cmd.first().cloned().unwrap_or_default(),
            next_id: 1,
            pending: HashMap::new(),
            initialized: false,
            queue: Vec::new(),
            versions: HashMap::new(),
            capabilities: Value::Null,
            alive: true,
        };
        let root_uri = path_to_uri(root);
        let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let params = json!({
            "processId": std::process::id(),
            "clientInfo": {"name": "Open RustIDE", "version": env!("CARGO_PKG_VERSION")},
            "rootUri": root_uri,
            "rootPath": root.to_string_lossy(),
            "workspaceFolders": [{"uri": root_uri, "name": name}],
            "capabilities": {
                "general": {"positionEncodings": ["utf-16"]},
                "textDocument": {
                    "synchronization": {"didSave": true, "dynamicRegistration": false},
                    "hover": {"contentFormat": ["markdown", "plaintext"]},
                    "completion": {"completionItem": {"snippetSupport": false, "documentationFormat": ["markdown", "plaintext"]}},
                    "definition": {"linkSupport": true},
                    "references": {},
                    "formatting": {},
                    "rename": {"prepareSupport": false},
                    "documentSymbol": {"hierarchicalDocumentSymbolSupport": true},
                    "publishDiagnostics": {"relatedInformation": false}
                },
                "workspace": {"configuration": true, "workspaceFolders": true, "applyEdit": false},
                "window": {"workDoneProgress": true}
            }
        });
        c.request_raw("initialize", params, Pending::Initialize);
        Ok(c)
    }

    fn request_raw(&mut self, method: &str, params: Value, p: Pending) {
        let id = self.next_id;
        self.next_id += 1;
        self.pending.insert(id, p);
        let _ = self.proc.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
    }

    fn request(&mut self, method: &str, params: Value, p: Pending) {
        if !self.initialized {
            return;
        }
        self.request_raw(method, params, p);
    }

    fn notify(&mut self, method: &str, params: Value) {
        let msg = json!({"jsonrpc": "2.0", "method": method, "params": params});
        if self.initialized {
            let _ = self.proc.send(&msg);
        } else {
            self.queue.push(msg);
        }
    }

    pub fn did_open(&mut self, path: &Path, language_id: &str, text: &str) {
        self.versions.insert(path.to_path_buf(), 1);
        self.notify("textDocument/didOpen", json!({"textDocument": {"uri": path_to_uri(path), "languageId": language_id, "version": 1, "text": text}}));
    }

    /// Full-document sync (every server supports it).
    pub fn did_change(&mut self, path: &Path, text: &str) {
        let v = self.versions.entry(path.to_path_buf()).or_insert(1);
        *v += 1;
        let ver = *v;
        self.notify("textDocument/didChange", json!({"textDocument": {"uri": path_to_uri(path), "version": ver}, "contentChanges": [{"text": text}]}));
    }

    pub fn did_save(&mut self, path: &Path) {
        self.notify("textDocument/didSave", json!({"textDocument": {"uri": path_to_uri(path)}}));
    }

    pub fn did_close(&mut self, path: &Path) {
        self.versions.remove(path);
        self.notify("textDocument/didClose", json!({"textDocument": {"uri": path_to_uri(path)}}));
    }

    pub fn is_open(&self, path: &Path) -> bool {
        self.versions.contains_key(path)
    }

    fn pos(path: &Path, line: usize, col16: usize) -> Value {
        json!({"textDocument": {"uri": path_to_uri(path)}, "position": {"line": line, "character": col16}})
    }

    pub fn hover(&mut self, path: &Path, line: usize, col16: usize) {
        self.request("textDocument/hover", Self::pos(path, line, col16), Pending::Hover(path.to_path_buf()));
    }
    pub fn completion(&mut self, path: &Path, line: usize, col16: usize) {
        self.request("textDocument/completion", Self::pos(path, line, col16), Pending::Completion(path.to_path_buf()));
    }
    pub fn definition(&mut self, path: &Path, line: usize, col16: usize) {
        self.request("textDocument/definition", Self::pos(path, line, col16), Pending::Definition);
    }
    pub fn references(&mut self, path: &Path, line: usize, col16: usize) {
        let mut p = Self::pos(path, line, col16);
        p["context"] = json!({"includeDeclaration": true});
        self.request("textDocument/references", p, Pending::References);
    }
    pub fn formatting(&mut self, path: &Path, tab_size: usize, insert_spaces: bool) {
        self.request(
            "textDocument/formatting",
            json!({"textDocument": {"uri": path_to_uri(path)}, "options": {"tabSize": tab_size, "insertSpaces": insert_spaces}}),
            Pending::Format(path.to_path_buf()),
        );
    }
    pub fn rename(&mut self, path: &Path, line: usize, col16: usize, new_name: &str) {
        let mut p = Self::pos(path, line, col16);
        p["newName"] = json!(new_name);
        self.request("textDocument/rename", p, Pending::Rename);
    }
    pub fn document_symbols(&mut self, path: &Path) {
        self.request("textDocument/documentSymbol", json!({"textDocument": {"uri": path_to_uri(path)}}), Pending::Symbols(path.to_path_buf()));
    }

    pub fn shutdown(&mut self) {
        if self.initialized {
            self.request_raw("shutdown", Value::Null, Pending::Shutdown);
        }
    }

    /// Drains messages from the server and turns them into events.
    pub fn poll(&mut self) -> Vec<LspEvent> {
        let mut out = Vec::new();
        while let Ok(m) = self.proc.rx.try_recv() {
            match m {
                Incoming::Exited => {
                    self.alive = false;
                    out.push(LspEvent::Exited(self.server_name.clone()));
                }
                Incoming::Stderr(s) => out.push(LspEvent::Log(format!("[{}] {s}", self.server_name))),
                Incoming::Message(v) => self.handle(v, &mut out),
            }
        }
        out
    }

    fn handle(&mut self, v: Value, out: &mut Vec<LspEvent>) {
        let method = v["method"].as_str().map(String::from);
        let id = v.get("id").cloned();
        match (method, id) {
            // Request from the server: answer so it never waits.
            (Some(m), Some(id)) => {
                let result = match m.as_str() {
                    "workspace/configuration" => {
                        let n = v["params"]["items"].as_array().map(|a| a.len()).unwrap_or(0);
                        Value::Array(vec![Value::Null; n])
                    }
                    "workspace/workspaceFolders" => Value::Array(vec![]),
                    _ => Value::Null,
                };
                let _ = self.proc.send(&json!({"jsonrpc": "2.0", "id": id, "result": result}));
            }
            (Some(m), None) => match m.as_str() {
                "textDocument/publishDiagnostics" => {
                    let p = &v["params"];
                    let path = uri_to_path(p["uri"].as_str().unwrap_or(""));
                    let diagnostics = p["diagnostics"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .map(|d| Diagnostic {
                                    range: range(&d["range"]),
                                    severity: match d["severity"].as_u64() {
                                        Some(2) => Severity::Warning,
                                        Some(3) => Severity::Information,
                                        Some(4) => Severity::Hint,
                                        _ => Severity::Error,
                                    },
                                    message: d["message"].as_str().unwrap_or("").to_string(),
                                    source: d["source"].as_str().unwrap_or("").to_string(),
                                    code: match &d["code"] {
                                        Value::String(s) => s.clone(),
                                        Value::Number(n) => n.to_string(),
                                        _ => String::new(),
                                    },
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    out.push(LspEvent::Diagnostics { path, diagnostics });
                }
                "window/logMessage" | "window/showMessage" => {
                    out.push(LspEvent::Log(format!("[{}] {}", self.server_name, v["params"]["message"].as_str().unwrap_or(""))))
                }
                "$/progress" => {
                    let val = &v["params"]["value"];
                    let t = [val["title"].as_str(), val["message"].as_str()].into_iter().flatten().collect::<Vec<_>>().join(" ");
                    if val["kind"] == "end" {
                        out.push(LspEvent::Progress(String::new()));
                    } else if !t.is_empty() {
                        out.push(LspEvent::Progress(t));
                    }
                }
                _ => {}
            },
            (None, Some(id)) => {
                let Some(id) = id.as_i64() else { return };
                let Some(p) = self.pending.remove(&id) else { return };
                let r = &v["result"];
                if let Some(err) = v.get("error") {
                    out.push(LspEvent::Log(format!("[{}] error: {}", self.server_name, err["message"].as_str().unwrap_or(""))));
                    return;
                }
                match p {
                    Pending::Initialize => {
                        self.capabilities = r["capabilities"].clone();
                        self.initialized = true;
                        let _ = self.proc.send(&json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}));
                        for m in std::mem::take(&mut self.queue) {
                            let _ = self.proc.send(&m);
                        }
                        let name = r["serverInfo"]["name"].as_str().unwrap_or(&self.server_name).to_string();
                        out.push(LspEvent::Ready { server: name });
                    }
                    Pending::Hover(path) => {
                        let text = parse_markup(&r["contents"]);
                        out.push(LspEvent::Hover { path, text });
                    }
                    Pending::Completion(path) => {
                        let arr = if r.is_array() { r.clone() } else { r["items"].clone() };
                        let items = arr
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .map(|it| {
                                        let label = it["label"].as_str().unwrap_or("").to_string();
                                        let te = &it["textEdit"];
                                        let (insert_text, range_v) = if te.is_object() {
                                            let rr = if te.get("range").is_some() { &te["range"] } else { &te["replace"] };
                                            (te["newText"].as_str().unwrap_or(&label).to_string(), Some(range(rr)))
                                        } else {
                                            (it["insertText"].as_str().unwrap_or(&label).to_string(), None)
                                        };
                                        CompletionItem {
                                            kind: it["kind"].as_u64().unwrap_or(1),
                                            detail: it["detail"].as_str().unwrap_or("").to_string(),
                                            sort_text: it["sortText"].as_str().unwrap_or(&label).to_string(),
                                            filter_text: it["filterText"].as_str().unwrap_or(&label).to_string(),
                                            insert_text,
                                            range: range_v,
                                            label,
                                        }
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        out.push(LspEvent::Completion { path, items });
                    }
                    Pending::Definition => out.push(LspEvent::Definition(locations(r))),
                    Pending::References => out.push(LspEvent::References(locations(r))),
                    Pending::Format(path) => out.push(LspEvent::Edits { path, edits: text_edits(r) }),
                    Pending::Rename => {
                        let mut v = Vec::new();
                        if let Some(ch) = r["changes"].as_object() {
                            for (uri, edits) in ch {
                                v.push((uri_to_path(uri), text_edits(edits)));
                            }
                        }
                        if let Some(dc) = r["documentChanges"].as_array() {
                            for d in dc {
                                if let Some(uri) = d["textDocument"]["uri"].as_str() {
                                    v.push((uri_to_path(uri), text_edits(&d["edits"])));
                                }
                            }
                        }
                        out.push(LspEvent::WorkspaceEdit(v));
                    }
                    Pending::Symbols(path) => {
                        let mut symbols = Vec::new();
                        fn walk(a: &Value, d: usize, out: &mut Vec<Symbol>) {
                            for s in a.as_array().into_iter().flatten() {
                                let r = if s.get("selectionRange").is_some() { &s["selectionRange"] } else { &s["location"]["range"] };
                                out.push(Symbol {
                                    name: s["name"].as_str().unwrap_or("").into(),
                                    kind: s["kind"].as_u64().unwrap_or(0),
                                    range: range(r),
                                    depth: d,
                                });
                                walk(&s["children"], d + 1, out);
                            }
                        }
                        walk(r, 0, &mut symbols);
                        out.push(LspEvent::Symbols { path, symbols });
                    }
                    Pending::Shutdown => {
                        let _ = self.proc.send(&json!({"jsonrpc": "2.0", "method": "exit"}));
                    }
                }
            }
            _ => {}
        }
    }
}

/// VS Code's completion item kinds, as short labels for the suggest list.
pub fn completion_kind_label(kind: u64) -> &'static str {
    match kind {
        2 => "method",
        3 => "fn",
        4 => "ctor",
        5 => "field",
        6 => "var",
        7 => "class",
        8 => "interface",
        9 => "module",
        10 => "property",
        13 => "enum",
        14 => "keyword",
        15 => "snippet",
        20 => "member",
        21 => "const",
        22 => "struct",
        _ => "text",
    }
}
