//! Keybindings: VS Code's notation (`ctrl+shift+p`, chords like `ctrl+k ctrl+s`),
//! the default table, user overrides from keybindings.json (a `-command` entry removes a
//! default) and `when` clauses over context keys (`editorTextFocus && !inputFocus`).

use crate::jsonc;
use std::collections::HashSet;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct KeyCombo {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
    pub key: String,
}

impl KeyCombo {
    pub fn parse(s: &str) -> Option<KeyCombo> {
        let mut k = KeyCombo::default();
        for part in s.trim().to_lowercase().split('+') {
            match part {
                "ctrl" => k.ctrl = true,
                "shift" => k.shift = true,
                "alt" => k.alt = true,
                "cmd" | "meta" | "win" => k.meta = true,
                "" => k.key = "+".into(),
                p => k.key = p.to_string(),
            }
        }
        if k.key.is_empty() {
            None
        } else {
            Some(k)
        }
    }

    pub fn label(&self) -> String {
        let mut v = Vec::new();
        if self.ctrl {
            v.push("Ctrl".to_string());
        }
        if self.shift {
            v.push("Shift".to_string());
        }
        if self.alt {
            v.push("Alt".to_string());
        }
        if self.meta {
            v.push(if cfg!(target_os = "macos") { "Cmd".into() } else { "Win".into() });
        }
        let mut key = self.key.clone();
        if let Some(f) = key.get(..1) {
            key = f.to_uppercase() + &key[1..];
        }
        v.push(key);
        v.join("+")
    }
}

#[derive(Clone, Debug)]
pub struct Binding {
    pub keys: Vec<KeyCombo>,
    pub command: String,
    pub when: Option<String>,
    pub args: Option<serde_json::Value>,
    pub source: &'static str,
}

/// Evaluates a `when` clause: `a && b`, `a || b`, `!a`, `key == value`, `key != value`.
pub fn eval_when(expr: &str, ctx: &dyn Fn(&str) -> Option<String>) -> bool {
    expr.split("||").any(|conj| {
        conj.split("&&").all(|term| {
            let t = term.trim();
            if t.is_empty() {
                return true;
            }
            if let Some((a, b)) = t.split_once("!=") {
                return ctx(a.trim()).unwrap_or_default() != b.trim().trim_matches('\'');
            }
            if let Some((a, b)) = t.split_once("==") {
                return ctx(a.trim()).unwrap_or_default() == b.trim().trim_matches('\'');
            }
            if let Some(n) = t.strip_prefix('!') {
                let v = ctx(n.trim());
                return v.is_none() || v.as_deref() == Some("false");
            }
            let v = ctx(t);
            v.is_some() && v.as_deref() != Some("false")
        })
    })
}

