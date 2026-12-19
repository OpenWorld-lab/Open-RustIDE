//! An open text document: the editor state plus what the workbench attaches to it
//! (tokens, diagnostics, git hunks, search matches, view state).

use eframe::egui::Vec2;
use rustide_lsp::Diagnostic;
use rustide_syntax::TokenCache;
use rustide_text::diff::Hunk;
use rustide_text::{EditorState, Position, TextModel};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

pub struct Document {
    pub path: Option<PathBuf>,
    pub untitled: String,
    pub ed: EditorState,
    pub language: String,
    pub encoding: &'static str,
    pub tokens: TokenCache,
    pub scroll: Vec2,
    pub diagnostics: Vec<Diagnostic>,
    pub hunks: Vec<Hunk>,
    pub head_text: Option<String>,
    pub hunks_version: u64,
    pub lsp_version: u64,
    pub last_edit: Option<Instant>,
    pub disk_mtime: Option<SystemTime>,
    pub reveal: bool,
    pub seen_version: u64,
    /// Bracket nesting depth at the start of each line, for the version it was computed at.
    pub bracket_depths: (u64, Vec<u32>),
    /// Inlay hints from the language server as (line, char column, label with its padding).
    pub inlay: Vec<(usize, usize, String)>,
    /// Version the last inlay hint request was sent for.
    pub inlay_asked: u64,
    /// Occurrences of the symbol under the cursor: (version, cursor, char ranges).
    pub highlights: (u64, Position, Vec<(Position, Position)>),
    /// Who last changed each line, for the version it was computed at.
    pub blame: (u64, Vec<rustide_git::BlameLine>),
    pub blame_asked: u64,
    /// Fields of the snippet still to visit with Tab, as (start, end) distances in bytes from
    /// the end of the document, which stay right while typing in an earlier field.
    pub snippet_fields: Vec<(usize, usize)>,
}

pub fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).ok().and_then(|m| m.modified().ok())
}

/// Indentation detection (`editor.detectIndentation`): the most common indent step of the
/// first 10 000 lines, and whether tabs or spaces lead more lines (VS Code `indentation.ts`).
pub fn detect_indentation(text: &str) -> Option<(usize, bool)> {
    let mut tabs = 0;
    let mut spaces = 0;
    let mut steps = [0usize; 9];
    let mut prev = 0usize;
    for line in text.lines().take(10_000) {
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with('\t') {
            tabs += 1;
            continue;
        }
        let n = line.chars().take_while(|c| *c == ' ').count();
        if n > 0 {
            spaces += 1;
        }
        let d = n.abs_diff(prev);
        if (2..=8).contains(&d) {
            steps[d] += 1;
        }
        prev = n;
    }
    if tabs == 0 && spaces == 0 {
        return None;
    }
    if tabs > spaces {
        return Some((4, false));
    }
    let best = (2..=8).max_by_key(|&i| (steps[i], i == 4)).unwrap_or(4);
    Some((if steps[best] == 0 { 4 } else { best }, true))
}

impl Document {
    pub fn new(id: u64, path: Option<PathBuf>, text: &str, encoding: &'static str, language: &str) -> Document {
        let mut ed = EditorState::new(TextModel::new(text));
        let (lc, bc) = comment_tokens(language);
        ed.line_comment = lc.map(String::from);
        ed.block_comment = bc.map(|(a, b)| (a.to_string(), b.to_string()));
        let disk_mtime = path.as_deref().and_then(mtime);
        Document {
            untitled: format!("Sem título-{id}"),
            path,
            ed,
            language: language.into(),
            encoding,
            tokens: TokenCache::new(language),
            scroll: Vec2::ZERO,
            bracket_depths: (u64::MAX, Vec::new()),
            inlay: Vec::new(),
            inlay_asked: u64::MAX,
            blame: (u64::MAX, Vec::new()),
            blame_asked: u64::MAX,
            snippet_fields: Vec::new(),
            highlights: (u64::MAX, Position::new(usize::MAX, 0), Vec::new()),
            diagnostics: Vec::new(),
            hunks: Vec::new(),
            head_text: None,
            hunks_version: 0,
            lsp_version: 0,
            last_edit: None,
            disk_mtime,
            reveal: true,
            seen_version: 1,
        }
    }

