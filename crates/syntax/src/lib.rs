//! Syntax highlighting. VS Code tokenizes line by line with TextMate grammars, carrying a
//! state from one line to the next so an edit only re-tokenizes from the changed line
//! until the states agree again (`textModelTokens.ts`). Open RustIDE keeps that model — per-line
//! end states and an incremental cache — with a built-in lexer per language family that
//! emits TextMate scope names, so any VS Code color theme colors it. TextMate grammar and
//! tree-sitter backends plug in behind the same `Tokenizer` (PLAN.md, milestone 3).
#![forbid(unsafe_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Normal,
    BlockComment(u8),
    /// Inside a multi-line string closed by the given quote (`"`, `'`, `` ` ``, or `3` = triple).
    Str(char),
    RawStr(u8),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    /// Char columns.
    pub start: usize,
    pub end: usize,
    pub scope: &'static str,
}

struct Lang {
    keywords: &'static [&'static str],
    control: &'static [&'static str],
    types: &'static [&'static str],
    constants: &'static [&'static str],
    line_comment: &'static [&'static str],
    block_comment: Option<(&'static str, &'static str)>,
    quotes: &'static str,
    multiline_strings: bool,
    triple_quotes: bool,
    caps_are_types: bool,
    macro_bang: bool,
}

const C_LIKE_CONTROL: &[&str] =
    &["if", "else", "for", "while", "do", "switch", "case", "default", "break", "continue", "return", "goto", "try", "catch", "finally", "throw"];

