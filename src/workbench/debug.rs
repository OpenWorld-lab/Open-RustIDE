//! Run and Debug: breakpoints, launch.json configurations, the debug session and its
//! views' data (VS Code `debugService.ts`, `debugModel.ts`, `debugConfigurationManager`).

use super::{Action, PanelView, Severity, Workbench};
use rustide_config::jsonc;
use rustide_dap::{DapClient, DapEvent, Scope, StackFrame, State, Variable};
use rustide_text::Position;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct DebugState {
    pub client: Option<DapClient>,
    pub breakpoints: BTreeMap<PathBuf, BTreeSet<usize>>,
    pub verified: HashMap<PathBuf, Vec<(usize, bool)>>,
    pub configs: Vec<Value>,
    pub selected: usize,
    pub threads: Vec<(i64, String)>,
    pub frames: Vec<StackFrame>,
    pub current_frame: usize,
    pub scopes: Vec<Scope>,
    pub variables: HashMap<i64, Vec<Variable>>,
    pub expanded: HashSet<i64>,
    pub console: Vec<(String, String)>,
    pub repl_input: String,
    pub stop_reason: String,
    pub launch_error: Option<String>,
}

impl DebugState {
    pub fn active(&self) -> bool {
        self.client.as_ref().map(|c| c.state != State::Ended).unwrap_or(false)
    }

    pub fn stopped(&self) -> bool {
        self.client.as_ref().map(|c| c.state == State::Stopped).unwrap_or(false)
    }

    pub fn current_location(&self) -> Option<(PathBuf, usize)> {
        if !self.stopped() {
            return None;
        }
        let f = self.frames.get(self.current_frame)?;
        Some((f.path.clone()?, f.line))
    }

    pub fn load_launch(&mut self, folder: &Path) {
        self.configs.clear();
        if let Ok(t) = std::fs::read_to_string(folder.join(".vscode").join("launch.json")) {
            if let Ok(v) = jsonc::parse(&t) {
                self.configs = v["configurations"].as_array().cloned().unwrap_or_default();
            }
        }
        self.selected = self.selected.min(self.configs.len().saturating_sub(1));
    }

    pub fn poll(&mut self) -> Vec<DapEvent> {
        match self.client.as_mut() {
            Some(c) => c.poll(),
            None => Vec::new(),
        }
    }
}

/// A launch configuration for the active file when there is no launch.json
/// (VS Code asks a debugger extension for one; these follow the usual adapters).
pub fn default_config(lang: &str, file: &Path, folder: &Path) -> Option<Value> {
    Some(match lang {
        "python" => {
            json!({"type": "debugpy", "request": "launch", "name": "Python: Current File", "program": file, "console": "internalConsole", "cwd": folder})
        }
        "javascript" | "typescript" => json!({"type": "node", "request": "launch", "name": "Node: Current File", "program": file, "cwd": folder}),
        "rust" | "c" | "cpp" => {
            let name = folder.file_name()?.to_string_lossy().into_owned();
            let exe = folder.join("target").join("debug").join(if cfg!(windows) { format!("{name}.exe") } else { name });
            json!({"type": "lldb", "request": "launch", "name": "Depurar executável", "program": exe, "cwd": folder, "stopOnEntry": false})
        }
        _ => return None,
    })
}

pub const LAUNCH_TEMPLATE: &str = r#"{
    // Use IntelliSense to learn about possible attributes.
    // Debug adapters are configured in the "debug.adapters" setting by "type".
    "version": "0.2.0",
    "configurations": [
        {
            "type": "lldb",
            "request": "launch",
            "name": "Depurar executável",
            "program": "${workspaceFolder}/target/debug/${workspaceFolderBasename}",
            "args": [],
            "cwd": "${workspaceFolder}"
        },
        {
            "type": "debugpy",
            "request": "launch",
            "name": "Python: Current File",
            "program": "${file}",
            "console": "internalConsole"
        }
    ]
}
"#;

impl Workbench {
    pub fn toggle_breakpoint(&mut self, path: &Path, line: usize) {
        let set = self.debug.breakpoints.entry(path.to_path_buf()).or_default();
        if !set.remove(&line) {
            set.insert(line);
        }
        let lines: Vec<usize> = set.iter().copied().collect();
        if set.is_empty() {
            self.debug.breakpoints.remove(path);
        }
        if let Some(c) = self.debug.client.as_mut() {
            c.set_breakpoints(path, &lines);
        }
    }