    pub fn title(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| self.untitled.clone())
    }

    pub fn is_dirty(&self) -> bool {
        self.ed.model.is_dirty() || (self.path.is_none() && !self.ed.model.buffer.is_empty())
    }

    pub fn version(&self) -> u64 {
        self.ed.model.version
    }

    /// Bracket depth at the start of `line`. Recomputed for the whole file only after an edit.
    pub fn bracket_depth(&mut self, line: usize) -> u32 {
        let v = self.version();
        if self.bracket_depths.0 != v {
            let n = self.ed.model.line_count();
            let mut out = Vec::with_capacity(n + 1);
            let mut depth = 0u32;
            for l in 0..n {
                out.push(depth);
                for ch in self.ed.model.line(l).chars() {
                    match ch {
                        '(' | '[' | '{' => depth += 1,
                        ')' | ']' | '}' => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                }
            }
            out.push(depth);
            self.bracket_depths = (v, out);
        }
        self.bracket_depths.1.get(line).copied().unwrap_or(0)
    }

    pub fn set_language(&mut self, lang: &str) {
        self.language = lang.into();
        self.tokens.reset(lang);
        let (lc, bc) = comment_tokens(lang);
        self.ed.line_comment = lc.map(String::from);
        self.ed.block_comment = bc.map(|(a, b)| (a.to_string(), b.to_string()));
    }

    /// Called after the text changed: invalidates tokens from `line` on.
    pub fn changed_from(&mut self, line: usize) {
        self.tokens.invalidate_from(line);
        self.last_edit = Some(Instant::now());
        self.reveal = true;
    }

    /// Notices version changes made by any path (undo, LSP edits) and invalidates tokens.
    pub fn sync_version(&mut self) {
        if self.seen_version != self.version() {
            let line = self.ed.selections.iter().map(|s| s.start().line).min().unwrap_or(0).saturating_sub(1);
            self.tokens.invalidate_from(line);
            self.seen_version = self.version();
            if self.last_edit.is_none() {
                self.last_edit = Some(Instant::now());
            }
        }
    }

    /// Columns taken by inlay hints on `line` before char column `col`; `inclusive` also
    /// counts hints sitting exactly at `col` (text is drawn after them, the cursor before).
    pub fn hint_shift(&self, line: usize, col: usize, inclusive: bool) -> usize {
        self.inlay.iter().filter(|h| h.0 == line && (h.1 < col || (inclusive && h.1 == col))).map(|h| h.2.chars().count()).sum()
    }

    /// Visual column of the cursor at `col`, hints included.
    pub fn cursor_vcol(&self, line: usize, text: &str, col: usize) -> usize {
        self.ed.visual_col(text, col) + self.hint_shift(line, col, false)
    }

    /// Char column for a click at visual column `v`, skipping over hints.
    pub fn col_at_vcol(&self, line: usize, text: &str, v: f32) -> usize {
        if !self.inlay.iter().any(|h| h.0 == line) {
            return self.ed.col_from_visual(text, v);
        }
        let n = text.chars().count();
        (0..=n)
            .min_by(|a, b| {
                let da = (self.cursor_vcol(line, text, *a) as f32 - v).abs();
                let db = (self.cursor_vcol(line, text, *b) as f32 - v).abs();
                da.total_cmp(&db)
            })
            .unwrap_or(0)
    }

    pub fn goto(&mut self, p: Position) {
        self.ed.set_cursor(p, false);
        self.reveal = true;
    }
}

/// Built-in comment tokens per language (extensions' language configurations override).
pub fn comment_tokens(lang: &str) -> (Option<&'static str>, Option<(&'static str, &'static str)>) {
    match lang {
        "python" | "shellscript" | "powershell" | "yaml" | "toml" | "makefile" | "dockerfile" | "ruby" | "r" | "perl" => (Some("#"), None),
        "lua" | "sql" | "haskell" => (Some("--"), None),
        "html" | "xml" | "markdown" => (None, Some(("<!--", "-->"))),
        "css" => (None, Some(("/*", "*/"))),
        "bat" => (Some("REM"), None),
        "ini" => (Some(";"), None),
        "plaintext" | "json" => (None, None),
        _ => (Some("//"), Some(("/*", "*/"))),
    }
}

pub fn language_name(id: &str) -> String {
    match id {
        "rust" => "Rust".into(),
        "typescript" => "TypeScript".into(),
        "typescriptreact" => "TypeScript JSX".into(),
        "javascript" => "JavaScript".into(),
        "javascriptreact" => "JavaScript JSX".into(),
        "python" => "Python".into(),
        "json" => "JSON".into(),
        "jsonc" => "JSON with Comments".into(),
        "markdown" => "Markdown".into(),
        "plaintext" => "Texto simples".into(),
        "cpp" => "C++".into(),
        "csharp" => "C#".into(),
        "shellscript" => "Script de shell".into(),
        "powershell" => "PowerShell".into(),
        "toml" => "TOML".into(),
        "yaml" => "YAML".into(),
        "html" => "HTML".into(),
        "css" => "CSS".into(),
        "go" => "Go".into(),
        other => {
            let mut s = other.to_string();
            if let Some(f) = s.get_mut(0..1) {
                f.make_ascii_uppercase();
            }
            s
        }
    }
}

pub const LANGUAGES: &[&str] = &[
    "plaintext",
    "rust",
    "typescript",
    "typescriptreact",
    "javascript",
    "javascriptreact",
    "python",
    "go",
    "c",
    "cpp",
    "csharp",
    "java",
    "kotlin",
    "json",
    "jsonc",
    "toml",
    "yaml",
    "markdown",
    "html",
    "css",
    "xml",
    "shellscript",
    "powershell",
    "bat",
    "sql",
    "lua",
    "ruby",
    "php",
    "swift",
    "dart",
    "zig",
    "ini",
    "makefile",
    "dockerfile",
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indentation() {
        assert_eq!(detect_indentation("a\n  b\n    c\n  d\n"), Some((2, true)));
        assert_eq!(detect_indentation("a\n\tb\n\t\tc\n"), Some((4, false)));
    }
}
