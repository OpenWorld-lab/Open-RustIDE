//! An open extension registry with the Open VSX API (`/api/-/search`): search, then
//! download the `.vsix` and install it with [`crate::install_vsix`].

use serde_json::Value;
use std::io::Read;
use std::path::Path;

pub const DEFAULT_URL: &str = "https://open-vsx.org";

#[derive(Clone, Debug, PartialEq)]
pub struct Listing {
    /// `namespace.name`, the id the installed extension will have.
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub version: String,
    pub downloads: u64,
    pub verified: bool,
    pub download_url: String,
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(120))
        .user_agent("open-rustide")
        .build()
}

pub fn parse_search(v: &Value) -> Vec<Listing> {
    v["extensions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["deprecated"] != true)
        .filter_map(|e| {
            let s = |k: &str| e[k].as_str().unwrap_or("").to_string();
            let download_url = e["files"]["download"].as_str()?.to_string();
            if !download_url.starts_with("https://") {
                return None;
            }
            Some(Listing {
                id: format!("{}.{}", s("namespace"), s("name")),
                display_name: if s("displayName").is_empty() { s("name") } else { s("displayName") },
                description: s("description"),
                version: s("version"),
                downloads: e["downloadCount"].as_u64().unwrap_or(0),
                verified: e["verified"] == true,
                download_url,
            })
        })
        .collect()
}

pub fn search(base: &str, query: &str) -> Result<Vec<Listing>, String> {
    let url = format!("{}/api/-/search?query={}&size=30&sortBy=relevance", base.trim_end_matches('/'), encode(query.trim()));
    let text = agent().get(&url).call().map_err(|e| format!("a busca falhou: {e}"))?.into_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("resposta inválida do registro: {e}"))?;
    Ok(parse_search(&v))
}

/// Downloads a listing's package and installs it into `root`.
pub fn install(listing: &Listing, root: &Path) -> Result<crate::Extension, String> {
    let resp = agent().get(&listing.download_url).call().map_err(|e| format!("o download falhou: {e}"))?;
    let mut bytes = Vec::new();
    // Extensions are small; a cap keeps a broken server from filling the disk.
    resp.into_reader().take(300 * 1024 * 1024).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let tmp = root.join(format!(".download-{}.vsix", std::process::id()));
    std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
    let r = crate::install_vsix(&tmp, root);
    let _ = std::fs::remove_file(&tmp);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_response() {
        let v: Value = serde_json::from_str(
            r#"{"extensions":[
            {"namespace":"esbenp","name":"prettier-vscode","displayName":"Prettier","description":"Formatter","version":"12.4.0","downloadCount":10,"verified":true,"files":{"download":"https://open-vsx.org/x.vsix"}},
            {"namespace":"old","name":"x","version":"1","deprecated":true,"files":{"download":"https://a/b.vsix"}},
            {"namespace":"bad","name":"y","version":"1","files":{"download":"http://insecure/b.vsix"}}]}"#,
        )
        .unwrap();
        let l = parse_search(&v);
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].id.as_str(), l[0].version.as_str(), l[0].verified), ("esbenp.prettier-vscode", "12.4.0", true));
        assert_eq!(encode("a b/ç"), "a%20b%2F%C3%A7");
    }
}
