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
    /// The diagnostic as the server sent it, handed back when asking for code actions.
    pub raw: Value,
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
    /// `insert_text` uses snippet syntax (`$1`, `${1:x}`), expanded when accepted.
    pub snippet: bool,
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

/// A quick fix or refactoring offered for a range.
#[derive(Clone, Debug)]
pub struct CodeAction {
    pub title: String,
    pub kind: String,
    pub preferred: bool,
    /// Edits to apply, if the server sent them with the action.
    pub edit: Vec<(PathBuf, Vec<TextEdit>)>,
    /// A command to run on the server after (or instead of) the edit.
    pub command: Option<Value>,
    /// The raw action, for `codeAction/resolve` when it came without an edit.
    pub raw: Value,
}

#[derive(Clone, Debug)]
pub struct SignatureHelp {
    pub label: String,
    /// Character range of the active parameter inside `label`.
    pub active: Option<(usize, usize)>,
    pub doc: String,
}

#[derive(Clone, Debug)]
pub struct InlayHint {
    pub line: usize,
    pub col16: usize,
    pub label: String,
    pub pad_left: bool,
    pub pad_right: bool,
}

/// Edits of a `WorkspaceEdit` (`changes` and `documentChanges`).
pub fn workspace_edit(r: &Value) -> Vec<(PathBuf, Vec<TextEdit>)> {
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
    v
}

/// `prepareRename` answers with a Range, `{range, placeholder}`, `{defaultBehavior}` or null.
pub fn prepare_rename(r: &Value) -> Option<(Range, Option<String>)> {
    if r.is_null() {
        return None;
    }
    if r.get("start").is_some() {
        return Some((range(r), None));
    }
    if r.get("range").is_some() {
        return Some((range(&r["range"]), r["placeholder"].as_str().map(String::from)));
    }
    // `defaultBehavior: true`: the client picks the word under the cursor.
    r["defaultBehavior"].as_bool().filter(|b| *b).map(|_| (Range { start: (usize::MAX, 0), end: (usize::MAX, 0) }, None))
}

fn code_action(a: &Value) -> CodeAction {
    // A bare Command has `command` as a string; a CodeAction has it as an object.
    let command = if a["command"].is_string() { Some(a.clone()) } else { a.get("command").filter(|c| c.is_object()).cloned() };
    CodeAction {
        title: a["title"].as_str().unwrap_or("").to_string(),
        kind: a["kind"].as_str().unwrap_or("").to_string(),
        preferred: a["isPreferred"].as_bool().unwrap_or(false),
        edit: workspace_edit(&a["edit"]),
        command,
        raw: a.clone(),
    }
}

fn signature_help(r: &Value) -> Option<SignatureHelp> {
    let sigs = r["signatures"].as_array()?;
    let s = sigs.get(r["activeSignature"].as_u64().unwrap_or(0) as usize).or(sigs.first())?;
    let label = s["label"].as_str().unwrap_or("").to_string();
    let ap = s["activeParameter"].as_u64().or(r["activeParameter"].as_u64()).unwrap_or(0) as usize;
    let active = s["parameters"].as_array().and_then(|ps| ps.get(ap)).and_then(|p| match &p["label"] {
        Value::String(n) => label.find(n.as_str()).map(|i| {
            let start = label[..i].chars().count();
            (start, start + n.chars().count())
        }),
        Value::Array(a) => {
            // UTF-16 offsets; fine for the ASCII signatures servers send.
            Some((a.first()?.as_u64()? as usize, a.get(1)?.as_u64()? as usize))
        }
        _ => None,
    });
    let doc = parse_markup(&s["documentation"]);
    Some(SignatureHelp { label, active, doc })
}

