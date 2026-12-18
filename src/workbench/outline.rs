//! The Outline section: a file's symbols. Comes from the language server when one is running,
//! and otherwise from a quick built-in scan of declaration lines, so it always shows something.

use eframe::egui::Color32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Function,
    Type,
    Module,
    Constant,
    Heading,
}

impl Kind {
    /// From a language server `SymbolKind` number.
    pub fn from_lsp(k: u64) -> Kind {
        match k {
            5 | 10 | 11 | 23 | 26 => Kind::Type,
            2..=4 => Kind::Module,
            7 | 8 | 13 | 14 | 22 => Kind::Constant,
            _ => Kind::Function,
        }
    }

    pub fn icon(self) -> super::icons::Icon {
        use super::icons::Icon;
        match self {
            Kind::Function => Icon::SymFunction,
            Kind::Type => Icon::SymType,
            Kind::Module => Icon::SymModule,
            Kind::Constant => Icon::SymConstant,
            Kind::Heading => Icon::SymHeading,
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            Kind::Function => Color32::from_rgb(0xb1, 0x80, 0xd7),
            Kind::Type => Color32::from_rgb(0xee, 0x9d, 0x28),
            Kind::Module => Color32::from_rgb(0x8e, 0xa0, 0xa8),
            Kind::Constant => Color32::from_rgb(0x75, 0xbe, 0xff),
            Kind::Heading => Color32::from_rgb(0x8e, 0xa0, 0xa8),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub name: String,
    pub kind: Kind,
    pub line: usize,
    pub depth: usize,
}

/// Leading identifier of `s` (letters, digits, `_`), or the whole trimmed head for `impl`.
fn ident(s: &str) -> String {
    s.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$').collect()
}

fn strip_any<'a>(mut s: &'a str, words: &[&str]) -> &'a str {
    loop {
        let before = s;
        for w in words {
            if let Some(r) = s.strip_prefix(w) {
                s = r.trim_start();
            }
        }
        if s.starts_with("pub(") {
            if let Some(i) = s.find(')') {
                s = s[i + 1..].trim_start();
            }
        }
        if s == before {
            return s;
        }
    }
}

/// One declaration on a line, if the line starts one.
fn declaration(lang: &str, line: &str) -> Option<(String, Kind)> {
    let t = line.trim_start();
    match lang {
        "rust" => {
            let t = strip_any(t, &["pub ", "async ", "unsafe ", "extern \"C\" ", "default "]);
            for (kw, kind) in [
                ("fn ", Kind::Function),
                ("struct ", Kind::Type),
                ("enum ", Kind::Type),
                ("trait ", Kind::Type),
                ("union ", Kind::Type),
                ("type ", Kind::Type),
                ("mod ", Kind::Module),
                ("const ", Kind::Constant),
                ("static ", Kind::Constant),
                ("macro_rules! ", Kind::Function),
            ] {
                if let Some(r) = t.strip_prefix(kw) {
                    let r = r.strip_prefix("mut ").unwrap_or(r);
                    let n = ident(r);
                    // `const fn` is a function, not a constant.
                    if kw == "const " && n == "fn" {
                        return Some((ident(r[2..].trim_start()), Kind::Function));
                    }
                    return (!n.is_empty() && n != "_").then_some((n, kind));
                }
            }
            if t.starts_with("impl") && (t.starts_with("impl ") || t.starts_with("impl<")) {
                let head = t.trim_end_matches('{').trim();
                let head = head.split(" where ").next().unwrap_or(head).trim();
                return Some((head.to_string(), Kind::Module));
            }
            None
        }
        "javascript" | "typescript" | "javascriptreact" | "typescriptreact" => {
            let t = strip_any(t, &["export ", "default ", "async ", "declare ", "abstract "]);
            for (kw, kind) in [
                ("function* ", Kind::Function),
                ("function ", Kind::Function),
                ("class ", Kind::Type),
                ("interface ", Kind::Type),
                ("enum ", Kind::Type),
                ("type ", Kind::Type),
                ("namespace ", Kind::Module),
            ] {
                if let Some(r) = t.strip_prefix(kw) {
                    let n = ident(r);
                    return (!n.is_empty()).then_some((n, kind));
                }
            }
            // `const name = (...) =>` and `const name = function`.
            for kw in ["const ", "let "] {
                if let Some(r) = t.strip_prefix(kw) {
                    let n = ident(r);
                    let rest = r[n.len()..].trim_start();
                    if !n.is_empty() && rest.starts_with('=') && (rest.contains("=>") || rest.contains("function")) {
                        return Some((n, Kind::Function));
                    }
                }
            }
            None
        }
        "python" => {
            let t = t.strip_prefix("async ").unwrap_or(t);
            if let Some(r) = t.strip_prefix("def ") {
                return Some((ident(r), Kind::Function));
            }
            t.strip_prefix("class ").map(|r| (ident(r), Kind::Type))
        }
        "go" => {
            if let Some(r) = t.strip_prefix("func ") {
                // Methods: `func (r *T) Name(`.
                let r = if r.starts_with('(') { r.find(')').map(|i| r[i + 1..].trim_start()).unwrap_or(r) } else { r };
                return Some((ident(r), Kind::Function));
            }
            t.strip_prefix("type ").map(|r| (ident(r), Kind::Type))
        }
        "markdown" => {
            let level = line.chars().take_while(|c| *c == '#').count();
            (level > 0 && level <= 6 && line[level..].starts_with(' ')).then(|| (line[level..].trim().to_string(), Kind::Heading))
        }
        _ => {
            // Generic C-like languages: `class`/`struct`/`function` keywords only.
            for (kw, kind) in [
                ("class ", Kind::Type),
                ("struct ", Kind::Type),
                ("interface ", Kind::Type),
                ("function ", Kind::Function),
                ("fun ", Kind::Function),
                ("def ", Kind::Function),
            ] {
                if let Some(r) = t.strip_prefix(kw) {
                    let n = ident(r);
                    return (!n.is_empty()).then_some((n, kind));
                }
            }
            None
        }
    }
}