fn lang(id: &str) -> Option<Lang> {
    Some(match id {
        "rust" => Lang {
            keywords: &[
                "as", "async", "await", "const", "crate", "dyn", "enum", "extern", "fn", "impl", "in", "let", "mod", "move", "mut", "pub", "ref", "self",
                "static", "struct", "super", "trait", "type", "unsafe", "use", "where", "union",
            ],
            control: &["if", "else", "for", "while", "loop", "match", "break", "continue", "return", "yield"],
            types: &[
                "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize", "f32", "f64", "bool", "char", "str", "Self", "String",
                "Vec", "Option", "Result", "Box",
            ],
            constants: &["true", "false", "None", "Some", "Ok", "Err"],
            line_comment: &["//"],
            block_comment: Some(("/*", "*/")),
            quotes: "\"",
            multiline_strings: true,
            triple_quotes: false,
            caps_are_types: true,
            macro_bang: true,
        },
        "typescript" | "javascript" | "typescriptreact" | "javascriptreact" => Lang {
            keywords: &[
                "var",
                "let",
                "const",
                "function",
                "class",
                "extends",
                "implements",
                "interface",
                "type",
                "enum",
                "import",
                "export",
                "from",
                "as",
                "new",
                "this",
                "super",
                "typeof",
                "instanceof",
                "in",
                "of",
                "async",
                "await",
                "public",
                "private",
                "protected",
                "readonly",
                "static",
                "declare",
                "namespace",
                "abstract",
                "get",
                "set",
                "void",
                "delete",
                "keyof",
            ],
            control: C_LIKE_CONTROL,
            types: &["string", "number", "boolean", "any", "unknown", "never", "object", "symbol", "bigint", "Promise", "Array", "Record"],
            constants: &["true", "false", "null", "undefined", "NaN", "Infinity"],
            line_comment: &["//"],
            block_comment: Some(("/*", "*/")),
            quotes: "\"'`",
            multiline_strings: true,
            triple_quotes: false,
            caps_are_types: true,
            macro_bang: false,
        },
        "c" | "cpp" | "csharp" | "java" | "go" | "kotlin" | "swift" | "dart" | "zig" => Lang {
            keywords: &[
                "struct",
                "class",
                "enum",
                "union",
                "typedef",
                "namespace",
                "using",
                "template",
                "typename",
                "public",
                "private",
                "protected",
                "static",
                "const",
                "constexpr",
                "virtual",
                "override",
                "inline",
                "extern",
                "volatile",
                "new",
                "delete",
                "this",
                "import",
                "package",
                "func",
                "var",
                "type",
                "interface",
                "fun",
                "val",
                "let",
                "fn",
                "pub",
                "final",
                "abstract",
                "extends",
                "implements",
                "go",
                "defer",
                "chan",
                "map",
                "range",
                "select",
                "auto",
                "sizeof",
                "operator",
                "friend",
                "explicit",
                "include",
                "define",
                "async",
                "await",
            ],
            control: &[
                "if",
                "else",
                "for",
                "while",
                "do",
                "switch",
                "case",
                "default",
                "break",
                "continue",
                "return",
                "goto",
                "try",
                "catch",
                "finally",
                "throw",
                "fallthrough",
                "when",
            ],
            types: &[
                "int", "char", "float", "double", "long", "short", "unsigned", "signed", "void", "bool", "string", "byte", "rune", "error", "int32", "int64",
                "uint32", "uint64", "float64", "size_t", "String", "Object", "Int",
            ],
            constants: &["true", "false", "null", "nullptr", "nil", "NULL"],
            line_comment: &["//"],
            block_comment: Some(("/*", "*/")),
            quotes: "\"'`",
            multiline_strings: false,
            triple_quotes: false,
            caps_are_types: true,
            macro_bang: false,
        },
        "python" => Lang {
            keywords: &[
                "def", "class", "import", "from", "as", "global", "nonlocal", "lambda", "with", "async", "await", "del", "pass", "in", "is", "not", "and",
                "or", "self",
            ],
            control: &[
                "if", "elif", "else", "for", "while", "break", "continue", "return", "try", "except", "finally", "raise", "yield", "assert", "match", "case",
            ],
            types: &["int", "str", "float", "bool", "list", "dict", "set", "tuple", "bytes", "object"],
            constants: &["True", "False", "None"],
            line_comment: &["#"],
            block_comment: None,
            quotes: "\"'",
            multiline_strings: false,
            triple_quotes: true,
            caps_are_types: true,
            macro_bang: false,
        },
        "shellscript" | "powershell" | "makefile" | "dockerfile" | "yaml" | "toml" | "ini" | "ruby" => Lang {
            keywords: &[
                "function",
                "local",
                "export",
                "echo",
                "set",
                "param",
                "def",
                "class",
                "module",
                "end",
                "FROM",
                "RUN",
                "CMD",
                "COPY",
                "WORKDIR",
                "ENV",
                "ARG",
                "EXPOSE",
                "ENTRYPOINT",
            ],
            control: &[
                "if", "then", "else", "elif", "fi", "for", "foreach", "while", "do", "done", "case", "esac", "return", "switch", "unless", "until", "in",
            ],
            types: &[],
            constants: &["true", "false", "null", "yes", "no", "$true", "$false", "$null"],
            line_comment: &["#"],
            block_comment: None,
            quotes: "\"'",
            multiline_strings: false,
            triple_quotes: false,
            caps_are_types: false,
            macro_bang: false,
        },
        "json" | "jsonc" => Lang {
            keywords: &[],
            control: &[],
            types: &[],
            constants: &["true", "false", "null"],
            line_comment: &["//"],
            block_comment: Some(("/*", "*/")),
            quotes: "\"",
            multiline_strings: false,
            triple_quotes: false,
            caps_are_types: false,
            macro_bang: false,
        },
        "lua" | "sql" => Lang {
            keywords: &[
                "local", "function", "end", "then", "select", "from", "where", "insert", "into", "update", "delete", "create", "table", "join", "on", "group",
                "by", "order", "and", "or", "not", "as", "values", "SELECT", "FROM", "WHERE", "INSERT", "INTO", "UPDATE", "DELETE", "CREATE", "TABLE", "JOIN",
                "ON", "GROUP", "BY", "ORDER", "AND", "OR", "NOT", "AS", "VALUES",
            ],
            control: &["if", "else", "elseif", "for", "while", "do", "repeat", "until", "return", "break"],
            types: &[],
            constants: &["true", "false", "nil", "NULL"],
            line_comment: &["--"],
            block_comment: None,
            quotes: "\"'",
            multiline_strings: false,
            triple_quotes: false,
            caps_are_types: false,
            macro_bang: false,
        },
        _ => return None,
    })
}

