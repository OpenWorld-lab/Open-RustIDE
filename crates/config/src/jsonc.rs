//! JSON with comments and trailing commas (VS Code `base/common/json.ts` accepts both in
//! settings.json, keybindings.json, launch.json and theme files).

use serde_json::Value;

/// Removes `//` and `/* */` comments and trailing commas, keeping string contents intact.
pub fn strip(src: &str) -> String {
    let b: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == '"' {
            out.push(c);
            i += 1;
            while i < b.len() {
                out.push(b[i]);
                if b[i] == '\\' && i + 1 < b.len() {
                    out.push(b[i + 1]);
                    i += 2;
                    continue;
                }
                if b[i] == '"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if c == '/' && i + 1 < b.len() && b[i + 1] == '/' {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && i + 1 < b.len() && b[i + 1] == '*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                i += 1;
            }
            i += 2;
            continue;
        }
        if c == ',' {
            // Trailing comma: next significant char closes an object or array.
            let mut j = i + 1;
            loop {
                while j < b.len() && b[j].is_whitespace() {
                    j += 1;
                }
                if j + 1 < b.len() && b[j] == '/' && b[j + 1] == '/' {
                    while j < b.len() && b[j] != '\n' {
                        j += 1;
                    }
                    continue;
                }
                if j + 1 < b.len() && b[j] == '/' && b[j + 1] == '*' {
                    j += 2;
                    while j + 1 < b.len() && !(b[j] == '*' && b[j + 1] == '/') {
                        j += 1;
                    }
                    j += 2;
                    continue;
                }
                break;
            }
            if j < b.len() && (b[j] == '}' || b[j] == ']') {
                i += 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

pub fn parse(src: &str) -> Result<Value, String> {
    let s = strip(src.trim_start_matches('\u{feff}'));
    if s.trim().is_empty() {
        return Ok(Value::Object(Default::default()));
    }
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comments_and_commas() {
        let v = parse("{ // c\n \"a\": \"//x\", /* b */ \"b\": [1,2,], }").unwrap();
        assert_eq!(v["a"], "//x");
        assert_eq!(v["b"][1], 2);
    }
}