    pub fn start_debugging(&mut self, config: Option<Value>) {
        if self.debug.active() {
            if let Some(c) = self.debug.client.as_mut() {
                if c.state == State::Stopped {
                    c.continue_();
                }
            }
            return;
        }
        let Some(folder) = self.folder.clone() else {
            self.notify(Severity::Info, "Abra uma pasta para depurar.");
            return;
        };
        let file = self.active_doc_id().and_then(|id| self.docs.get(&id)).and_then(|d| d.path.clone());
        let lang = self.active_doc_id().and_then(|id| self.docs.get(&id)).map(|d| d.language.clone()).unwrap_or_default();
        let cfg =
            config.or_else(|| self.debug.configs.get(self.debug.selected).cloned()).or_else(|| file.as_ref().and_then(|f| default_config(&lang, f, &folder)));
        let Some(cfg) = cfg else {
            self.notify(Severity::Info, "Nenhuma configuração de depuração. Use 'criar um launch.json' em Rodar e depurar.");
            return;
        };
        let cfg = rustide_dap::substitute(&cfg, &folder, file.as_deref());
        let ty = cfg["type"].as_str().unwrap_or("").to_string();
        let adapters = self.settings.get("debug.adapters");
        let mut cmd: Vec<String> =
            adapters.get(&ty).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        if ty == "lldb" && !cmd.is_empty() && rustide_rpc::which(&cmd[0]).is_none() {
            for alt in ["lldb-dap", "lldb-vscode", "codelldb"] {
                if rustide_rpc::which(alt).is_some() {
                    cmd = vec![alt.to_string()];
                    break;
                }
            }
        }
        if cmd.is_empty() || (rustide_rpc::which(&cmd[0]).is_none() && !Path::new(&cmd[0]).exists()) {
            let msg = format!("Não há adaptador de depuração para '{ty}'. Instale um (por exemplo lldb-dap ou debugpy) e indique-o em \"debug.adapters\".");
            self.debug.launch_error = Some(msg.clone());
            self.debug.console.push(("stderr".into(), msg.clone() + "\n"));
            self.notify(Severity::Error, &msg);
            return;
        }
        let bps: BTreeMap<PathBuf, Vec<usize>> = self.debug.breakpoints.iter().map(|(p, s)| (p.clone(), s.iter().copied().collect())).collect();
        match DapClient::start(&cmd, cfg.clone(), &folder, bps) {
            Ok(c) => {
                self.debug.client = Some(c);
                self.debug.launch_error = None;
                self.debug.frames.clear();
                self.debug.variables.clear();
                self.debug.console.push(("console".into(), format!("Iniciando '{}' com {}\n", cfg["name"].as_str().unwrap_or(&ty), cmd.join(" "))));
                self.view = super::View::Debug;
                self.sidebar_visible = true;
                self.panel_visible = true;
                self.panel_view = PanelView::DebugConsole;
            }
            Err(e) => self.notify(Severity::Error, &format!("Não deu para iniciar o adaptador de depuração '{}': {e}", cmd.join(" "))),
        }
    }

    pub fn on_debug_event(&mut self, e: DapEvent) {
        match e {
            DapEvent::Initialized => {}
            DapEvent::Stopped { reason, description, .. } => {
                self.debug.stop_reason = if description.is_empty() { reason } else { description };
                self.debug.current_frame = 0;
                self.debug.variables.clear();
            }
            DapEvent::Continued => self.debug.frames.clear(),
            DapEvent::Output { category, text } => {
                if category != "telemetry" {
                    self.debug.console.push((category, text));
                }
            }
            DapEvent::Threads(t) => self.debug.threads = t,
            DapEvent::StackTrace { frames, .. } => {
                if let Some(f) = frames.first() {
                    if let Some(p) = &f.path {
                        self.actions.push(Action::Open { path: p.clone(), pos: Some(Position::new(f.line, f.column)), preview: false });
                    }
                }
                self.debug.frames = frames;
            }
            DapEvent::Scopes { scopes, .. } => self.debug.scopes = scopes,
            DapEvent::Variables { reference, variables } => {
                self.debug.variables.insert(reference, variables);
            }
            DapEvent::Evaluate { expression, result } => self.debug.console.push(("repl".into(), format!("> {expression}\n{result}\n"))),
            DapEvent::BreakpointsVerified { path, lines } => {
                self.debug.verified.insert(path, lines);
            }
            DapEvent::Terminated | DapEvent::Exited(_) => {
                if let DapEvent::Exited(code) = e {
                    self.debug.console.push(("console".into(), format!("O processo terminou com o código {code}\n")));
                }
                if let Some(c) = self.debug.client.as_mut() {
                    c.state = State::Ended;
                }
                self.debug.frames.clear();
            }
            DapEvent::Error(m) => {
                self.debug.console.push(("stderr".into(), m.clone() + "\n"));
                self.log("Depurar", &m);
            }
        }
    }

    pub fn select_frame(&mut self, i: usize) {
        self.debug.current_frame = i;
        if let Some(f) = self.debug.frames.get(i).cloned() {
            if let Some(c) = self.debug.client.as_mut() {
                c.scopes(f.id);
            }
            if let Some(p) = f.path {
                self.actions.push(Action::Open { path: p, pos: Some(Position::new(f.line, f.column)), preview: false });
            }
        }
    }
}