fn starts(line: &[char], i: usize, pat: &str) -> bool {
    pat.chars().enumerate().all(|(k, p)| line.get(i + k) == Some(&p))
}

/// Tokenizes one line from `state`; returns tokens and the state at the end of the line.
pub fn tokenize_line(language: &str, line: &str, state: State) -> (Vec<Token>, State) {
    let chars: Vec<char> = line.chars().collect();
    if language == "markdown" {
        return (markdown(&chars), State::Normal);
    }
    if matches!(language, "html" | "xml") {
        return (markup(&chars), State::Normal);
    }
    let Some(l) = lang(language) else { return (Vec::new(), State::Normal) };
    let mut toks = Vec::new();
    let mut i = 0;
    let n = chars.len();
    let mut st = state;
    let push = |toks: &mut Vec<Token>, s: usize, e: usize, scope: &'static str| {
        if e > s {
            toks.push(Token { start: s, end: e, scope });
        }
    };
    // Continue a construct from the previous line.
    match st {
        State::BlockComment(_) => {
            let (_, close) = l.block_comment.unwrap_or(("/*", "*/"));
            let mut j = 0;
            while j < n && !starts(&chars, j, close) {
                j += 1;
            }
            if j < n {
                j += close.chars().count();
                st = State::Normal;
            }
            push(&mut toks, 0, j, "comment.block");
            i = j;
        }
        State::Str(q) => {
            let (j, closed) = scan_string(&chars, 0, q);
            push(&mut toks, 0, j, "string.quoted");
            i = j;
            if closed {
                st = State::Normal;
            }
        }
        State::RawStr(h) => {
            let close: String = std::iter::once('"').chain(std::iter::repeat_n('#', h as usize)).collect();
            let mut j = 0;
            while j < n && !starts(&chars, j, &close) {
                j += 1;
            }
            if j < n {
                j += close.chars().count();
                st = State::Normal;
            }
            push(&mut toks, 0, j, "string.quoted.raw");
            i = j;
        }
        State::Normal => {}
    }
    let json = matches!(language, "json" | "jsonc");
    while i < n && st == State::Normal {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if l.line_comment.iter().any(|lc| starts(&chars, i, lc)) {
            push(&mut toks, i, n, "comment.line");
            break;
        }
        if let Some((open, close)) = l.block_comment {
            if starts(&chars, i, open) {
                let s = i;
                let mut j = i + open.chars().count();
                while j < n && !starts(&chars, j, close) {
                    j += 1;
                }
                if j < n {
                    j += close.chars().count();
                } else {
                    st = State::BlockComment(1);
                }
                push(&mut toks, s, j, "comment.block");
                i = j;
                continue;
            }
        }
        // Rust raw strings r"..", r#".."#.
        if language == "rust" && c == 'r' && (chars.get(i + 1) == Some(&'"') || chars.get(i + 1) == Some(&'#')) {
            let mut j = i + 1;
            let mut h = 0u8;
            while chars.get(j) == Some(&'#') {
                h += 1;
                j += 1;
            }
            if chars.get(j) == Some(&'"') {
                let close: String = std::iter::once('"').chain(std::iter::repeat_n('#', h as usize)).collect();
                let s = i;
                j += 1;
                while j < n && !starts(&chars, j, &close) {
                    j += 1;
                }
                if j < n {
                    j += close.chars().count();
                } else {
                    st = State::RawStr(h);
                }
                push(&mut toks, s, j, "string.quoted.raw");
                i = j;
                continue;
            }
        }
        if l.triple_quotes && (starts(&chars, i, "\"\"\"") || starts(&chars, i, "'''")) {
            let q: String = chars[i..i + 3].iter().collect();
            let s = i;
            let mut j = i + 3;
            while j < n && !starts(&chars, j, &q) {
                j += 1;
            }
            if j < n {
                j += 3;
            } else {
                st = State::Str(if q.starts_with('"') { '3' } else { '4' });
            }
            push(&mut toks, s, j, "string.quoted.triple");
            i = j;
            continue;
        }
        if l.quotes.contains(c) && !(language == "rust" && c == '\'') {
            let (j, closed) = scan_string(&chars, i + 1, c);
            let scope = if json && next_non_ws(&chars, j) == Some(':') { "support.type.property-name.json" } else { "string.quoted" };
            push(&mut toks, i, j, scope);
            if !closed && (l.multiline_strings || c == '`') {
                st = State::Str(c);
            }
            i = j;
            continue;
        }
        // Rust char literals and lifetimes.
        if language == "rust" && c == '\'' {
            if chars.get(i + 2) == Some(&'\'') || (chars.get(i + 1) == Some(&'\\') && chars[i + 2..].iter().position(|&x| x == '\'').is_some()) {
                let end = i + 1 + chars[i + 1..].iter().position(|&x| x == '\'').unwrap_or(0) + 1;
                push(&mut toks, i, end, "string.quoted.single");
                i = end;
            } else {
                let mut j = i + 1;
                while j < n && (chars[j].is_alphanumeric() || chars[j] == '_') {
                    j += 1;
                }
                push(&mut toks, i, j, "storage.modifier.lifetime");
                i = j.max(i + 1);
            }
            continue;
        }
        if c.is_ascii_digit() {
            let s = i;
            while i < n && (chars[i].is_ascii_alphanumeric() || chars[i] == '.' || chars[i] == '_') {
                if chars[i] == '.' && !chars.get(i + 1).map(|d| d.is_ascii_digit()).unwrap_or(false) {
                    break;
                }
                i += 1;
            }
            push(&mut toks, s, i, "constant.numeric");
            continue;
        }
        if c.is_alphabetic() || c == '_' || c == '$' || c == '@' || (c == '#' && language != "python") {
            let s = i;
            i += 1;
            while i < n && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '$' || chars[i] == '-' && language == "css") {
                i += 1;
            }
            let w: String = chars[s..i].iter().collect();
            let next = next_non_ws(&chars, i);
            let scope = if l.control.contains(&w.as_str()) {
                "keyword.control"
            } else if l.keywords.contains(&w.as_str()) {
                "keyword"
            } else if l.constants.contains(&w.as_str()) {
                "constant.language"
            } else if l.types.contains(&w.as_str()) {
                "entity.name.type"
            } else if l.macro_bang && chars.get(i) == Some(&'!') {
                i += 1;
                "entity.name.macro"
            } else if c == '#' || c == '@' {
                "keyword.other.directive"
            } else if next == Some('(') {
                "entity.name.function"
            } else if l.caps_are_types && c.is_uppercase() {
                "entity.name.type"
            } else {
                "variable"
            };
            push(&mut toks, s, i, scope);
            continue;
        }
        i += 1;
    }
    (toks, st)
}