/// VS Code's default Windows/Linux bindings for the commands Open RustIDE implements
/// (macOS uses cmd where VS Code does).
pub const DEFAULTS: &[(&str, &str, Option<&str>)] = &[
    ("ctrl+shift+p", "workbench.action.showCommands", None),
    ("f1", "workbench.action.showCommands", None),
    ("ctrl+p", "workbench.action.quickOpen", None),
    ("ctrl+g", "workbench.action.gotoLine", None),
    ("ctrl+shift+o", "workbench.action.gotoSymbol", None),
    ("ctrl+n", "workbench.action.files.newUntitledFile", None),
    ("ctrl+o", "workbench.action.files.openFile", None),
    ("ctrl+k ctrl+o", "workbench.action.files.openFolder", None),
    ("ctrl+s", "workbench.action.files.save", None),
    ("ctrl+shift+s", "workbench.action.files.saveAs", None),
    ("ctrl+k s", "workbench.action.files.saveAll", None),
    ("ctrl+w", "workbench.action.closeActiveEditor", None),
    ("ctrl+f4", "workbench.action.closeActiveEditor", None),
    ("ctrl+shift+t", "workbench.action.reopenClosedEditor", None),
    ("alt+left", "workbench.action.navigateBack", None),
    ("alt+right", "workbench.action.navigateForward", None),
    ("ctrl+tab", "workbench.action.nextEditor", None),
    ("ctrl+pagedown", "workbench.action.nextEditor", None),
    ("ctrl+shift+tab", "workbench.action.previousEditor", None),
    ("ctrl+pageup", "workbench.action.previousEditor", None),
    ("ctrl+\\", "workbench.action.splitEditor", None),
    ("ctrl+b", "workbench.action.toggleSidebarVisibility", None),
    ("ctrl+j", "workbench.action.togglePanel", None),
    ("ctrl+`", "workbench.action.terminal.toggleTerminal", None),
    ("ctrl+shift+`", "workbench.action.terminal.new", None),
    ("ctrl+shift+e", "workbench.view.explorer", None),
    ("ctrl+shift+f", "workbench.view.search", None),
    ("ctrl+shift+g", "workbench.view.scm", None),
    ("ctrl+shift+d", "workbench.view.debug", None),
    ("ctrl+shift+x", "workbench.view.extensions", None),
    ("ctrl+shift+m", "workbench.actions.view.problems", None),
    ("ctrl+shift+u", "workbench.action.output.toggleOutput", None),
    ("ctrl+,", "workbench.action.openSettings", None),
    ("ctrl+k ctrl+s", "workbench.action.openGlobalKeybindings", None),
    ("ctrl+k ctrl+t", "workbench.action.selectTheme", None),
    ("ctrl+=", "workbench.action.zoomIn", None),
    ("ctrl+-", "workbench.action.zoomOut", None),
    ("ctrl+numpad0", "workbench.action.zoomReset", None),
    ("ctrl+f", "actions.find", None),
    ("ctrl+h", "editor.action.startFindReplaceAction", None),
    ("f3", "editor.action.nextMatchFindAction", None),
    ("enter", "editor.action.nextMatchFindAction", Some("findInputFocussed")),
    ("shift+f3", "editor.action.previousMatchFindAction", None),
    ("escape", "closeFindWidget", Some("findWidgetVisible")),
    ("ctrl+z", "undo", Some("editorTextFocus")),
    ("ctrl+y", "redo", Some("editorTextFocus")),
    ("ctrl+shift+z", "redo", Some("editorTextFocus")),
    ("ctrl+a", "editor.action.selectAll", Some("editorTextFocus")),
    ("ctrl+l", "expandLineSelection", Some("editorTextFocus")),
    ("ctrl+d", "editor.action.addSelectionToNextFindMatch", Some("editorTextFocus")),
    ("ctrl+alt+up", "editor.action.insertCursorAbove", Some("editorTextFocus")),
    ("ctrl+alt+down", "editor.action.insertCursorBelow", Some("editorTextFocus")),
    ("alt+up", "editor.action.moveLinesUpAction", Some("editorTextFocus")),
    ("alt+down", "editor.action.moveLinesDownAction", Some("editorTextFocus")),
    ("shift+alt+up", "editor.action.copyLinesUpAction", Some("editorTextFocus")),
    ("shift+alt+down", "editor.action.copyLinesDownAction", Some("editorTextFocus")),
    ("ctrl+shift+k", "editor.action.deleteLines", Some("editorTextFocus")),
    ("ctrl+/", "editor.action.commentLine", Some("editorTextFocus")),
    ("ctrl+]", "editor.action.indentLines", Some("editorTextFocus")),
    ("ctrl+[", "editor.action.outdentLines", Some("editorTextFocus")),
    ("shift+tab", "outdent", Some("editorTextFocus")),
    ("ctrl+space", "editor.action.triggerSuggest", Some("editorTextFocus")),
    ("ctrl+k ctrl+i", "editor.action.showHover", Some("editorTextFocus")),
    ("f12", "editor.action.revealDefinition", Some("editorTextFocus")),
    ("shift+f12", "editor.action.goToReferences", Some("editorTextFocus")),
    ("f2", "editor.action.rename", Some("editorTextFocus")),
    ("shift+alt+f", "editor.action.formatDocument", Some("editorTextFocus")),
    ("ctrl+.", "editor.action.quickFix", Some("editorTextFocus")),
    ("ctrl+shift+space", "editor.action.triggerParameterHints", Some("editorTextFocus")),
    ("f8", "editor.action.marker.next", None),
    ("shift+f8", "editor.action.marker.prev", None),
    ("f5", "workbench.action.debug.start", Some("!inDebugMode")),
    ("f5", "workbench.action.debug.continue", Some("inDebugMode")),
    ("shift+f5", "workbench.action.debug.stop", Some("inDebugMode")),
    ("f9", "editor.debug.action.toggleBreakpoint", Some("editorTextFocus")),
    ("f10", "workbench.action.debug.stepOver", Some("inDebugMode")),
    ("f11", "workbench.action.debug.stepInto", Some("inDebugMode")),
    ("shift+f11", "workbench.action.debug.stepOut", Some("inDebugMode")),
    ("ctrl+enter", "git.commit", Some("scmInputFocus")),
];

pub struct Keybindings {
    pub bindings: Vec<Binding>,
    pub errors: Vec<String>,
}

fn parse_keys(s: &str) -> Option<Vec<KeyCombo>> {
    let v: Option<Vec<KeyCombo>> = s.split_whitespace().map(KeyCombo::parse).collect();
    v.filter(|v| !v.is_empty())
}

