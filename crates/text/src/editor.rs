//! Editor state: one model plus its cursors and the commands that act on them
//! (VS Code `cursor.ts`, `cursorTypeOperations.ts`, `cursorMoveOperations.ts`,
//! `cursorDeleteOperations.ts`, `linesOperations.ts`, `commentLineCommand`).

use crate::model::{floor_char, Edit, EditKind, Position, Selection, TextModel};
use crate::word::{word_at, word_end_right, word_start_left, DEFAULT_WORD_SEPARATORS};

#[derive(Clone, Debug)]
pub struct EditorOptions {
    pub tab_size: usize,
    pub insert_spaces: bool,
    pub auto_closing_brackets: bool,
    pub auto_indent: bool,
    pub word_separators: String,
    /// Copy/cut with an empty selection takes the whole line (`editor.emptySelectionClipboard`).
    pub empty_selection_clipboard: bool,
    pub trim_auto_whitespace: bool,
}

impl Default for EditorOptions {
    fn default() -> Self {
        EditorOptions {
            tab_size: 4,
            insert_spaces: true,
            auto_closing_brackets: true,
            auto_indent: true,
            word_separators: DEFAULT_WORD_SEPARATORS.to_string(),
            empty_selection_clipboard: true,
            trim_auto_whitespace: true,
        }
    }
}

const PAIRS: [(char, char); 6] = [('(', ')'), ('[', ']'), ('{', '}'), ('"', '"'), ('\'', '\''), ('`', '`')];

pub struct EditorState {
    pub model: TextModel,
    pub selections: Vec<Selection>,
    pub options: EditorOptions,
    /// Line comment token of the language (`//`, `#`, `--`...), if any.
    pub line_comment: Option<String>,
    pub block_comment: Option<(String, String)>,
}

fn chars(s: &str) -> Vec<char> {
    s.chars().collect()
}

impl EditorState {
    pub fn new(model: TextModel) -> Self {
        EditorState {
            model,
            selections: vec![Selection::default()],
            options: EditorOptions::default(),
            line_comment: Some("//".into()),
            block_comment: Some(("/*".into(), "*/".into())),
        }
    }

    pub fn primary(&self) -> Selection {
        *self.selections.last().unwrap()
    }

    fn line_chars(&self, line: usize) -> Vec<char> {
        chars(&self.model.line(line))
    }

    pub fn set_cursor(&mut self, p: Position, extend: bool) {
        let p = self.model.clamp(p);
        let mut s = self.primary();
        if extend {
            s.head = p;
        } else {
            s = Selection::caret(p);
        }
        s.preferred_col = None;
        self.selections = vec![s];
        self.model.can_merge_typing = false;
    }

    pub fn add_cursor(&mut self, p: Position) {
        let p = self.model.clamp(p);
        self.selections.push(Selection::caret(p));
        self.normalize();
    }

    /// Sorts selections and merges the ones that overlap (VS Code keeps the primary last).
    pub fn normalize(&mut self) {
        if self.selections.len() < 2 {
            return;
        }
        let primary = self.primary();
        let mut v = self.selections.clone();
        v.sort_by_key(|s| s.start());
        let mut out: Vec<Selection> = Vec::new();
        for s in v {
            if let Some(last) = out.last_mut() {
                if s.start() < last.end() || (s.start() == last.end() && (s.is_empty() || last.is_empty()) && s.start() == last.start()) {
                    let start = last.start().min(s.start());
                    let end = last.end().max(s.end());
                    *last = Selection::new(start, end);
                    continue;
                }
            }
            out.push(s);
        }
        // Move the selection that contains the primary head last.
        if let Some(i) = out.iter().position(|s| s.start() <= primary.head && primary.head <= s.end()) {
            let p = out.remove(i);
            out.push(p);
        }
        self.selections = out;
    }

    // ----- edits ---------------------------------------------------------------------------

