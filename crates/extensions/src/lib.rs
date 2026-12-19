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
    /// `contributes.keybindings` for this platform: (keys, command, when).
    pub keybindings: Vec<(String, String, Option<String>)>,
    pub grammars: usize,
    pub snippets: usize,
    /// Snippet files the extension contributes: (language, file).
    pub snippet_files: Vec<(String, PathBuf)>,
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
        keybindings: c["keybindings"]
            .as_array()
            .map(|a| {
                let os = if cfg!(target_os = "windows") {
                    "win"
                } else if cfg!(target_os = "macos") {
                    "mac"
                } else {
                    "linux"
                };
                a.iter()
                    .filter_map(|k| {
                        let keys = k[os].as_str().or(k["key"].as_str())?.to_string();
                        let cmd = k["command"].as_str()?.to_string();
                        Some((keys, cmd, k["when"].as_str().map(String::from)))
                    })
                    .collect()
            })
            .unwrap_or_default(),
        grammars: c["grammars"].as_array().map(|a| a.len()).unwrap_or(0),
        snippets: c["snippets"].as_array().map(|a| a.len()).unwrap_or(0),
        snippet_files: c["snippets"]
            .as_array()
            .map(|a| a.iter().filter_map(|s| Some((s["language"].as_str().unwrap_or("*").to_string(), dir.join(s["path"].as_str()?)))).collect())
            .unwrap_or_default(),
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

/// Installs a `.vsix` package (a zip whose `extension/` folder is the extension) into `root`,
/// as `publisher.name-version`, replacing an older copy of the same extension.
pub fn install_vsix(vsix: &Path, root: &Path) -> Result<Extension, String> {
    let file = std::fs::File::open(vsix).map_err(|e| format!("não deu para abrir {}: {e}", vsix.display()))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("o arquivo não é um .vsix válido: {e}"))?;
    let tmp = root.join(format!(".instalando-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let result = (|| {
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
            // `enclosed_name` refuses paths that would leave the folder (`..`, absolute paths).
            let Some(name) = entry.enclosed_name() else { continue };
            let Ok(rel) = name.strip_prefix("extension") else { continue };
            if rel.as_os_str().is_empty() {
                continue;
            }
            let out = tmp.join(rel);
            if entry.is_dir() {
                std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            } else {
                if let Some(parent) = out.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let mut f = std::fs::File::create(&out).map_err(|e| e.to_string())?;
                std::io::copy(&mut entry, &mut f).map_err(|e| e.to_string())?;
            }
        }
        let ext = read_manifest(&tmp, false).ok_or("o pacote não tem um package.json válido em extension/")?;
        let dest = root.join(format!("{}-{}", ext.id, ext.version).to_lowercase());
        // Older folders of the same extension go away.
        if let Ok(rd) = std::fs::read_dir(root) {
            for e in rd.flatten() {
                let p = e.path();
                if p != tmp && read_manifest(&p, false).is_some_and(|x| x.id == ext.id) {
                    let _ = std::fs::remove_dir_all(&p);
                }
            }
        }
        std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
        read_manifest(&dest, false).ok_or_else(|| "a extensão instalada não pôde ser lida".to_string())
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

/// Removes an installed extension's folder; only inside `root`, never elsewhere.
pub fn uninstall(ext: &Extension, root: &Path) -> Result<(), String> {
    if ext.builtin || !ext.path.starts_with(root) {
        return Err("só dá para desinstalar extensões instaladas no Open RustIDE".into());
    }
    std::fs::remove_dir_all(&ext.path).map_err(|e| e.to_string())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Snippet {
    pub name: String,
    pub prefixes: Vec<String>,
    pub body: String,
    pub description: String,
}

/// Reads a snippet file (`{"name": {"prefix", "body", "description", "scope"}}`). `language`
/// keeps only entries whose `scope` (in `.code-snippets` files) includes it.
pub fn read_snippets(path: &Path, language: Option<&str>) -> Vec<Snippet> {
    let Ok(t) = std::fs::read_to_string(path) else { return Vec::new() };
    let Ok(Value::Object(m)) = jsonc::parse(&t) else { return Vec::new() };
    let strs = |v: &Value| match v {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        _ => Vec::new(),
    };
    m.into_iter()
        .filter_map(|(name, s)| {
            if let (Some(scope), Some(lang)) = (s["scope"].as_str(), language) {
                if !scope.split(',').any(|x| x.trim() == lang) {
                    return None;
                }
            }
            let prefixes = strs(&s["prefix"]);
            let body = strs(&s["body"]).join("\n");
            (!prefixes.is_empty() && !body.is_empty()).then(|| Snippet {
                name,
                prefixes,
                body,
                description: s["description"].as_str().unwrap_or("").to_string(),
            })
        })
        .collect()
}

/// Folders Open RustIDE scans: its own, and the user's existing VS Code extensions so their
/// themes and languages carry over.
pub fn default_dirs() -> Vec<(PathBuf, bool)> {
    let mut v = vec![(rustide_config::paths::extensions_dir(), false)];
    // An isolated profile (checks, screenshots) leaves the person's own folders out.
    if std::env::var_os("OPEN_RUSTIDE_DATA_DIR").is_some() {
        return v;
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default();
    v.push((home.join(".vscode").join("extensions"), false));
    v
}

pub mod registry;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippet_files() {
        let dir = std::env::temp_dir().join(format!("rustide-snip-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("s.code-snippets");
        std::fs::write(
            &f,
            r#"{ // comentário
            "Função": {"prefix": ["fn", "func"], "body": ["fn ${1:nome}() {", "\t$0", "}"], "description": "Uma função", "scope": "rust,c"},
            "Só JS": {"prefix": "log", "body": "console.log($1)", "scope": "javascript"},
            "Vazio": {"prefix": "x"}
        }"#,
        )
        .unwrap();
        let rust = read_snippets(&f, Some("rust"));
        assert_eq!(rust.len(), 1);
        assert_eq!(rust[0].prefixes, ["fn", "func"]);
        assert_eq!(rust[0].body, "fn ${1:nome}() {\n\t$0\n}");
        assert_eq!(read_snippets(&f, None).len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vsix_install_and_uninstall() {
        use std::io::Write;
        let root = std::env::temp_dir().join(format!("rustide-vsix-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let vsix = root.join("t.vsix");
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&vsix).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("extension.vsixmanifest", o).unwrap();
            z.write_all(b"<x/>").unwrap();
            z.start_file("extension/package.json", o).unwrap();
            z.write_all(br#"{"name":"oi","publisher":"ow","version":"1.2.0","main":"./out/main.js"}"#).unwrap();
            z.start_file("extension/out/main.js", o).unwrap();
            z.write_all(b"exports.activate = () => {};").unwrap();
            z.start_file("extension/../../fora.txt", o).unwrap();
            z.write_all(b"nao").unwrap();
        }
        let e = install_vsix(&vsix, &root).unwrap();
        assert_eq!(e.id, "ow.oi");
        assert!(root.join("ow.oi-1.2.0").join("out").join("main.js").exists());
        assert!(e.main.as_ref().is_some_and(|m| m.exists()));
        assert!(!std::env::temp_dir().join("fora.txt").exists(), "zip entries must stay inside the folder");
        uninstall(&e, &root).unwrap();
        assert!(!root.join("ow.oi-1.2.0").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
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
