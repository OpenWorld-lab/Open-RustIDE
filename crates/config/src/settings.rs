//! Layered settings: defaults < user < workspace (`.vscode/settings.json` is read too, so a
//! folder's existing settings apply). Language overrides use VS Code's `"[rust]": {...}`.

use crate::{defaults, jsonc, paths};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct Layer {
    pub values: Map<String, Value>,
    pub overrides: Vec<(String, Map<String, Value>)>,
    pub error: Option<String>,
}

/// Flattens `{"editor": {"fontSize": 12}}` into `editor.fontSize` and splits `[lang]` blocks.
pub fn flatten(v: &Value) -> Layer {
    let mut layer = Layer::default();
    if let Value::Object(m) = v {
        for (k, val) in m {
            if k.starts_with('[') && k.ends_with(']') {
                let mut inner = Layer::default();
                flatten_into("", val, &mut inner.values);
                for lang in k[1..k.len() - 1].split("][") {
                    layer.overrides.push((lang.to_string(), inner.values.clone()));
                }
            } else {
                flatten_into(k, val, &mut layer.values);
            }
        }
    }
    layer
}

fn is_registered(key: &str) -> bool {
    defaults::registry().iter().any(|d| d.key == key)
}

fn flatten_into(prefix: &str, v: &Value, out: &mut Map<String, Value>) {
    match v {
        // Objects are nested settings unless the key itself is a registered object setting.
        Value::Object(m) if !prefix.is_empty() && is_registered(prefix) => {
            out.insert(prefix.to_string(), Value::Object(m.clone()));
        }
        Value::Object(m) => {
            for (k, val) in m {
                let key = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
                flatten_into(&key, val, out);
            }
        }
        _ => {
            out.insert(prefix.to_string(), v.clone());
        }
    }
}

pub struct Settings {
    pub defaults: Map<String, Value>,
    pub user: Layer,
    pub workspace: Layer,
    pub user_file: PathBuf,
    pub workspace_file: Option<PathBuf>,
}

impl Settings {
    pub fn load(workspace: Option<&Path>) -> Self {
        let user_file = paths::user_settings_file();
        let mut s = Settings {
            defaults: defaults::defaults_object(),
            user: Layer::default(),
            workspace: Layer::default(),
            user_file,
            workspace_file: workspace.map(|w| w.join(".vscode").join("settings.json")),
        };
        s.reload();
        s
    }

    fn read_layer(path: &Path) -> Layer {
        match std::fs::read_to_string(path) {
            Ok(text) => match jsonc::parse(&text) {
                Ok(v) => flatten(&v),
                Err(e) => Layer { error: Some(format!("{}: {e}", path.display())), ..Default::default() },
            },
            Err(_) => Layer::default(),
        }
    }

    pub fn reload(&mut self) {
        self.user = Self::read_layer(&self.user_file);
        self.workspace = self.workspace_file.as_deref().map(Self::read_layer).unwrap_or_default();
    }

    pub fn errors(&self) -> Vec<String> {
        [&self.user.error, &self.workspace.error].into_iter().flatten().cloned().collect()
    }

    /// The effective value: workspace language override > workspace > user override > user > default.
    pub fn get_for(&self, key: &str, language: Option<&str>) -> Value {
        if let Some(lang) = language {
            for layer in [&self.workspace, &self.user] {
                for (l, m) in &layer.overrides {
                    if l == lang {
                        if let Some(v) = m.get(key) {
                            return v.clone();
                        }
                    }
                }
                if let Some(v) = layer.values.get(key) {
                    return v.clone();
                }
            }
        }
        self.workspace.values.get(key).or_else(|| self.user.values.get(key)).or_else(|| self.defaults.get(key)).cloned().unwrap_or(Value::Null)
    }

    /// Every effective value (defaults, then user, then workspace), keyed by full name.
    pub fn all(&self) -> Map<String, Value> {
        let mut m = self.defaults.clone();
        for layer in [&self.user, &self.workspace] {
            for (k, v) in &layer.values {
                m.insert(k.clone(), v.clone());
            }
        }
        m
    }

    pub fn get(&self, key: &str) -> Value {
        self.get_for(key, None)
    }

    pub fn f32(&self, key: &str, fallback: f32) -> f32 {
        self.get(key).as_f64().map(|v| v as f32).unwrap_or(fallback)
    }
    pub fn usize_for(&self, key: &str, lang: Option<&str>, fallback: usize) -> usize {
        self.get_for(key, lang).as_u64().map(|v| v as usize).unwrap_or(fallback)
    }
    pub fn bool_for(&self, key: &str, lang: Option<&str>, fallback: bool) -> bool {
        self.get_for(key, lang).as_bool().unwrap_or(fallback)
    }
    pub fn bool(&self, key: &str, fallback: bool) -> bool {
        self.get(key).as_bool().unwrap_or(fallback)
    }
    pub fn string(&self, key: &str) -> String {
        match self.get(key) {
            Value::String(s) => s,
            Value::Null => String::new(),
            v => v.to_string(),
        }
    }
    pub fn is_modified(&self, key: &str) -> bool {
        self.user.values.contains_key(key) || self.workspace.values.contains_key(key)
    }

    /// Writes one key into the user settings file, keeping its other keys
    /// (comments are not preserved when the file is rewritten).
    pub fn set_user(&mut self, key: &str, value: Value) -> std::io::Result<()> {
        let mut root =
            std::fs::read_to_string(&self.user_file).ok().and_then(|t| jsonc::parse(&t).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default();
        if value.is_null() {
            root.remove(key);
        } else {
            root.insert(key.to_string(), value);
        }
        if let Some(dir) = self.user_file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&self.user_file, serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_default())?;
        self.reload();
        Ok(())
    }

    /// Editor line height: `lineHeight` 0 means fontSize x 1.35 (x 1.5 on macOS),
    /// values under 8 are treated as a multiplier, minimum 8 (VS Code `fontInfo.ts`).
    pub fn line_height(&self, font_size: f32) -> f32 {
        let lh = self.f32("editor.lineHeight", 0.0);
        let ratio = if cfg!(target_os = "macos") { 1.5 } else { 1.35 };
        let v = if lh == 0.0 {
            (ratio * font_size).round()
        } else if lh < 8.0 {
            (lh * font_size).round()
        } else {
            lh
        };
        v.max(8.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layers_and_overrides() {
        let mut s = Settings {
            defaults: defaults::defaults_object(),
            user: Layer::default(),
            workspace: Layer::default(),
            user_file: PathBuf::new(),
            workspace_file: None,
        };
        s.user = flatten(&jsonc::parse(r#"{"editor": {"tabSize": 8}, "[rust]": {"editor.tabSize": 2}, "files.exclude": {"x": true}}"#).unwrap());
        assert_eq!(s.get("editor.tabSize"), 8);
        assert_eq!(s.get_for("editor.tabSize", Some("rust")), 2);
        assert_eq!(s.get("files.exclude")["x"], true);
        assert_eq!(s.line_height(14.0), if cfg!(target_os = "macos") { 21.0 } else { 19.0 });
    }
}
