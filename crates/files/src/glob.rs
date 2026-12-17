//! VS Code glob dialect: `**`, `*`, `?`, `{a,b}`, `[abc]`, matched against `/` paths
//! relative to the workspace folder. `files.exclude` style maps (`{"**/.git": true}`)
//! become a `GlobSet`.

use regex::Regex;

pub fn to_regex(glob: &str) -> Option<Regex> {
    let g: Vec<char> = glob.chars().collect();
    let mut r = String::from("^");
    let mut i = 0;
    let mut in_group = false;
    while i < g.len() {
        let c = g[i];
        match c {
            '*' if i + 1 < g.len() && g[i + 1] == '*' => {
                // `**/` matches any number of folders, a trailing `**` anything.
                if i + 2 < g.len() && g[i + 2] == '/' {
                    r.push_str("(?:.*/)?");
                    i += 3;
                } else {
                    r.push_str(".*");
                    i += 2;
                }
                continue;
            }
            '*' => r.push_str("[^/]*"),
            '?' => r.push_str("[^/]"),
            '{' => {
                r.push_str("(?:");
                in_group = true;
            }
            '}' if in_group => {
                r.push(')');
                in_group = false;
            }
            ',' if in_group => r.push('|'),
            '[' => {
                let mut j = i + 1;
                let mut cls = String::from("[");
                while j < g.len() && g[j] != ']' {
                    if g[j] == '!' && j == i + 1 {
                        cls.push('^');
                    } else {
                        if g[j] == '\\' {
                            cls.push('\\');
                        }
                        cls.push(g[j]);
                    }
                    j += 1;
                }
                cls.push(']');
                r.push_str(&cls);
                i = j + 1;
                continue;
            }
            c => r.push_str(&regex::escape(&c.to_string())),
        }
        i += 1;
    }
    r.push('$');
    Regex::new(&r).ok()
}

#[derive(Default, Clone)]
pub struct GlobSet {
    patterns: Vec<Regex>,
}

impl GlobSet {
    pub fn from_map(v: &serde_json::Value) -> Self {
        let mut patterns = Vec::new();
        if let Some(m) = v.as_object() {
            for (k, on) in m {
                if on.as_bool() == Some(true) {
                    if let Some(r) = to_regex(k) {
                        patterns.push(r);
                    }
                }
            }
        }
        GlobSet { patterns }
    }

    pub fn merge(mut self, other: GlobSet) -> Self {
        self.patterns.extend(other.patterns);
        self
    }

    /// `rel` is a path relative to the workspace root with `/` separators.
    pub fn is_match(&self, rel: &str) -> bool {
        self.patterns.iter().any(|p| p.is_match(rel))
    }
}

pub fn rel_path(root: &std::path::Path, p: &std::path::Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn globs() {
        let r = to_regex("**/.git").unwrap();
        assert!(r.is_match(".git"));
        assert!(r.is_match("a/b/.git"));
        assert!(!r.is_match("a/.github"));
        let r = to_regex("src/**/*.{rs,toml}").unwrap();
        assert!(r.is_match("src/a/b.rs"));
        assert!(r.is_match("src/c.toml"));
        assert!(!r.is_match("src/c.txt"));
    }
}