    /// Replaces each selection with the text returned by `f` and puts the caret at the
    /// returned char offset inside that text (or selects the inserted range when `select`).
    fn edit_each<F>(&mut self, kind: EditKind, mut f: F)
    where
        F: FnMut(&EditorState, &Selection) -> (Position, Position, String, usize),
    {
        let before = self.selections.clone();
        let mut items: Vec<(usize, usize, String, usize)> = Vec::new();
        for s in &self.selections {
            let (a, b, text, caret_chars) = f(self, s);
            let start = self.model.offset_of(a);
            let end = self.model.offset_of(b);
            let caret_bytes = text.char_indices().nth(caret_chars).map(|(i, _)| i).unwrap_or(text.len());
            items.push((start, end, text, caret_bytes));
        }
        items.sort_by_key(|i| i.0);
        items.dedup_by(|b, a| b.0 < a.1 || (b.0 == a.0 && b.1 == a.1));
        let edits: Vec<Edit> = items.iter().map(|(s, e, t, _)| Edit { start: *s, end: *e, text: t.clone() }).collect();
        let starts = self.model.apply(edits, before, kind);
        self.selections = items
            .iter()
            .zip(starts)
            .map(|((_, _, _, caret), st)| Selection::caret(self.model.position_of(st + caret)))
            .collect();
        self.model.set_selections_after(&self.selections);
    }

    pub fn type_text(&mut self, text: &str) {
        if text == "\n" || text == "\r\n" {
            return self.newline();
        }
        let auto = self.options.auto_closing_brackets;
        let single: Option<char> = {
            let mut it = text.chars();
            match (it.next(), it.next()) {
                (Some(c), None) => Some(c),
                _ => None,
            }
        };
        // Over-type a closing character that was auto-inserted.
        if let Some(c) = single {
            if auto && self.selections.iter().all(|s| s.is_empty()) && PAIRS.iter().any(|p| p.1 == c) {
                let all_next = self.selections.iter().all(|s| {
                    let l = self.line_chars(s.head.line);
                    l.get(s.head.col) == Some(&c)
                });
                let is_quote = PAIRS.iter().any(|p| p.0 == c && p.1 == c);
                if all_next && (!is_quote || true) {
                    for s in &mut self.selections {
                        *s = Selection::caret(Position::new(s.head.line, s.head.col + 1));
                    }
                    self.model.can_merge_typing = false;
                    return;
                }
            }
        }
        self.edit_each(EditKind::Typing, |ed, s| {
            if let Some(c) = single {
                if auto {
                    if let Some(&(open, close)) = PAIRS.iter().find(|p| p.0 == c) {
                        if !s.is_empty() {
                            // Surround the selection.
                            let inner = ed.model.text_in(s.start(), s.end());
                            let n = inner.chars().count();
                            return (s.start(), s.end(), format!("{open}{inner}{close}"), n + 2);
                        }
                        let l = ed.line_chars(s.head.line);
                        let next = l.get(s.head.col).copied();
                        let prev = if s.head.col > 0 { l.get(s.head.col - 1).copied() } else { None };
                        let next_ok = next.map(|n| n.is_whitespace() || ")]};,".contains(n)).unwrap_or(true);
                        let quote_ok = open != close || prev.map(|p| !p.is_alphanumeric() && p != open).unwrap_or(true);
                        if next_ok && quote_ok {
                            return (s.head, s.head, format!("{open}{close}"), 1);
                        }
                    }
                }
            }
            (s.start(), s.end(), text.to_string(), text.chars().count())
        });
    }

    fn indent_unit(&self) -> String {
        if self.options.insert_spaces {
            " ".repeat(self.options.tab_size)
        } else {
            "\t".into()
        }
    }

