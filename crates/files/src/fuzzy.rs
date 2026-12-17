//! Fuzzy matching for quick open and the command palette, in the spirit of VS Code's
//! `fuzzyScorer.ts`: every query char must appear in order; consecutive matches, matches at
//! word starts / after separators and in the file name score higher.

pub fn score(query: &str, target: &str) -> Option<(i32, Vec<usize>)> {
    if query.is_empty() {
        return Some((0, Vec::new()));
    }
    let q: Vec<char> = query.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
    let t: Vec<char> = target.chars().collect();
    let tl: Vec<char> = target.to_lowercase().chars().collect();
    if tl.len() != t.len() {
        return None;
    }
    let name_start = target.rfind(['/', '\\']).map(|i| target[..=i].chars().count()).unwrap_or(0);
    let mut positions = Vec::with_capacity(q.len());
    let mut score = 0i32;
    let mut ti = 0;
    let mut prev: Option<usize> = None;
    for &qc in &q {
        let mut found = None;
        while ti < tl.len() {
            if tl[ti] == qc {
                found = Some(ti);
                ti += 1;
                break;
            }
            ti += 1;
        }
        let i = found?;
        let mut s = 1;
        if prev == Some(i.wrapping_sub(1)) {
            s += 5;
        }
        let at_start = i == 0 || matches!(t[i - 1], '/' | '\\' | '_' | '-' | '.' | ' ') || (t[i].is_uppercase() && !t[i - 1].is_uppercase());
        if at_start {
            s += 8;
        }
        if i >= name_start {
            s += 3;
        }
        if t[i] == qc {
            s += 1;
        }
        score += s;
        positions.push(i);
        prev = Some(i);
    }
    score -= (t.len() as i32) / 8;
    Some((score, positions))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ranking() {
        let (a, _) = score("main", "src/main.rs").unwrap();
        let (b, _) = score("main", "src/mxaxixn.rs").unwrap();
        assert!(a > b);
        assert!(score("zz", "abc").is_none());
    }
}
