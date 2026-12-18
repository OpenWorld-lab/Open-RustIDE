//! Extensions, declarative side. VS Code reads every extension's `package.json` and applies
//! its `contributes` section (themes, languages, grammars, commands, configuration,
//! keybindings) before any extension code runs; that part is implemented here natively, so
//! theme and language extensions already work. Running extension *code* (the `vscode` API in
//! an extension host) is an open decision (see docs/ROADMAP.md).
#![forbid(unsafe_code)]

pub mod theme;

use rustide_config::jsonc;
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct ThemeContribution {
    pub label: String,
    pub ui_theme: String,
    pub path: PathBuf,
}

#[derive(Clone, Debug, Default)]
pub struct LanguageContribution {
    pub id: String,
    pub extensions: Vec<String>,
    pub filenames: Vec<String>,
    pub aliases: Vec<String>,
    pub line_comment: Option<String>,
    pub block_comment: Option<(String, String)>,
}

#[derive(Clone, Debug)]
pub struct Extension {
    pub id: String,
    pub name: String,
    pub display_name: String,
    pub publisher: String,
    pub version: String,
    pub description: String,
    pub path: PathBuf,
    pub builtin: bool,
    pub themes: Vec<ThemeContribution>,
    pub languages: Vec<LanguageContribution>,
    pub commands: Vec<(String, String)>,
    pub grammars: usize,
    pub snippets: usize,
    pub settings: usize,
    pub has_code: bool,
    /// Entry file of the extension's code (`main`), resolved inside its folder.
    pub main: Option<PathBuf>,
    pub activation_events: Vec<String>,
}

fn nls(v: &Value, nls: &Value) -> String {
    let s = v.as_str().unwrap_or("");
    if s.starts_with('%') && s.ends_with('%') && s.len() > 2 {
        if let Some(t) = nls.get(&s[1..s.len() - 1]) {
            return t.as_str().map(String::from).unwrap_or_else(|| t["message"].as_str().unwrap_or(s).to_string());
        }
    }
    s.to_string()
}

pub fn read_language_configuration(path: &Path) -> (Option<String>, Option<(String, String)>) {
    let Ok(t) = std::fs::read_to_string(path) else { return (None, None) };
    let Ok(v) = jsonc::parse(&t) else { return (None, None) };
    let line = v["comments"]["lineComment"].as_str().map(String::from).or_else(|| v["comments"]["lineComment"]["comment"].as_str().map(String::from));
    let block = v["comments"]["blockComment"].as_array().and_then(|a| Some((a.first()?.as_str()?.to_string(), a.get(1)?.as_str()?.to_string())));
    (line, block)
}

pub fn read_manifest(dir: &Path, builtin: bool) -> Option<Extension> {
    let text = std::fs::read_to_string(dir.join("package.json")).ok()?;
    let v = jsonc::parse(&text).ok()?;
    let nls_v = std::fs::read_to_string(dir.join("package.nls.json")).ok().and_then(|t| jsonc::parse(&t).ok()).unwrap_or(Value::Null);
    let name = v["name"].as_str()?.to_string();
    let publisher = v["publisher"].as_str().unwrap_or("unknown").to_string();
    let c = &v["contributes"];
    let themes = c["themes"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|t| {
                    Some(ThemeContribution {
                        label: {
                            let l = nls(&t["label"], &nls_v);
                            if l.is_empty() {
                                t["id"].as_str()?.to_string()
                            } else {
                                l
                            }
                        },
                        ui_theme: t["uiTheme"].as_str().unwrap_or("vs-dark").to_string(),
                        path: dir.join(t["path"].as_str()?),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let languages = c["languages"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|l| {
                    let id = l["id"].as_str()?.to_string();
                    let strs = |k: &str| l[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                    let (line_comment, block_comment) = l["configuration"].as_str().map(|p| read_language_configuration(&dir.join(p))).unwrap_or((None, None));
                    Some(LanguageContribution {
                        id,
                        extensions: strs("extensions"),
                        filenames: strs("filenames"),
                        aliases: strs("aliases"),
                        line_comment,
                        block_comment,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let commands = c["commands"]
        .as_array()
        .map(|a| a.iter().filter_map(|x| Some((x["command"].as_str()?.to_string(), nls(&x["title"], &nls_v)))).collect())
        .unwrap_or_default();
    let settings = match &c["configuration"] {
        Value::Array(a) => a.iter().map(|x| x["properties"].as_object().map(|o| o.len()).unwrap_or(0)).sum(),
        Value::Object(o) => o.get("properties").and_then(|p| p.as_object()).map(|o| o.len()).unwrap_or(0),
        _ => 0,
    };
    Some(Extension {
        id: format!("{publisher}.{name}"),
        display_name: {
            let d = nls(&v["displayName"], &nls_v);
            if d.is_empty() {
                name.clone()
            } else {
                d
            }
        },
        description: nls(&v["description"], &nls_v),
        version: v["version"].as_str().unwrap_or("").to_string(),
        name,
        publisher,
        path: dir.to_path_buf(),
        builtin,
        themes,
        languages,
        commands,
        grammars: c["grammars"].as_array().map(|a| a.len()).unwrap_or(0),
        snippets: c["snippets"].as_array().map(|a| a.len()).unwrap_or(0),
        settings,
        has_code: v.get("main").is_some() || v.get("browser").is_some(),
        main: v["main"].as_str().map(|m| {
            let p = dir.join(m);
            if p.extension().is_none() && !p.exists() {
                p.with_extension("js")
            } else {
                p
            }
        }),
        activation_events: v["activationEvents"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
    })
}

/// Scans extension folders (each child folder with a package.json is one extension).
pub fn scan(dirs: &[(PathBuf, bool)]) -> Vec<Extension> {
    let mut out: Vec<Extension> = Vec::new();
    for (d, builtin) in dirs {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect();
        entries.sort();
        for p in entries {
            if let Some(e) = read_manifest(&p, *builtin) {
                // Keep the newest folder of the same extension id.
                out.retain(|x| x.id != e.id);
                out.push(e);
            }
        }
    }
    out.sort_by(|a, b| a.builtin.cmp(&b.builtin).then(a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase())));
    out
}

/// Folders Open RustIDE scans: its own, and the user's existing VS Code extensions so their
/// themes and languages carry over.
pub fn default_dirs() -> Vec<(PathBuf, bool)> {
    let mut v = vec![(rustide_config::paths::extensions_dir(), false)];
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default();
    v.push((home.join(".vscode").join("extensions"), false));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manifest() {
        let dir = std::env::temp_dir().join(format!("rustide-ext-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("package.json"), r#"{"name":"t","publisher":"p","displayName":"%dn%","contributes":{"themes":[{"label":"T","uiTheme":"vs-dark","path":"./t.json"}],"languages":[{"id":"x","extensions":[".x"],"configuration":"./lc.json"}]}}"#).unwrap();
        std::fs::write(dir.join("package.nls.json"), r#"{"dn":"Display"}"#).unwrap();
        std::fs::write(dir.join("lc.json"), r#"{"comments":{"lineComment":"--","blockComment":["{-","-}"]}}"#).unwrap();
        let e = read_manifest(&dir, false).unwrap();
        assert_eq!(e.display_name, "Display");
        assert_eq!(e.themes.len(), 1);
        assert_eq!(e.languages[0].line_comment.as_deref(), Some("--"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
