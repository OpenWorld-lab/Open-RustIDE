//! Workspace text search and file listing (VS Code runs ripgrep; Open RustIDE walks the folder
//! itself on a worker thread). Respects `files.exclude`, `search.exclude`, simple
//! `.gitignore` entries, skips binary files and stops at `search.maxResults` (20000).

use crate::glob::{rel_path, to_regex, GlobSet};
use regex::{Regex, RegexBuilder};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub struct SearchQuery {
    pub pattern: String,
    pub regex: bool,
    pub match_case: bool,
    pub whole_word: bool,
    pub include: String,
    pub exclude: String,
    pub max_results: usize,
}

#[derive(Clone, Debug)]
pub struct LineMatch {
    pub line: usize,
    pub text: String,
    /// Char columns of the match in `text`.
    pub start_col: usize,
    pub end_col: usize,
}

#[derive(Clone, Debug)]
pub struct FileMatches {
    pub path: PathBuf,
    pub matches: Vec<LineMatch>,
}

pub fn build(q: &SearchQuery) -> Option<Regex> {
    if q.pattern.is_empty() {
        return None;
    }
    let mut p = if q.regex { q.pattern.clone() } else { regex::escape(&q.pattern) };
    if q.whole_word {
        p = format!(r"\b(?:{p})\b");
    }
    RegexBuilder::new(&p).case_insensitive(!q.match_case).build().ok()
}

fn comma_globs(s: &str) -> GlobSet {
    let mut m = serde_json::Map::new();
    for part in s.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let g = if part.contains('/') || part.starts_with("**") { part.to_string() } else { format!("**/{part}") };
        m.insert(g.clone(), serde_json::Value::Bool(true));
        m.insert(format!("{g}/**"), serde_json::Value::Bool(true));
    }
    GlobSet::from_map(&serde_json::Value::Object(m))
}

/// Simple `.gitignore` support: plain names and globs from the root .gitignore.
pub fn gitignore(root: &Path) -> GlobSet {
    let mut m = serde_json::Map::new();
    if let Ok(t) = std::fs::read_to_string(root.join(".gitignore")) {
        for l in t.lines().map(str::trim) {
            if l.is_empty() || l.starts_with('#') || l.starts_with('!') {
                continue;
            }
            let l = l.trim_end_matches('/');
            let g = if let Some(rooted) = l.strip_prefix('/') { rooted.to_string() } else { format!("**/{l}") };
            if to_regex(&g).is_some() {
                m.insert(g, serde_json::Value::Bool(true));
            }
        }
    }
    GlobSet::from_map(&serde_json::Value::Object(m))
}

/// Every file under `root` not excluded (for quick open), capped.
pub fn list_files(root: &Path, exclude: &GlobSet, cap: usize) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let it = walkdir::WalkDir::new(root).into_iter().filter_entry(|e| e.depth() == 0 || !exclude.is_match(&rel_path(root, e.path())));
    for e in it.filter_map(|e| e.ok()) {
        if e.file_type().is_file() {
            out.push(e.path().to_path_buf());
            if out.len() >= cap {
                break;
            }
        }
    }
    out
}

/// Searches; `on_file` is called per file with matches. Returns (files, matches, hit_limit).
pub fn search(root: &Path, q: &SearchQuery, exclude: &GlobSet, cancel: Arc<AtomicBool>, mut on_file: impl FnMut(FileMatches)) -> (usize, usize, bool) {
    let Some(re) = build(q) else { return (0, 0, false) };
    let include = comma_globs(&q.include);
    let has_include = !q.include.trim().is_empty();
    let user_ex = comma_globs(&q.exclude);
    let max = if q.max_results == 0 { 20_000 } else { q.max_results };
    let (mut files, mut total) = (0, 0);
    let it = walkdir::WalkDir::new(root).into_iter().filter_entry(|e| {
        e.depth() == 0 || {
            let r = rel_path(root, e.path());
            !exclude.is_match(&r) && !user_ex.is_match(&r)
        }
    });
    for e in it.filter_map(|e| e.ok()) {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if !e.file_type().is_file() {
            continue;
        }
        let rel = rel_path(root, e.path());
        if has_include && !include.is_match(&rel) {
            continue;
        }
        if e.metadata().map(|m| m.len() > 20 * 1024 * 1024).unwrap_or(true) {
            continue;
        }
        let Ok(bytes) = std::fs::read(e.path()) else { continue };
        if crate::looks_binary(&bytes) {
            continue;
        }
        let (text, _) = crate::decode(&bytes);
        let mut fm = FileMatches { path: e.path().to_path_buf(), matches: Vec::new() };
        for (ln, line) in text.lines().enumerate() {
            for m in re.find_iter(line) {
                if m.start() == m.end() {
                    continue;
                }
                let start_col = line[..m.start()].chars().count();
                let end_col = start_col + line[m.start()..m.end()].chars().count();
                let display: String = line.chars().take(400).collect();
                fm.matches.push(LineMatch { line: ln, text: display, start_col, end_col });
                total += 1;
                if total >= max {
                    break;
                }
            }
            if total >= max {
                break;
            }
        }
        if !fm.matches.is_empty() {
            files += 1;
            on_file(fm);
        }
        if total >= max {
            return (files, total, true);
        }
    }
    (files, total, false)
}

/// Replaces every match in one file on disk; returns the number replaced.
pub fn replace_in_file(path: &Path, q: &SearchQuery, replacement: &str) -> std::io::Result<usize> {
    let Some(re) = build(q) else { return Ok(0) };
    let text = std::fs::read_to_string(path)?;
    let n = re.find_iter(&text).count();
    let rep = if q.regex { re.replace_all(&text, replacement) } else { re.replace_all(&text, regex::NoExpand(replacement)) };
    std::fs::write(path, rep.as_bytes())?;
    Ok(n)
}
