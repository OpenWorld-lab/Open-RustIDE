//! Snippet syntax (VS Code `snippetParser.ts`, the TextMate format): `$1`, `${1}`,
//! `${1:placeholder}` (nested), `${1|one,two|}`, `$0`, variables `$NAME` / `${NAME:default}`
//! and `\` escapes. Expanding gives the plain text plus where the cursor goes first.

/// The text a snippet inserts and the first field to put the cursor on, as a char range
/// inside that text (the lowest `$n` with n ≥ 1, else `$0`, else the end).
pub fn expand(body: &str, var: &dyn Fn(&str) -> Option<String>) -> (String, (usize, usize)) {
    let (text, fields) = expand_fields(body, var);
    (text, fields[0])
}

/// Like [`expand`], with every field in Tab order: `$1`, `$2`, ... (first occurrence of each),
/// then `$0`, or the end when there is no `$0`. Never empty.
pub fn expand_fields(body: &str, var: &dyn Fn(&str) -> Option<String>) -> (String, Vec<(usize, usize)>) {
    let chars: Vec<char> = body.chars().collect();
    let mut out = String::new();
    let mut fields: Vec<(u32, usize, usize)> = Vec::new();
    let mut i = 0;
    parse(&chars, &mut i, &mut out, &mut fields, var, false);
    let n = out.chars().count();
    let mut numbered: Vec<(u32, usize, usize)> = fields.iter().copied().filter(|f| f.0 > 0).collect();
    numbered.sort_by_key(|f| (f.0, f.1));
    numbered.dedup_by_key(|f| f.0);
    let mut order: Vec<(usize, usize)> = numbered.into_iter().map(|f| (f.1, f.2)).collect();
    order.push(fields.iter().find(|f| f.0 == 0).map(|f| (f.1, f.2)).unwrap_or((n, n)));
    (out, order)
}

fn parse(c: &[char], i: &mut usize, out: &mut String, fields: &mut Vec<(u32, usize, usize)>, var: &dyn Fn(&str) -> Option<String>, nested: bool) {
    while *i < c.len() {
        let ch = c[*i];
        if nested && ch == '}' {
            return;
        }
        if ch == '\\' && *i + 1 < c.len() && matches!(c[*i + 1], '$' | '}' | '\\' | ',' | '|') {
            out.push(c[*i + 1]);
            *i += 2;
            continue;
        }
        if ch != '$' {
            out.push(ch);
            *i += 1;
            continue;
        }
        let start = out.chars().count();
        *i += 1;
        if *i < c.len() && c[*i].is_ascii_digit() {
            let n = number(c, i);
            fields.push((n, start, start));
        } else if *i < c.len() && (c[*i].is_ascii_alphabetic() || c[*i] == '_') {
            let name = ident(c, i);
            out.push_str(&var(&name).unwrap_or_default());
        } else if *i < c.len() && c[*i] == '{' {
            *i += 1;
            if *i < c.len() && c[*i].is_ascii_digit() {
                let n = number(c, i);
                match c.get(*i) {
                    Some(':') => {
                        *i += 1;
                        parse(c, i, out, fields, var, true);
                    }
                    Some('|') => {
                        *i += 1;
                        let mut choice = String::new();
                        while *i < c.len() && c[*i] != ',' && c[*i] != '|' {
                            choice.push(c[*i]);
                            *i += 1;
                        }
                        while *i < c.len() && c[*i] != '}' {
                            *i += 1;
                        }
                        out.push_str(&choice);
                    }
                    _ => {}
                }
                skip_close(c, i);
                fields.push((n, start, out.chars().count()));
            } else {
                let name = ident(c, i);
                let value = var(&name);
                if c.get(*i) == Some(&':') {
                    *i += 1;
                    let mut default = String::new();
                    let mut ignored = Vec::new();
                    parse(c, i, &mut default, &mut ignored, var, true);
                    out.push_str(&value.unwrap_or(default));
                } else {
                    // Transforms (`${NAME/re/fmt/}`) are not supported: the value goes in as is.
                    while *i < c.len() && c[*i] != '}' {
                        *i += 1;
                    }
                    out.push_str(&value.unwrap_or_default());
                }
                skip_close(c, i);
            }
        } else {
            out.push('$');
        }
    }
}

fn number(c: &[char], i: &mut usize) -> u32 {
    let mut n = 0u32;
    while *i < c.len() && c[*i].is_ascii_digit() {
        n = n.saturating_mul(10).saturating_add(c[*i] as u32 - '0' as u32);
        *i += 1;
    }
    n
}

fn ident(c: &[char], i: &mut usize) -> String {
    let mut s = String::new();
    while *i < c.len() && (c[*i].is_ascii_alphanumeric() || c[*i] == '_') {
        s.push(c[*i]);
        *i += 1;
    }
    s
}

fn skip_close(c: &[char], i: &mut usize) {
    if c.get(*i) == Some(&'}') {
        *i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn x(s: &str) -> (String, (usize, usize)) {
        expand(s, &|v| (v == "TM_FILENAME").then(|| "a.rs".to_string()))
    }
    #[test]
    fn fields_placeholders_and_variables() {
        assert_eq!(x("println!($0)"), ("println!()".into(), (9, 9)));
        assert_eq!(x("fn ${1:nome}(${2:args}) {\n\t$0\n}"), ("fn nome(args) {\n\t\n}".into(), (3, 7)));
        assert_eq!(x("${2:b} ${1:a}"), ("b a".into(), (2, 3)));
        assert_eq!(x("${1|let,const|} x"), ("let x".into(), (0, 3)));
        assert_eq!(x("${1:outer ${2:inner}}"), ("outer inner".into(), (0, 11)));
        assert_eq!(x("// $TM_FILENAME ${UNKNOWN:padrão}"), ("// a.rs padrão".into(), (14, 14)));
        assert_eq!(x(r"preço \$5 \}"), ("preço $5 }".into(), (10, 10)));
        assert_eq!(x("sem campos"), ("sem campos".into(), (10, 10)));
        let (t, f) = expand_fields("for ${1:i} in ${2:0..n} {$0} $1", &|_| None);
        assert_eq!(t, "for i in 0..n {} ");
        assert_eq!(f, vec![(4, 5), (9, 13), (15, 15)]);
    }
}