    pub fn newline(&mut self) {
        let unit = self.indent_unit();
        let auto = self.options.auto_indent;
        self.edit_each(EditKind::Other, |ed, s| {
            let l = ed.line_chars(s.start().line);
            let indent: String = if auto { l.iter().take_while(|c| **c == ' ' || **c == '\t').collect() } else { String::new() };
            let col = s.start().col;
            let before = l[..col.min(l.len())].iter().rev().find(|c| !c.is_whitespace()).copied();
            let after = l.get(s.end().col).copied();
            let opens = matches!(before, Some('{') | Some('(') | Some('[') | Some(':'))
                && !(before == Some(':') && !ed.line_comment.as_deref().map(|c| c == "#").unwrap_or(false));
            if auto && opens {
                let inner = format!("\n{indent}{unit}");
                let closes = matches!((before, after), (Some('{'), Some('}')) | (Some('('), Some(')')) | (Some('['), Some(']')));
                if closes {
                    let n = inner.chars().count();
                    return (s.start(), s.end(), format!("{inner}\n{indent}"), n);
                }
                let n = inner.chars().count();
                return (s.start(), s.end(), inner, n);
            }
            let t = format!("\n{indent}");
            let n = t.chars().count();
            (s.start(), s.end(), t, n)
        });
    }

    pub fn backspace(&mut self) {
        let tab = self.options.tab_size;
        let spaces = self.options.insert_spaces;
        let auto = self.options.auto_closing_brackets;
        self.edit_each(EditKind::Other, |ed, s| {
            if !s.is_empty() {
                return (s.start(), s.end(), String::new(), 0);
            }
            let p = s.head;
            if p.col == 0 {
                if p.line == 0 {
                    return (p, p, String::new(), 0);
                }
                let prev_len = ed.model.line_len_chars(p.line - 1);
                return (Position::new(p.line - 1, prev_len), p, String::new(), 0);
            }
            let l = ed.line_chars(p.line);
            // Delete an auto-closed pair at once.
            if auto {
                if let (Some(&a), Some(&b)) = (l.get(p.col - 1), l.get(p.col)) {
                    if PAIRS.iter().any(|pr| pr.0 == a && pr.1 == b) {
                        return (Position::new(p.line, p.col - 1), Position::new(p.line, p.col + 1), String::new(), 0);
                    }
                }
            }
            // In leading spaces, delete to the previous tab stop (useTabStops).
            if spaces && l[..p.col].iter().all(|c| *c == ' ') {
                let target = ((p.col - 1) / tab) * tab;
                return (Position::new(p.line, target), p, String::new(), 0);
            }
            (Position::new(p.line, p.col - 1), p, String::new(), 0)
        });
    }

    pub fn delete_forward(&mut self) {
        self.edit_each(EditKind::Other, |ed, s| {
            if !s.is_empty() {
                return (s.start(), s.end(), String::new(), 0);
            }
            let p = s.head;
            let len = ed.model.line_len_chars(p.line);
            if p.col >= len {
                if p.line + 1 >= ed.model.line_count() {
                    return (p, p, String::new(), 0);
                }
                return (p, Position::new(p.line + 1, 0), String::new(), 0);
            }
            (p, Position::new(p.line, p.col + 1), String::new(), 0)
        });
    }

    pub fn delete_word_left(&mut self) {
        self.edit_each(EditKind::Other, |ed, s| {
            if !s.is_empty() {
                return (s.start(), s.end(), String::new(), 0);
            }
            let p = s.head;
            if p.col == 0 {
                if p.line == 0 {
                    return (p, p, String::new(), 0);
                }
                return (Position::new(p.line - 1, ed.model.line_len_chars(p.line - 1)), p, String::new(), 0);
            }
            let c = word_start_left(&ed.line_chars(p.line), p.col, &ed.options.word_separators);
            (Position::new(p.line, c), p, String::new(), 0)
        });
    }

    pub fn delete_word_right(&mut self) {
        self.edit_each(EditKind::Other, |ed, s| {
            if !s.is_empty() {
                return (s.start(), s.end(), String::new(), 0);
            }
            let p = s.head;
            let l = ed.line_chars(p.line);
            if p.col >= l.len() {
                if p.line + 1 >= ed.model.line_count() {
                    return (p, p, String::new(), 0);
                }
                return (p, Position::new(p.line + 1, 0), String::new(), 0);
            }
            let c = word_end_right(&l, p.col, &ed.options.word_separators);
            (p, Position::new(p.line, c), String::new(), 0)
        });
    }

