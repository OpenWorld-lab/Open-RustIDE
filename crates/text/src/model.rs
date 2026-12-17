//! Text model: buffer + EOL + version ids + undo/redo (VS Code `textModel.ts`,
//! `editStack.ts`). Positions are (line, column) with the column counted in chars.

use crate::piece_table::PieceTable;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default, Hash)]
pub struct Position {
    pub line: usize,
    pub col: usize,
}

impl Position {
    pub fn new(line: usize, col: usize) -> Self {
        Position { line, col }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Selection {
    pub anchor: Position,
    pub head: Position,
    /// Column remembered while moving up/down through shorter lines.
    pub preferred_col: Option<usize>,
}

impl Selection {
    pub fn caret(p: Position) -> Self {
        Selection { anchor: p, head: p, preferred_col: None }
    }
    pub fn new(anchor: Position, head: Position) -> Self {
        Selection { anchor, head, preferred_col: None }
    }
    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }
    pub fn start(&self) -> Position {
        self.anchor.min(self.head)
    }
    pub fn end(&self) -> Position {
        self.anchor.max(self.head)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eol {
    Lf,
    CrLf,
}

impl Eol {
    pub fn as_str(self) -> &'static str {
        match self {
            Eol::Lf => "\n",
            Eol::CrLf => "\r\n",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Eol::Lf => "LF",
            Eol::CrLf => "CRLF",
        }
    }
}

/// One replacement, in byte offsets of the text before the edit.
#[derive(Clone, Debug)]
pub struct Edit {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

#[derive(Clone, Debug)]
struct Record {
    /// Offset in the text after the whole group was applied.
    final_start: usize,
    inserted: String,
    deleted: String,
    /// Offset in the text before the group.
    orig_start: usize,
}

#[derive(Clone, Debug)]
pub struct UndoGroup {
    records: Vec<Record>,
    pub selections_before: Vec<Selection>,
    pub selections_after: Vec<Selection>,
    pub kind: EditKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditKind {
    Typing,
    Other,
}

pub struct TextModel {
    pub buffer: PieceTable,
    pub eol: Eol,
    pub version: u64,
    pub saved_version: u64,
    undo: Vec<UndoGroup>,
    redo: Vec<UndoGroup>,
    /// When false the next typing edit opens a new undo group (set by cursor moves).
    pub can_merge_typing: bool,
    pub had_bom: bool,
}

impl TextModel {
    /// Loads text, detecting the EOL from the first line break (VS Code uses `files.eol` when
    /// there is none; that default is "auto" = the OS's) and normalising every break to it.
    pub fn new(text: &str) -> Self {
        let had_bom = text.starts_with('\u{feff}');
        let text = text.trim_start_matches('\u{feff}');
        let eol = match text.find('\n') {
            Some(i) if i > 0 && text.as_bytes()[i - 1] == b'\r' => Eol::CrLf,
            Some(_) => Eol::Lf,
            None => {
                if cfg!(windows) {
                    Eol::CrLf
                } else {
                    Eol::Lf
                }
            }
        };
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        TextModel {
            buffer: PieceTable::new(&normalized),
            eol,
            version: 1,
            saved_version: 1,
            undo: Vec::new(),
            redo: Vec::new(),
            can_merge_typing: false,
            had_bom,
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.version != self.saved_version
    }

    pub fn mark_saved(&mut self) {
        self.saved_version = self.version;
    }

    /// The text to write to disk, with the model's EOL.
    pub fn text_for_save(&self) -> String {
        let t = self.buffer.text();
        let mut out = if self.eol == Eol::CrLf { t.replace('\n', "\r\n") } else { t };
        if self.had_bom {
            out.insert(0, '\u{feff}');
        }
        out
    }

    pub fn text(&self) -> String {
        self.buffer.text()
    }

    pub fn line_count(&self) -> usize {
        self.buffer.line_count()
    }

    pub fn line(&self, line: usize) -> String {
        self.buffer.line(line)
    }

    pub fn line_len_chars(&self, line: usize) -> usize {
        self.line(line).chars().count()
    }

    pub fn clamp(&self, p: Position) -> Position {
        let line = p.line.min(self.line_count() - 1);
        let col = p.col.min(self.line_len_chars(line));
        Position { line, col }
    }

    pub fn offset_of(&self, p: Position) -> usize {
        let p = self.clamp(p);
        let start = self.buffer.line_start(p.line);
        let line = self.line(p.line);
        let byte = line.char_indices().nth(p.col).map(|(i, _)| i).unwrap_or(line.len());
        start + byte
    }

    pub fn position_of(&self, offset: usize) -> Position {
        let offset = offset.min(self.buffer.len());
        let line = self.buffer.line_of_offset(offset);
        let start = self.buffer.line_start(line);
        let text = self.line(line);
        let rel = (offset - start).min(text.len());
        let col = text[..floor_char(&text, rel)].chars().count();
        Position { line, col }
    }

    pub fn text_in(&self, a: Position, b: Position) -> String {
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        self.buffer.slice(self.offset_of(a)..self.offset_of(b))
    }

    /// Applies non-overlapping edits (any order) as one undo group.
    /// Returns, for each edit in ascending order, its start offset in the new text.
    pub fn apply(
        &mut self,
        mut edits: Vec<Edit>,
        selections_before: Vec<Selection>,
        kind: EditKind,
    ) -> Vec<usize> {
        edits.sort_by_key(|e| e.start);
        let mut records = Vec::with_capacity(edits.len());
        let mut new_starts = Vec::with_capacity(edits.len());
        let mut delta: isize = 0;
        for e in &edits {
            let deleted = self.buffer.slice(e.start..e.end);
            let final_start = (e.start as isize + delta) as usize;
            new_starts.push(final_start);
            delta += e.text.len() as isize - (e.end - e.start) as isize;
            records.push(Record { final_start, inserted: e.text.clone(), deleted, orig_start: e.start });
        }
        for r in records.iter().rev() {
            self.buffer.replace(r.orig_start..r.orig_start + r.deleted.len(), &r.inserted);
        }
        if records.iter().all(|r| r.inserted.is_empty() && r.deleted.is_empty()) {
            return new_starts;
        }
        self.version += 1;
        self.redo.clear();
        let merge = kind == EditKind::Typing
            && self.can_merge_typing
            && self.undo.last().map(|g| g.kind == EditKind::Typing).unwrap_or(false);
        if merge {
            // Typing continues the previous group: replay is still correct because each
            // group's records are in its own coordinates; keep them as a sub-sequence.
            let g = self.undo.last_mut().unwrap();
            g.records.push(Record { final_start: usize::MAX, inserted: String::new(), deleted: String::new(), orig_start: usize::MAX });
            g.records.extend(records);
        } else {
            self.undo.push(UndoGroup { records, selections_before, selections_after: Vec::new(), kind });
        }
        self.can_merge_typing = kind == EditKind::Typing;
        if self.buffer.piece_count() > 8192 {
            self.buffer.compact();
        }
        new_starts
    }

    pub fn set_selections_after(&mut self, sels: &[Selection]) {
        if let Some(g) = self.undo.last_mut() {
            g.selections_after = sels.to_vec();
        }
    }

    fn split_batches(records: &[Record]) -> Vec<&[Record]> {
        records.split(|r| r.orig_start == usize::MAX).collect()
    }

    pub fn undo(&mut self) -> Option<Vec<Selection>> {
        let g = self.undo.pop()?;
        for batch in Self::split_batches(&g.records).into_iter().rev() {
            for r in batch.iter().rev() {
                self.buffer.replace(r.final_start..r.final_start + r.inserted.len(), &r.deleted);
            }
        }
        self.version += 1;
        self.can_merge_typing = false;
        let sels = g.selections_before.clone();
        self.redo.push(g);
        Some(sels)
    }

    pub fn redo(&mut self) -> Option<Vec<Selection>> {
        let g = self.redo.pop()?;
        for batch in Self::split_batches(&g.records) {
            for r in batch.iter().rev() {
                self.buffer.replace(r.orig_start..r.orig_start + r.deleted.len(), &r.inserted);
            }
        }
        self.version += 1;
        self.can_merge_typing = false;
        let sels = g.selections_after.clone();
        self.undo.push(g);
        Some(sels)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

pub(crate) fn floor_char(s: &str, mut i: usize) -> usize {
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eol_and_positions() {
        let m = TextModel::new("a\r\nbé\r\nc");
        assert_eq!(m.eol, Eol::CrLf);
        assert_eq!(m.line(1), "bé");
        let off = m.offset_of(Position::new(1, 2));
        assert_eq!(m.position_of(off), Position::new(1, 2));
        assert_eq!(m.text_for_save(), "a\r\nbé\r\nc");
    }

    #[test]
    fn undo_redo_multi_edit() {
        let mut m = TextModel::new("one two three");
        m.apply(
            vec![Edit { start: 0, end: 3, text: "1".into() }, Edit { start: 8, end: 13, text: "3!".into() }],
            vec![],
            EditKind::Other,
        );
        assert_eq!(m.text(), "1 two 3!");
        m.undo();
        assert_eq!(m.text(), "one two three");
        m.redo();
        assert_eq!(m.text(), "1 two 3!");
    }

    #[test]
    fn typing_merges() {
        let mut m = TextModel::new("");
        for (i, c) in "abc".chars().enumerate() {
            m.apply(vec![Edit { start: i, end: i, text: c.to_string() }], vec![], EditKind::Typing);
        }
        assert_eq!(m.text(), "abc");
        m.undo();
        assert_eq!(m.text(), "");
        m.redo();
        assert_eq!(m.text(), "abc");
    }
}