fn next_non_ws(chars: &[char], mut i: usize) -> Option<char> {
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    chars.get(i).copied()
}

/// Scans to the closing quote; `q` of '3'/'4' means a triple quote.
fn scan_string(chars: &[char], mut j: usize, q: char) -> (usize, bool) {
    let close: &str = match q {
        '3' => "\"\"\"",
        '4' => "'''",
        _ => "",
    };
    while j < chars.len() {
        if chars[j] == '\\' {
            j += 2;
            continue;
        }
        if !close.is_empty() {
            if starts(chars, j, close) {
                return (j + 3, true);
            }
        } else if chars[j] == q {
            return (j + 1, true);
        }
        j += 1;
    }
    (chars.len(), false)
}

fn markdown(chars: &[char]) -> Vec<Token> {
    let n = chars.len();
    let t: String = chars.iter().collect();
    let trimmed = t.trim_start();
    if trimmed.starts_with('#') {
        return vec![Token { start: 0, end: n, scope: "markup.heading" }];
    }
    if trimmed.starts_with("```") {
        return vec![Token { start: 0, end: n, scope: "string.quoted" }];
    }
    let mut v = Vec::new();
    let mut i = 0;
    while i < n {
        if chars[i] == '`' {
            let s = i;
            i += 1;
            while i < n && chars[i] != '`' {
                i += 1;
            }
            v.push(Token { start: s, end: (i + 1).min(n), scope: "string.quoted" });
        } else if chars[i] == '[' {
            let s = i;
            while i < n && chars[i] != ']' {
                i += 1;
            }
            v.push(Token { start: s, end: (i + 1).min(n), scope: "entity.name.function" });
        }
        i += 1;
    }
    v
}