    /// Tab: indent selected lines, or insert spaces to the next tab stop.
    pub fn tab(&mut self) {
        if self.selections.iter().any(|s| s.start().line != s.end().line) {
            return self.indent_lines(true);
        }
        let tab = self.options.tab_size;
        let spaces = self.options.insert_spaces;
        self.edit_each(EditKind::Typing, |_, s| {
            let t = if spaces { " ".repeat(tab - s.start().col % tab) } else { "\t".into() };
            let n = t.chars().count();
            (s.start(), s.end(), t, n)
        });
    }

    fn selected_lines(&self) -> Vec<usize> {
        let mut lines: Vec<usize> = Vec::new();
        for s in &self.selections {
            let mut end = s.end().line;
            if end > s.start().line && s.end().col == 0 {
                end -= 1;
            }
            for l in s.start().line..=end {
                lines.push(l);
            }
        }
        lines.sort();
        lines.dedup();
        lines
    }

    /// Indent (`true`) or outdent the lines touched by the selections; selections follow.
    pub fn indent_lines(&mut self, indent: bool) {
        let unit = self.indent_unit();
        let tab = self.options.tab_size;
        let before = self.selections.clone();
        let mut edits = Vec::new();
        let mut shift: std::collections::HashMap<usize, isize> = Default::default();
        for l in self.selected_lines() {
            let line = self.model.line(l);
            let start = self.model.buffer.line_start(l);
            if indent {
                if line.is_empty() {
                    continue;
                }
                edits.push(Edit { start, end: start, text: unit.clone() });
                shift.insert(l, unit.chars().count() as isize);
            } else {
                let n = if line.starts_with('\t') { 1 } else { line.chars().take(tab).take_while(|c| *c == ' ').count() };
                if n > 0 {
                    edits.push(Edit { start, end: start + n, text: String::new() });
                    shift.insert(l, -(n as isize));
                }
            }
        }
        if edits.is_empty() {
            return;
        }
        self.model.apply(edits, before, EditKind::Other);
        let adj = |p: Position| {
            let d = shift.get(&p.line).copied().unwrap_or(0);
            Position::new(p.line, (p.col as isize + d).max(0) as usize)
        };
        for s in &mut self.selections {
            s.anchor = adj(s.anchor);
            s.head = adj(s.head);
        }
        self.model.set_selections_after(&self.selections);
    }

    /// Toggles the line comment on the selected lines (`editor.action.commentLine`).
    pub fn toggle_line_comment(&mut self) {
        let Some(tok) = self.line_comment.clone() else { return };
        let lines = self.selected_lines();
        let all_commented = lines.iter().all(|&l| {
            let t = self.model.line(l);
            t.trim().is_empty() || t.trim_start().starts_with(&tok)
        });
        let min_indent = lines
            .iter()
            .map(|&l| self.model.line(l))
            .filter(|t| !t.trim().is_empty())
            .map(|t| t.chars().take_while(|c| c.is_whitespace()).count())
            .min()
            .unwrap_or(0);
        let before = self.selections.clone();
        let mut edits = Vec::new();
        let mut shift: std::collections::HashMap<usize, (usize, isize)> = Default::default();
        for &l in &lines {
            let t = self.model.line(l);
            if t.trim().is_empty() {
                continue;
            }
            let start = self.model.buffer.line_start(l);
            if all_commented {
                let ws = t.len() - t.trim_start().len();
                let mut n = tok.len();
                if t[ws + n..].starts_with(' ') {
                    n += 1;
                }
                edits.push(Edit { start: start + ws, end: start + ws + n, text: String::new() });
                shift.insert(l, (t[..ws].chars().count(), -(n as isize)));
            } else {
                let byte = t.char_indices().nth(min_indent).map(|(i, _)| i).unwrap_or(t.len());
                let ins = format!("{tok} ");
                shift.insert(l, (min_indent, ins.chars().count() as isize));
                edits.push(Edit { start: start + byte, end: start + byte, text: ins });
            }
        }
        if edits.is_empty() {
            return;
        }
        self.model.apply(edits, before, EditKind::Other);
        let adj = |p: Position| match shift.get(&p.line) {
            Some(&(at, d)) if p.col >= at => Position::new(p.line, (p.col as isize + d).max(at as isize) as usize),
            _ => p,
        };
        for s in &mut self.selections {
            s.anchor = adj(s.anchor);
            s.head = adj(s.head);
        }
        self.model.set_selections_after(&self.selections);
    }

