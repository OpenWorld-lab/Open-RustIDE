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
    /// Languages already announced with `onLanguage:`.
    languages: HashSet<String>,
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
        let Some(h) = self.ext_host.as_mut() else { return };
        // Activation by language: first time a document of a language is open.
        let langs: Vec<String> = self.docs.values().map(|d| d.language.clone()).filter(|l| !h.languages.contains(l)).collect();
        for l in langs {
            h.send(json!({"jsonrpc": "2.0", "method": "activate", "params": {"event": format!("onLanguage:{l}")}}));
            h.languages.insert(l);
        }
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
            languages: HashSet::new(),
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

    /// Runs the real host in Node with a tiny extension: it activates, registers a command,
    /// and the command's result comes back. Skipped where Node is not installed.
    #[test]
    fn host_runs_an_extension_command() {
        let Some(node) = rustide_rpc::which("node") else { return };
        let dir = std::env::temp_dir().join(format!("rustide-exthost-{}", std::process::id()));
        let ext = dir.join("ext");
        std::fs::create_dir_all(&ext).unwrap();
        std::fs::write(dir.join("host.js"), HOST_JS).unwrap();
        std::fs::write(
            ext.join("main.js"),
            "const vscode = require('vscode');\nexports.activate = (c) => { c.subscriptions.push(vscode.commands.registerCommand('t.soma', (a, b) => a + b)); };\n",
        )
        .unwrap();
        let cmd = vec![node.to_string_lossy().into_owned(), dir.join("host.js").to_string_lossy().into_owned()];
        let mut p = Process::spawn(&cmd, None).unwrap();
        p.send(&json!({"jsonrpc": "2.0", "id": 1, "method": "init", "params": {"workspaceFolders": [], "settings": {},
            "extensions": [{"id": "t.t", "path": ext, "main": ext.join("main.js"), "activationEvents": ["onStartupFinished"]}]}}))
            .unwrap();
        let mut registered = false;
        let mut answer = None;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) && answer.is_none() {
            let Ok(Incoming::Message(m)) = p.rx.recv_timeout(Duration::from_millis(200)) else { continue };
            if m["method"] == "registerCommand" && !registered {
                registered = true;
                p.send(&json!({"jsonrpc": "2.0", "id": 2, "method": "executeCommand", "params": {"command": "t.soma", "args": [2, 3]}})).unwrap();
            }
            if m["id"] == 2 {
                answer = Some(m["result"].clone());
            }
        }
        p.kill();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(registered, "the extension never registered its command");
        assert_eq!(answer, Some(json!(5)));
    }
}