fn markup(chars: &[char]) -> Vec<Token> {
    let n = chars.len();
    let mut v = Vec::new();
    let mut i = 0;
    while i < n {
        if chars[i] == '<' {
            let s = i;
            i += 1;
            if i < n && (chars[i] == '/' || chars[i] == '!' || chars[i] == '?') {
                i += 1;
            }
            while i < n && (chars[i].is_alphanumeric() || chars[i] == '-' || chars[i] == ':') {
                i += 1;
            }
            v.push(Token { start: s, end: i, scope: "entity.name.tag" });
            while i < n && chars[i] != '>' {
                if chars[i] == '"' || chars[i] == '\'' {
                    let (j, _) = scan_string(chars, i + 1, chars[i]);
                    v.push(Token { start: i, end: j, scope: "string.quoted" });
                    i = j;
                    continue;
                }
                if chars[i].is_alphabetic() {
                    let s2 = i;
                    while i < n && (chars[i].is_alphanumeric() || chars[i] == '-' || chars[i] == ':') {
                        i += 1;
                    }
                    v.push(Token { start: s2, end: i, scope: "entity.other.attribute-name" });
                    continue;
                }
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    v
}

/// Per-model token cache, invalidated from the first edited line (VS Code keeps the same
/// "invalid from line N" bookkeeping in `TokenizationStateStore`).
#[derive(Default)]
pub struct TokenCache {
    pub language: String,
    lines: Vec<(u64, Vec<Token>, State)>,
    valid_upto: usize,
}

impl TokenCache {
    pub fn new(language: &str) -> Self {
        TokenCache { language: language.into(), lines: Vec::new(), valid_upto: 0 }
    }

    pub fn invalidate_from(&mut self, line: usize) {
        self.valid_upto = self.valid_upto.min(line);
    }

    pub fn reset(&mut self, language: &str) {
        self.language = language.into();
        self.lines.clear();
        self.valid_upto = 0;
    }

    /// Tokens for `line`, tokenizing forward from the last valid line as needed.
    /// `get_line(i)` returns the text of line i.
    pub fn tokens(&mut self, line: usize, line_count: usize, get_line: &dyn Fn(usize) -> String) -> &[Token] {
        self.lines.truncate(line_count);
        while self.valid_upto <= line && self.valid_upto < line_count {
            let i = self.valid_upto;
            let prev = if i == 0 { State::Normal } else { self.lines[i - 1].2 };
            let text = get_line(i);
            let (toks, st) = tokenize_line(&self.language, &text, prev);
            let entry = (0, toks, st);
            if i < self.lines.len() {
                self.lines[i] = entry;
            } else {
                self.lines.push(entry);
            }
            self.valid_upto += 1;
        }
        self.lines.get(line).map(|l| l.1.as_slice()).unwrap_or(&[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rust_line() {
        let (t, st) = tokenize_line("rust", "fn main() { let x = \"hi\"; /* c", State::Normal);
        assert_eq!(t[0].scope, "keyword");
        assert_eq!(t[1].scope, "entity.name.function");
        assert!(t.iter().any(|x| x.scope == "string.quoted"));
        assert_eq!(st, State::BlockComment(1));
        let (t2, st2) = tokenize_line("rust", "still */ if", st);
        assert_eq!(t2[0].scope, "comment.block");
        assert_eq!(t2[1].scope, "keyword.control");
        assert_eq!(st2, State::Normal);
    }
    #[test]
    fn json_keys() {
        let (t, _) = tokenize_line("json", "  \"a\": \"b\", 1", State::Normal);
        assert_eq!(t[0].scope, "support.type.property-name.json");
        assert_eq!(t[1].scope, "string.quoted");
        assert_eq!(t[2].scope, "constant.numeric");
    }
}