    /// Alt+Up / Alt+Down.
    pub fn move_lines(&mut self, down: bool) {
        let lines = self.selected_lines();
        let (first, last) = (*lines.first().unwrap(), *lines.last().unwrap());
        if (!down && first == 0) || (down && last + 1 >= self.model.line_count()) {
            return;
        }
        let before = self.selections.clone();
        let (a, b) = if down { (first, last + 1) } else { (first - 1, last) };
        let block: Vec<String> = (a..=b).map(|l| self.model.line(l)).collect();
        let mut moved = block.clone();
        if down {
            let x = moved.pop().unwrap();
            moved.insert(0, x);
        } else {
            let x = moved.remove(0);
            moved.push(x);
        }
        let start = self.model.buffer.line_start(a);
        let end = self.model.buffer.line_end(b);
        self.model.apply(vec![Edit { start, end, text: moved.join("\n") }], before, EditKind::Other);
        let d: isize = if down { 1 } else { -1 };
        for s in &mut self.selections {
            s.anchor.line = (s.anchor.line as isize + d) as usize;
            s.head.line = (s.head.line as isize + d) as usize;
        }
        self.model.set_selections_after(&self.selections);
    }

    /// Shift+Alt+Up / Shift+Alt+Down.
    pub fn copy_lines(&mut self, down: bool) {
        let lines = self.selected_lines();
        let (first, last) = (*lines.first().unwrap(), *lines.last().unwrap());
        let text: Vec<String> = (first..=last).map(|l| self.model.line(l)).collect();
        let at = self.model.buffer.line_end(last);
        let before = self.selections.clone();
        self.model.apply(vec![Edit { start: at, end: at, text: format!("\n{}", text.join("\n")) }], before, EditKind::Other);
        if down {
            let n = last - first + 1;
            for s in &mut self.selections {
                s.anchor.line += n;
                s.head.line += n;
            }
        }
        self.model.set_selections_after(&self.selections);
    }

    /// Ctrl+Shift+K.
    pub fn delete_lines(&mut self) {
        let lines = self.selected_lines();
        let (first, last) = (*lines.first().unwrap(), *lines.last().unwrap());
        let before = self.selections.clone();
        let (start, end) = if last + 1 < self.model.line_count() {
            (self.model.buffer.line_start(first), self.model.buffer.line_start(last + 1))
        } else if first > 0 {
            (self.model.buffer.line_end(first - 1), self.model.buffer.len())
        } else {
            (0, self.model.buffer.len())
        };
        self.model.apply(vec![Edit { start, end, text: String::new() }], before, EditKind::Other);
        let line = first.min(self.model.line_count() - 1);
        self.selections = vec![Selection::caret(self.model.clamp(Position::new(line, self.primary().head.col)))];
        self.model.set_selections_after(&self.selections);
    }

    // ----- clipboard -----------------------------------------------------------------------

    pub fn copy_text(&self) -> String {
        if self.selections.iter().all(|s| s.is_empty()) && self.options.empty_selection_clipboard {
            let mut lines: Vec<String> = self.selections.iter().map(|s| self.model.line(s.head.line)).collect();
            lines.dedup();
            return lines.join("\n") + "\n";
        }
        let parts: Vec<String> = self.selections.iter().filter(|s| !s.is_empty()).map(|s| self.model.text_in(s.start(), s.end())).collect();
        parts.join("\n")
    }

    pub fn cut(&mut self) -> String {
        let t = self.copy_text();
        if self.selections.iter().all(|s| s.is_empty()) {
            self.delete_lines();
        } else {
            self.edit_each(EditKind::Other, |_, s| (s.start(), s.end(), String::new(), 0));
        }
        t
    }