/// Scans `lines` for declarations. Depth comes from indentation (or the heading level).
pub fn scan<'a>(lang: &str, lines: impl Iterator<Item = &'a str>, tab: usize) -> Vec<Item> {
    let tab = tab.max(1);
    let mut out = Vec::new();
    let mut in_block_comment = false;
    for (i, line) in lines.enumerate() {
        let t = line.trim_start();
        if in_block_comment {
            if t.contains("*/") {
                in_block_comment = false;
            }
            continue;
        }
        if t.starts_with("/*") && !t.contains("*/") {
            in_block_comment = true;
            continue;
        }
        if t.starts_with("//") || (lang != "markdown" && t.starts_with('#') && lang != "python") {
            continue;
        }
        if let Some((name, kind)) = declaration(lang, line) {
            let depth = if kind == Kind::Heading {
                line.chars().take_while(|c| *c == '#').count() - 1
            } else {
                let cols: usize = line.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { tab } else { 1 }).sum();
                cols / tab
            };
            out.push(Item { name, kind, line: i, depth });
        }
        if out.len() >= 2000 {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(lang: &str, src: &str) -> Vec<(String, Kind, usize)> {
        scan(lang, src.lines(), 4).into_iter().map(|i| (i.name, i.kind, i.depth)).collect()
    }

    #[test]
    fn rust() {
        let src = "pub struct A {\n    x: u8,\n}\n\nimpl<T> Foo for A where T: Copy {\n    pub(crate) const fn new() -> Self {}\n    // fn hidden()\n}\n/*\nfn nope() {}\n*/\nconst MAX: usize = 3;\nmacro_rules! m {}\n";
        assert_eq!(
            names("rust", src),
            vec![
                ("A".into(), Kind::Type, 0),
                ("impl<T> Foo for A".into(), Kind::Module, 0),
                ("new".into(), Kind::Function, 1),
                ("MAX".into(), Kind::Constant, 0),
                ("m".into(), Kind::Function, 0),
            ]
        );
    }

    #[test]
    fn typescript_python_go_markdown() {
        assert_eq!(
            names("typescript", "export default class App {}\nexport const run = async () => 1;\nconst x = 3;\n"),
            vec![("App".into(), Kind::Type, 0), ("run".into(), Kind::Function, 0)]
        );
        assert_eq!(names("python", "class A:\n    async def go(self):\n        pass\n"), vec![("A".into(), Kind::Type, 0), ("go".into(), Kind::Function, 1)]);
        assert_eq!(names("go", "func (s *S) Run() {}\ntype S struct{}\n"), vec![("Run".into(), Kind::Function, 0), ("S".into(), Kind::Type, 0)]);
        assert_eq!(names("markdown", "# Title\ntext\n## Part\n#nope\n"), vec![("Title".into(), Kind::Heading, 0), ("Part".into(), Kind::Heading, 1)]);
    }
}
