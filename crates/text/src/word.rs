//! Word boundaries. The default separators are VS Code's `editor.wordSeparators`.

pub const DEFAULT_WORD_SEPARATORS: &str = "`~!@#$%^&*()-=+[{]}\\|;:'\",.<>/?";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CharClass {
    Word,
    Separator,
    Whitespace,
}

pub fn classify(c: char, separators: &str) -> CharClass {
    if c.is_whitespace() {
        CharClass::Whitespace
    } else if separators.contains(c) {
        CharClass::Separator
    } else {
        CharClass::Word
    }
}

/// Column of the start of the word left of `col` (ctrl+left): skip whitespace, then one class run.
pub fn word_start_left(line: &[char], col: usize, seps: &str) -> usize {
    let mut i = col.min(line.len());
    while i > 0 && classify(line[i - 1], seps) == CharClass::Whitespace {
        i -= 1;
    }
    if i == 0 {
        return 0;
    }
    let cls = classify(line[i - 1], seps);
    while i > 0 && classify(line[i - 1], seps) == cls {
        i -= 1;
    }
    i
}

/// Column of the end of the word right of `col` (ctrl+right).
pub fn word_end_right(line: &[char], col: usize, seps: &str) -> usize {
    let mut i = col.min(line.len());
    while i < line.len() && classify(line[i], seps) == CharClass::Whitespace {
        i += 1;
    }
    if i >= line.len() {
        return line.len();
    }
    let cls = classify(line[i], seps);
    while i < line.len() && classify(line[i], seps) == cls {
        i += 1;
    }
    i
}

/// The word touching `col`, as a column range.
pub fn word_at(line: &[char], col: usize, seps: &str) -> Option<(usize, usize)> {
    let is_word = |c: char| classify(c, seps) == CharClass::Word;
    let col = col.min(line.len());
    let probe = if col < line.len() && is_word(line[col]) {
        col
    } else if col > 0 && is_word(line[col - 1]) {
        col - 1
    } else {
        return None;
    };
    let mut s = probe;
    while s > 0 && is_word(line[s - 1]) {
        s -= 1;
    }
    let mut e = probe;
    while e < line.len() && is_word(line[e]) {
        e += 1;
    }
    Some((s, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words() {
        let l: Vec<char> = "let foo_bar = a.b;".chars().collect();
        assert_eq!(word_end_right(&l, 3, DEFAULT_WORD_SEPARATORS), 11);
        assert_eq!(word_start_left(&l, 11, DEFAULT_WORD_SEPARATORS), 4);
        assert_eq!(word_at(&l, 6, DEFAULT_WORD_SEPARATORS), Some((4, 11)));
    }
}