    pub fn paste(&mut self, text: &str) {
        let text = text.replace("\r\n", "\n");
        let parts: Vec<&str> = text.trim_end_matches('\n').split('\n').collect();
        let distribute = self.selections.len() > 1 && parts.len() == self.selections.len();
        let mut i = 0;
        self.edit_each(EditKind::Other, |_, s| {
            let t = if distribute { parts[i].to_string() } else { text.clone() };
            i += 1;
            let n = t.chars().count();
            (s.start(), s.end(), t, n)
        });
    }

    pub fn undo(&mut self) {
        if let Some(sels) = self.model.undo() {
            if !sels.is_empty() {
                self.selections = sels.into_iter().map(|s| Selection::new(self.model.clamp(s.anchor), self.model.clamp(s.head))).collect();
            }
        }
        self.clamp_all();
    }

    pub fn redo(&mut self) {
        if let Some(sels) = self.model.redo() {
            if !sels.is_empty() {
                self.selections = sels;
            }
        }
        self.clamp_all();
    }

    fn clamp_all(&mut self) {
        for s in &mut self.selections {
            s.anchor = self.model.clamp(s.anchor);
            s.head = self.model.clamp(s.head);
        }
    }

    // ----- movement ------------------------------------------------------------------------

    fn move_each<F: Fn(&EditorState, &Selection) -> (Position, Option<usize>)>(&mut self, extend: bool, collapse: Option<bool>, f: F) {
        let mut out = Vec::new();
        for s in &self.selections {
            // Left/Right without shift collapse a selection to its start/end.
            if let (false, Some(to_end), false) = (extend, collapse, s.is_empty()) {
                out.push(Selection::caret(if to_end { s.end() } else { s.start() }));
                continue;
            }
            let (p, pref) = f(self, s);
            let p = self.model.clamp(p);
            let mut n = if extend { Selection::new(s.anchor, p) } else { Selection::caret(p) };
            n.preferred_col = pref;
            out.push(n);
        }
        self.selections = out;
        self.normalize();
        self.model.can_merge_typing = false;
    }

    pub fn move_left(&mut self, extend: bool) {
        self.move_each(extend, Some(false), |ed, s| {
            let p = s.head;
            if p.col > 0 {
                (Position::new(p.line, p.col - 1), None)
            } else if p.line > 0 {
                (Position::new(p.line - 1, ed.model.line_len_chars(p.line - 1)), None)
            } else {
                (p, None)
            }
        });
    }

    pub fn move_right(&mut self, extend: bool) {
        self.move_each(extend, Some(true), |ed, s| {
            let p = s.head;
            if p.col < ed.model.line_len_chars(p.line) {
                (Position::new(p.line, p.col + 1), None)
            } else if p.line + 1 < ed.model.line_count() {
                (Position::new(p.line + 1, 0), None)
            } else {
                (p, None)
            }
        });
    }

    pub fn move_vertical(&mut self, delta: isize, extend: bool) {
        self.move_each(extend, None, |ed, s| {
            let p = s.head;
            let pref = s.preferred_col.unwrap_or(p.col);
            let target = p.line as isize + delta;
            if target < 0 {
                return (Position::new(0, 0), None);
            }
            let last = ed.model.line_count() as isize - 1;
            if target > last {
                return (Position::new(last as usize, ed.model.line_len_chars(last as usize)), None);
            }
            let t = target as usize;
            (Position::new(t, pref.min(ed.model.line_len_chars(t))), Some(pref))
        });
    }

    pub fn move_word(&mut self, right: bool, extend: bool) {
        self.move_each(extend, None, |ed, s| {
            let p = s.head;
            let l = ed.line_chars(p.line);
            let seps = &ed.options.word_separators;
            if right {
                if p.col >= l.len() && p.line + 1 < ed.model.line_count() {
                    return (Position::new(p.line + 1, 0), None);
                }
                (Position::new(p.line, word_end_right(&l, p.col, seps)), None)
            } else {
                if p.col == 0 && p.line > 0 {
                    return (Position::new(p.line - 1, ed.model.line_len_chars(p.line - 1)), None);
                }
                (Position::new(p.line, word_start_left(&l, p.col, seps)), None)
            }
        });
    }