impl Keybindings {
    pub fn load(user_file: &Path) -> Self {
        let mut bindings: Vec<Binding> = DEFAULTS
            .iter()
            .filter_map(|(k, c, w)| {
                let mut keys = parse_keys(k)?;
                if cfg!(target_os = "macos") {
                    for kc in &mut keys {
                        if kc.ctrl {
                            kc.ctrl = false;
                            kc.meta = true;
                        }
                    }
                }
                Some(Binding { keys, command: c.to_string(), when: w.map(String::from), args: None, source: "default" })
            })
            .collect();
        let mut errors = Vec::new();
        if let Ok(text) = std::fs::read_to_string(user_file) {
            match jsonc::parse(&text) {
                Ok(serde_json::Value::Array(items)) => {
                    for it in items {
                        let key = it["key"].as_str().unwrap_or_default();
                        let cmd = it["command"].as_str().unwrap_or_default();
                        let when = it["when"].as_str().map(String::from);
                        let Some(keys) = parse_keys(key) else { continue };
                        if let Some(removed) = cmd.strip_prefix('-') {
                            bindings.retain(|b| !(b.command == removed && b.keys == keys));
                        } else if !cmd.is_empty() {
                            bindings.push(Binding { keys, command: cmd.into(), when, args: it.get("args").cloned(), source: "user" });
                        }
                    }
                }
                Ok(_) => errors.push("keybindings.json must be an array".into()),
                Err(e) => errors.push(format!("keybindings.json: {e}")),
            }
        }
        Keybindings { bindings, errors }
    }

    /// Resolves the pressed keys. User bindings win because later entries are checked first.
    /// Returns `Some(Ok(cmd))`, `Some(Err(()))` when `pressed` is the start of a chord, or `None`.
    pub fn resolve(&self, pressed: &[KeyCombo], ctx: &dyn Fn(&str) -> Option<String>) -> Option<Result<(String, Option<serde_json::Value>), ()>> {
        let mut partial = false;
        for b in self.bindings.iter().rev() {
            if b.keys.len() < pressed.len() || b.keys[..pressed.len()] != *pressed {
                continue;
            }
            if let Some(w) = &b.when {
                if !eval_when(w, ctx) {
                    continue;
                }
            }
            if b.keys.len() == pressed.len() {
                return Some(Ok((b.command.clone(), b.args.clone())));
            }
            partial = true;
        }
        if partial {
            Some(Err(()))
        } else {
            None
        }
    }

    /// Adds bindings extensions contribute: after the defaults, before the person's own, so
    /// `keybindings.json` still wins.
    pub fn add_contributed(&mut self, list: &[(String, String, Option<String>)]) {
        let at = self.bindings.iter().position(|b| b.source == "user").unwrap_or(self.bindings.len());
        let new: Vec<Binding> = list
            .iter()
            .filter(|(_, c, _)| !c.is_empty() && !c.starts_with('-'))
            .filter_map(|(k, c, w)| Some(Binding { keys: parse_keys(k)?, command: c.clone(), when: w.clone(), args: None, source: "extension" }))
            .collect();
        self.bindings.splice(at..at, new);
    }

    pub fn label_for(&self, command: &str) -> Option<String> {
        self.bindings.iter().rev().find(|b| b.command == command).map(|b| b.keys.iter().map(|k| k.label()).collect::<Vec<_>>().join(" "))
    }

    pub fn commands(&self) -> HashSet<String> {
        self.bindings.iter().map(|b| b.command.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contributed_bindings_sit_between_defaults_and_user() {
        let dir = std::env::temp_dir().join(format!("rustide-kb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("keybindings.json");
        std::fs::write(&f, r#"[{"key":"ctrl+alt+k","command":"meu.comando"}]"#).unwrap();
        let mut k = Keybindings::load(&f);
        k.add_contributed(&[("ctrl+alt+k".into(), "ext.comando".into(), None), ("ctrl+alt+j".into(), "ext.outro".into(), None)]);
        let none = |_: &str| None;
        let press = |s: &str| parse_keys(s).unwrap();
        assert_eq!(k.resolve(&press("ctrl+alt+k"), &none), Some(Ok(("meu.comando".into(), None))));
        assert_eq!(k.resolve(&press("ctrl+alt+j"), &none), Some(Ok(("ext.outro".into(), None))));
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn chords_and_when() {
        let kb = Keybindings::load(Path::new("does-not-exist.json"));
        let ctx = |k: &str| if k == "editorTextFocus" { Some("true".to_string()) } else { None };
        let mut ctrl_k = KeyCombo::parse("ctrl+k").unwrap();
        if cfg!(target_os = "macos") {
            ctrl_k.ctrl = false;
            ctrl_k.meta = true;
        }
        assert_eq!(kb.resolve(&[ctrl_k.clone()], &ctx), Some(Err(())));
        let f5 = KeyCombo::parse("f5").unwrap();
        assert_eq!(kb.resolve(&[f5], &ctx).unwrap().unwrap().0, "workbench.action.debug.start");
        assert!(eval_when("a && !b", &|k: &str| if k == "a" { Some("true".into()) } else { None }));
    }
}