fn inlay_hints(r: &Value) -> Vec<InlayHint> {
    r.as_array()
        .map(|a| {
            a.iter()
                .map(|h| InlayHint {
                    line: h["position"]["line"].as_u64().unwrap_or(0) as usize,
                    col16: h["position"]["character"].as_u64().unwrap_or(0) as usize,
                    label: match &h["label"] {
                        Value::String(s) => s.clone(),
                        Value::Array(parts) => parts.iter().filter_map(|p| p["value"].as_str()).collect(),
                        _ => String::new(),
                    },
                    pad_left: h["paddingLeft"].as_bool().unwrap_or(false),
                    pad_right: h["paddingRight"].as_bool().unwrap_or(false),
                })
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Debug)]
pub enum LspEvent {
    CodeActions {
        path: PathBuf,
        actions: Vec<CodeAction>,
        /// Asked in the background for the light bulb, not by the person.
        silent: bool,
    },
    /// Result of `textDocument/prepareRename`: where the symbol is and what to suggest;
    /// `None` when nothing here can be renamed.
    PrepareRename {
        path: PathBuf,
        result: Option<(Range, Option<String>)>,
    },
    /// The edits a rename would make, shown before they are applied.
    RenameEdit(Vec<(PathBuf, Vec<TextEdit>)>),
    /// An action resolved with its edit, ready to apply.
    ResolvedAction(CodeAction),
    SignatureHelp(Option<SignatureHelp>),
    InlayHints {
        path: PathBuf,
        hints: Vec<InlayHint>,
    },
    Highlights {
        path: PathBuf,
        ranges: Vec<Range>,
    },
    Ready {
        server: String,
    },
    Diagnostics {
        path: PathBuf,
        diagnostics: Vec<Diagnostic>,
    },
    Hover {
        path: PathBuf,
        text: String,
    },
    Completion {
        path: PathBuf,
        items: Vec<CompletionItem>,
    },
    Definition(Vec<Location>),
    References(Vec<Location>),
    Edits {
        path: PathBuf,
        edits: Vec<TextEdit>,
    },
    WorkspaceEdit(Vec<(PathBuf, Vec<TextEdit>)>),
    Symbols {
        path: PathBuf,
        symbols: Vec<Symbol>,
    },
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
    CodeActions(PathBuf, bool),
    PrepareRename(PathBuf),
    Resolve,
    Signature,
    Inlay(PathBuf),
    Highlight(PathBuf),
    Command,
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
                    "completion": {"completionItem": {"snippetSupport": true, "documentationFormat": ["markdown", "plaintext"]}},
                    "definition": {"linkSupport": true},
                    "references": {},
                    "formatting": {},
                    "rename": {"prepareSupport": true},
                    "documentSymbol": {"hierarchicalDocumentSymbolSupport": true},
                    "publishDiagnostics": {"relatedInformation": false},
                    "codeAction": {
                        "codeActionLiteralSupport": {"codeActionKind": {"valueSet": ["", "quickfix", "refactor", "refactor.extract", "refactor.inline", "refactor.rewrite", "source", "source.organizeImports"]}},
                        "isPreferredSupport": true,
                        "resolveSupport": {"properties": ["edit"]}
                    },
                    "signatureHelp": {"signatureInformation": {"documentationFormat": ["markdown", "plaintext"], "parameterInformation": {"labelOffsetSupport": true}, "activeParameterSupport": true}},
                    "inlayHint": {},
                    "documentHighlight": {}
                },
                "workspace": {"configuration": true, "workspaceFolders": true, "applyEdit": true, "executeCommand": {}, "workspaceEdit": {"documentChanges": true}},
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
    /// Asks whether the symbol at a position can be renamed, and its range.
    pub fn prepare_rename(&mut self, path: &Path, line: usize, col16: usize) {
        self.request("textDocument/prepareRename", Self::pos(path, line, col16), Pending::PrepareRename(path.to_path_buf()));
    }
    pub fn document_symbols(&mut self, path: &Path) {
        self.request("textDocument/documentSymbol", json!({"textDocument": {"uri": path_to_uri(path)}}), Pending::Symbols(path.to_path_buf()));
    }

    /// Quick fixes and refactorings for a range, given the diagnostics that touch it.
    pub fn code_actions(&mut self, path: &Path, start: (usize, usize), end: (usize, usize), diagnostics: Value, silent: bool) {
        let p = json!({
            "textDocument": {"uri": path_to_uri(path)},
            "range": {"start": {"line": start.0, "character": start.1}, "end": {"line": end.0, "character": end.1}},
            "context": {"diagnostics": diagnostics}
        });
        self.request("textDocument/codeAction", p, Pending::CodeActions(path.to_path_buf(), silent));
    }
    /// Fills in the edit of an action that came without one.
    pub fn resolve_code_action(&mut self, raw: &Value) {
        self.request("codeAction/resolve", raw.clone(), Pending::Resolve);
    }
    pub fn execute_command(&mut self, cmd: &Value) {
        let p = json!({"command": cmd["command"], "arguments": cmd.get("arguments").cloned().unwrap_or(json!([]))});
        self.request("workspace/executeCommand", p, Pending::Command);
    }
    pub fn signature_help(&mut self, path: &Path, line: usize, col16: usize) {
        self.request("textDocument/signatureHelp", Self::pos(path, line, col16), Pending::Signature);
    }
    /// Hints for lines `first..=last`; `last_len16` is the UTF-16 length of line `last` (the
    /// range must end inside the document, or servers reject it).
    pub fn inlay_hints(&mut self, path: &Path, first: usize, last: usize, last_len16: usize) {
        let p = json!({"textDocument": {"uri": path_to_uri(path)}, "range": {"start": {"line": first, "character": 0}, "end": {"line": last, "character": last_len16}}});
        self.request("textDocument/inlayHint", p, Pending::Inlay(path.to_path_buf()));
    }
    pub fn document_highlight(&mut self, path: &Path, line: usize, col16: usize) {
        self.request("textDocument/documentHighlight", Self::pos(path, line, col16), Pending::Highlight(path.to_path_buf()));
    }
    /// True if the server checks a position before renaming (`renameProvider.prepareProvider`).
    pub fn supports_prepare_rename(&self) -> bool {
        self.capabilities["renameProvider"]["prepareProvider"] == Value::Bool(true)
    }

    /// True if the server said it supports `cap` (a key of its capabilities).
    pub fn supports(&self, cap: &str) -> bool {
        let v = &self.capabilities[cap];
        !(v.is_null() || *v == Value::Bool(false))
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
                    "workspace/applyEdit" => {
                        out.push(LspEvent::WorkspaceEdit(workspace_edit(&v["params"]["edit"])));
                        json!({"applied": true})
                    }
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
                                    raw: d.clone(),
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
                                            snippet: it["insertTextFormat"].as_u64() == Some(2),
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
                    Pending::Rename => out.push(LspEvent::RenameEdit(workspace_edit(r))),
                    Pending::PrepareRename(path) => out.push(LspEvent::PrepareRename { path, result: prepare_rename(r) }),
                    Pending::CodeActions(path, silent) => {
                        let actions = r.as_array().map(|a| a.iter().map(code_action).collect()).unwrap_or_default();
                        out.push(LspEvent::CodeActions { path, actions, silent });
                    }
                    Pending::Resolve => out.push(LspEvent::ResolvedAction(code_action(r))),
                    Pending::Signature => out.push(LspEvent::SignatureHelp(signature_help(r))),
                    Pending::Inlay(path) => out.push(LspEvent::InlayHints { path, hints: inlay_hints(r) }),
                    Pending::Highlight(path) => {
                        let ranges = r.as_array().map(|a| a.iter().map(|h| range(&h["range"])).collect()).unwrap_or_default();
                        out.push(LspEvent::Highlights { path, ranges });
                    }
                    Pending::Command => {}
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepare_rename_shapes() {
        let r = json!({"start": {"line": 2, "character": 4}, "end": {"line": 2, "character": 9}});
        assert_eq!(prepare_rename(&r).map(|(r, p)| (r.start, r.end, p)), Some(((2, 4), (2, 9), None)));
        let r = json!({"range": {"start": {"line": 1, "character": 0}, "end": {"line": 1, "character": 3}}, "placeholder": "abc"});
        assert_eq!(prepare_rename(&r).map(|(r, p)| (r.start, p)), Some(((1, 0), Some("abc".into()))));
        assert_eq!(prepare_rename(&json!({"defaultBehavior": true})).map(|(r, _)| r.start.0), Some(usize::MAX));
        assert!(prepare_rename(&Value::Null).is_none());
    }

    #[test]
    fn parses_signature_help_and_actions() {
        let r =
            json!({"signatures": [{"label": "fn add(a: i32, b: i32) -> i32", "parameters": [{"label": "a: i32"}, {"label": "b: i32"}]}], "activeParameter": 1});
        let s = signature_help(&r).unwrap();
        assert_eq!(&s.label[s.active.unwrap().0..s.active.unwrap().1], "b: i32");
        let a = code_action(
            &json!({"title": "Import", "kind": "quickfix", "isPreferred": true, "edit": {"changes": {"file:///tmp/a.rs": [{"range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 0}}, "newText": "use x;\n"}]}}}),
        );
        assert!(a.preferred);
        assert_eq!(a.edit.len(), 1);
        assert!(a.command.is_none());
        let c = code_action(&json!({"title": "Run", "command": "rust-analyzer.run"}));
        assert!(c.command.is_some());
        let h = inlay_hints(&json!([{"position": {"line": 2, "character": 5}, "label": [{"value": ": "}, {"value": "i32"}]}]));
        assert_eq!(h[0].label, ": i32");
    }
}