    /// Home toggles between the first non-whitespace column and column 0.
    pub fn move_home(&mut self, extend: bool) {
        self.move_each(extend, None, |ed, s| {
            let l = ed.line_chars(s.head.line);
            let first = l.iter().take_while(|c| c.is_whitespace()).count();
            let col = if s.head.col == first { 0 } else { first };
            (Position::new(s.head.line, col), None)
        });
    }

    pub fn move_end(&mut self, extend: bool) {
        self.move_each(extend, None, |ed, s| (Position::new(s.head.line, ed.model.line_len_chars(s.head.line)), Some(usize::MAX)));
    }

    pub fn move_doc(&mut self, end: bool, extend: bool) {
        self.move_each(extend, None, |ed, _| {
            if end {
                let l = ed.model.line_count() - 1;
                (Position::new(l, ed.model.line_len_chars(l)), None)
            } else {
                (Position::new(0, 0), None)
            }
        });
    }

    pub fn select_all(&mut self) {
        let l = self.model.line_count() - 1;
        self.selections = vec![Selection::new(Position::new(0, 0), Position::new(l, self.model.line_len_chars(l)))];
    }

    /// Ctrl+L: select the current line (and extend line by line).
    pub fn expand_line_selection(&mut self) {
        let n = self.model.line_count();
        for s in &mut self.selections {
            let start = Position::new(s.start().line, 0);
            let mut end_line = s.end().line + 1;
            if !s.is_empty() && s.end().col == 0 {
                end_line = s.end().line + 1;
            }
            let end = if end_line < n { Position::new(end_line, 0) } else { Position::new(n - 1, self.model.line_len_chars(n - 1)) };
            *s = Selection::new(start, end);
        }
    }

    /// Selects the word at a position (double click).
    pub fn select_word_at(&mut self, p: Position) {
        let l = self.line_chars(p.line);
        match word_at(&l, p.col, &self.options.word_separators) {
            Some((a, b)) => self.selections = vec![Selection::new(Position::new(p.line, a), Position::new(p.line, b))],
            None => self.set_cursor(p, false),
        }
    }

    pub fn word_at_cursor(&self) -> Option<(Position, Position, String)> {
        let p = self.primary().head;
        let l = self.line_chars(p.line);
        let (a, b) = word_at(&l, p.col, &self.options.word_separators)?;
        Some((Position::new(p.line, a), Position::new(p.line, b), l[a..b].iter().collect()))
    }

    /// Ctrl+D: select the word, or add the next occurrence of the selection.
    pub fn add_next_occurrence(&mut self) {
        let s = self.primary();
        if s.is_empty() {
            if let Some((a, b, _)) = self.word_at_cursor() {
                let last = self.selections.len() - 1;
                self.selections[last] = Selection::new(a, b);
            }
            return;
        }
        let needle = self.model.text_in(s.start(), s.end());
        let text = self.model.text();
        let from = self.model.offset_of(s.end());
        let found = text[from..].find(&needle).map(|i| i + from).or_else(|| text.find(&needle));
        if let Some(off) = found {
            let a = self.model.position_of(off);
            let b = self.model.position_of(off + needle.len());
            if !self.selections.iter().any(|x| x.start() == a) {
                self.selections.push(Selection::new(a, b));
            }
        }
    }

    /// Ctrl+Alt+Up/Down.
    pub fn add_cursor_vertical(&mut self, down: bool) {
        let p = self.primary().head;
        let line = if down { p.line + 1 } else { p.line.wrapping_sub(1) };
        if line < self.model.line_count() {
            let col = p.col.min(self.model.line_len_chars(line));
            self.selections.push(Selection::caret(Position::new(line, col)));
            self.normalize();
        }
    }

    /// Replaces the given byte ranges (find/replace, LSP edits) as one undo group.
    pub fn replace_ranges(&mut self, ranges: Vec<(usize, usize, String)>) {
        let before = self.selections.clone();
        let edits = ranges.into_iter().map(|(s, e, t)| Edit { start: s, end: e, text: t }).collect();
        self.model.apply(edits, before, EditKind::Other);
        self.clamp_all();
        self.model.set_selections_after(&self.selections);
    }

    /// Replaces the whole text (format document), keeping cursors clamped.
    pub fn set_text(&mut self, text: &str) {
        let len = self.model.buffer.len();
        self.replace_ranges(vec![(0, len, text.replace("\r\n", "\n"))]);
    }

    /// Removes trailing whitespace on every line (`files.trimTrailingWhitespace`).
    pub fn trim_trailing_whitespace(&mut self) {
        let mut edits = Vec::new();
        for l in 0..self.model.line_count() {
            let t = self.model.line(l);
            let trimmed = t.trim_end_matches([' ', '\t']);
            if trimmed.len() != t.len() {
                let start = self.model.buffer.line_start(l);
                edits.push((start + trimmed.len(), start + t.len(), String::new()));
            }
        }
        if !edits.is_empty() {
            self.replace_ranges(edits);
        }
    }

    /// Visual column of a char column, expanding tabs.
    pub fn visual_col(&self, line: &str, col: usize) -> usize {
        let mut v = 0;
        for c in line.chars().take(col) {
            v = if c == '\t' { (v / self.options.tab_size + 1) * self.options.tab_size } else { v + 1 };
        }
        v
    }

    /// Char column for a visual column (mouse clicks).
    pub fn col_from_visual(&self, line: &str, vcol: f32) -> usize {
        let mut v = 0usize;
        for (i, c) in line.chars().enumerate() {
            let w = if c == '\t' { (v / self.options.tab_size + 1) * self.options.tab_size - v } else { 1 };
            if vcol < v as f32 + w as f32 / 2.0 {
                return i;
            }
            v += w;
        }
        line.chars().count()
    }

    pub fn byte_col(&self, line: &str, col: usize) -> usize {
        floor_char(line, line.char_indices().nth(col).map(|(i, _)| i).unwrap_or(line.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ed(t: &str) -> EditorState {
        EditorState::new(TextModel::new(t))
    }

    #[test]
    fn typing_and_pairs() {
        let mut e = ed("");
        e.type_text("f");
        e.type_text("(");
        assert_eq!(e.model.text(), "f()");
        e.type_text("x");
        e.type_text(")");
        assert_eq!(e.model.text(), "f(x)");
        assert_eq!(e.primary().head.col, 4);
        e.undo();
        assert_eq!(e.model.text(), "");
    }

    #[test]
    fn newline_indent_between_braces() {
        let mut e = ed("fn a() {}");
        e.set_cursor(Position::new(0, 8), false);
        e.newline();
        assert_eq!(e.model.text(), "fn a() {\n    \n}");
        assert_eq!(e.primary().head, Position::new(1, 4));
    }

    #[test]
    fn multi_cursor_typing() {
        let mut e = ed("a\nb\nc");
        e.set_cursor(Position::new(0, 1), false);
        e.add_cursor_vertical(true);
        e.add_cursor_vertical(true);
        e.type_text(";");
        assert_eq!(e.model.text(), "a;\nb;\nc;");
    }

    #[test]
    fn comment_and_move_lines() {
        let mut e = ed("x\n  y");
        e.select_all();
        e.toggle_line_comment();
        assert_eq!(e.model.text(), "// x\n//   y");
        e.toggle_line_comment();
        assert_eq!(e.model.text(), "x\n  y");
        e.set_cursor(Position::new(0, 0), false);
        e.move_lines(true);
        assert_eq!(e.model.text(), "  y\nx");
    }

    #[test]
    fn backspace_tab_stops() {
        let mut e = ed("      x");
        e.set_cursor(Position::new(0, 6), false);
        e.backspace();
        assert_eq!(e.model.text(), "    x");
    }

    #[test]
    fn ctrl_d() {
        let mut e = ed("foo bar foo");
        e.add_next_occurrence();
        e.add_next_occurrence();
        assert_eq!(e.selections.len(), 2);
        e.type_text("x");
        assert_eq!(e.model.text(), "x bar x");
    }
}
