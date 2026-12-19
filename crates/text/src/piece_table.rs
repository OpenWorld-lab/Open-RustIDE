//! Piece table buffer.
//!
//! Same idea as VS Code's piece tree (`pieceTreeBase.ts`): the file is loaded once into
//! an original buffer that never changes, typed text is appended to an `added` buffer,
//! and the document is a sequence of pieces pointing into either. Each buffer keeps the
//! sorted byte offsets of its line feeds, so a piece's line-feed count is two binary
//! searches and the document's line starts are rebuilt from those lists without scanning
//! text. VS Code keeps the pieces in a red-black tree; here they are a vector with a lazily
//! rebuilt line-start index (see docs/DECISOES.md).
//!
//! Text is stored with `\n` line endings; the model converts EOL on load and save.

use std::cell::RefCell;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Buf {
    Original,
    Added,
}

#[derive(Clone, Copy, Debug)]
struct Piece {
    buf: Buf,
    start: usize,
    len: usize,
    lf: usize,
}

#[derive(Debug, Default)]
pub struct PieceTable {
    original: String,
    added: String,
    original_lf: Vec<usize>,
    added_lf: Vec<usize>,
    pieces: Vec<Piece>,
    len: usize,
    lf_total: usize,
    line_starts: RefCell<Option<Vec<usize>>>,
}

fn lf_offsets(s: &str, base: usize, out: &mut Vec<usize>) {
    for (i, b) in s.bytes().enumerate() {
        if b == b'\n' {
            out.push(base + i);
        }
    }
}

impl PieceTable {
    pub fn new(text: &str) -> Self {
        let mut original_lf = Vec::new();
        lf_offsets(text, 0, &mut original_lf);
        let mut t = PieceTable {
            original: text.to_string(),
            added: String::new(),
            lf_total: original_lf.len(),
            original_lf,
            added_lf: Vec::new(),
            pieces: Vec::new(),
            len: text.len(),
            line_starts: RefCell::new(None),
        };
        if !text.is_empty() {
            t.pieces.push(Piece { buf: Buf::Original, start: 0, len: text.len(), lf: t.lf_total });
        }
        t
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn piece_count(&self) -> usize {
        self.pieces.len()
    }

    pub fn line_count(&self) -> usize {
        self.lf_total + 1
    }

    fn buf(&self, b: Buf) -> &str {
        match b {
            Buf::Original => &self.original,
            Buf::Added => &self.added,
        }
    }

    fn lfs(&self, b: Buf) -> &[usize] {
        match b {
            Buf::Original => &self.original_lf,
            Buf::Added => &self.added_lf,
        }
    }

    fn count_lf(&self, b: Buf, start: usize, len: usize) -> usize {
        let v = self.lfs(b);
        let lo = v.partition_point(|&p| p < start);
        let hi = v.partition_point(|&p| p < start + len);
        hi - lo
    }

    fn make_piece(&self, buf: Buf, start: usize, len: usize) -> Piece {
        Piece { buf, start, len, lf: self.count_lf(buf, start, len) }
    }

    /// Keeps the line-start index right after inserting `text` at `offset`, instead of
    /// throwing it away: lines after the edit move by the inserted length and each new line
    /// feed adds a start. Rebuilding cost a full pass over the document per keystroke.
    fn index_insert(&mut self, offset: usize, text: &str) {
        let Some(v) = self.line_starts.get_mut().as_mut() else { return };
        let at = v.partition_point(|&s| s <= offset);
        let n = text.len();
        for s in &mut v[at..] {
            *s += n;
        }
        let new: Vec<usize> = text.bytes().enumerate().filter(|(_, b)| *b == b'\n').map(|(i, _)| offset + i + 1).collect();
        if !new.is_empty() {
            v.splice(at..at, new);
        }
    }

    /// Same for deleting `start..end`: starts whose line feed was deleted go away.
    fn index_delete(&mut self, start: usize, end: usize) {
        let Some(v) = self.line_starts.get_mut().as_mut() else { return };
        let lo = v.partition_point(|&s| s <= start);
        let hi = v.partition_point(|&s| s <= end);
        v.drain(lo..hi);
        let n = end - start;
        for s in &mut v[lo..] {
            *s -= n;
        }
    }

    /// Inserts `text` at byte `offset` (clamped to the document length).
    pub fn insert(&mut self, offset: usize, text: &str) {
        if text.is_empty() {
            return;
        }
        let offset = offset.min(self.len);
        let add_start = self.added.len();
        self.added.push_str(text);
        lf_offsets(text, add_start, &mut self.added_lf);
        let new_lf = self.count_lf(Buf::Added, add_start, text.len());

        // Find the piece that contains `offset`.
        let mut acc = 0;
        let mut idx = self.pieces.len();
        let mut inner = 0;
        for (i, p) in self.pieces.iter().enumerate() {
            if offset <= acc + p.len {
                idx = i;
                inner = offset - acc;
                break;
            }
            acc += p.len;
        }

        if idx < self.pieces.len() {
            let p = self.pieces[idx];
            // Typing at the end of the last added piece extends it instead of adding a piece.
            if inner == p.len && p.buf == Buf::Added && p.start + p.len == add_start {
                self.pieces[idx].len += text.len();
                self.pieces[idx].lf += new_lf;
            } else if inner == 0 {
                self.pieces.insert(idx, Piece { buf: Buf::Added, start: add_start, len: text.len(), lf: new_lf });
            } else if inner == p.len {
                self.pieces.insert(idx + 1, Piece { buf: Buf::Added, start: add_start, len: text.len(), lf: new_lf });
            } else {
                let left = self.make_piece(p.buf, p.start, inner);
                let right = self.make_piece(p.buf, p.start + inner, p.len - inner);
                let mid = Piece { buf: Buf::Added, start: add_start, len: text.len(), lf: new_lf };
                self.pieces.splice(idx..idx + 1, [left, mid, right]);
            }
        } else {
            self.pieces.push(Piece { buf: Buf::Added, start: add_start, len: text.len(), lf: new_lf });
        }
        self.len += text.len();
        self.lf_total += new_lf;
        self.index_insert(offset, text);
    }

    /// Deletes the byte range (clamped).
    pub fn delete(&mut self, range: Range<usize>) {
        let start = range.start.min(self.len);
        let end = range.end.min(self.len);
        if start >= end {
            return;
        }
        let mut out: Vec<Piece> = Vec::with_capacity(self.pieces.len() + 1);
        let mut acc = 0;
        for p in self.pieces.clone() {
            let ps = acc;
            let pe = acc + p.len;
            acc = pe;
            if pe <= start || ps >= end {
                out.push(p);
                continue;
            }
            if ps < start {
                out.push(self.make_piece(p.buf, p.start, start - ps));
            }
            if pe > end {
                let cut = end - ps;
                out.push(self.make_piece(p.buf, p.start + cut, p.len - cut));
            }
        }
        self.pieces = out;
        self.len -= end - start;
        self.lf_total = self.pieces.iter().map(|p| p.lf).sum();
        self.index_delete(start, end);
    }

    pub fn replace(&mut self, range: Range<usize>, text: &str) {
        let s = range.start;
        self.delete(range);
        self.insert(s, text);
    }

    /// The text of a byte range.
    pub fn slice(&self, range: Range<usize>) -> String {
        let start = range.start.min(self.len);
        let end = range.end.min(self.len);
        let mut s = String::with_capacity(end.saturating_sub(start));
        if start >= end {
            return s;
        }
        let mut acc = 0;
        for p in &self.pieces {
            let ps = acc;
            let pe = acc + p.len;
            acc = pe;
            if pe <= start {
                continue;
            }
            if ps >= end {
                break;
            }
            let a = start.max(ps) - ps;
            let b = end.min(pe) - ps;
            s.push_str(&self.buf(p.buf)[p.start + a..p.start + b]);
        }
        s
    }

    pub fn text(&self) -> String {
        self.slice(0..self.len)
    }

    fn ensure_line_starts(&self) {
        if self.line_starts.borrow().is_some() {
            return;
        }
        let mut starts = Vec::with_capacity(self.lf_total + 1);
        starts.push(0);
        let mut acc = 0;
        for p in &self.pieces {
            if p.lf > 0 {
                let v = self.lfs(p.buf);
                let lo = v.partition_point(|&x| x < p.start);
                for &nl in &v[lo..lo + p.lf] {
                    starts.push(acc + (nl - p.start) + 1);
                }
            }
            acc += p.len;
        }
        *self.line_starts.borrow_mut() = Some(starts);
    }

    /// Byte offset where 0-based `line` starts.
    pub fn line_start(&self, line: usize) -> usize {
        self.ensure_line_starts();
        let ls = self.line_starts.borrow();
        let v = ls.as_ref().unwrap();
        if line >= v.len() {
            self.len
        } else {
            v[line]
        }
    }

    /// Byte offset of the end of `line`, before its line feed.
    pub fn line_end(&self, line: usize) -> usize {
        if line + 1 >= self.line_count() {
            self.len
        } else {
            self.line_start(line + 1) - 1
        }
    }

    pub fn line(&self, line: usize) -> String {
        if line >= self.line_count() {
            return String::new();
        }
        self.slice(self.line_start(line)..self.line_end(line))
    }

    /// The 0-based line holding byte `offset`.
    pub fn line_of_offset(&self, offset: usize) -> usize {
        self.ensure_line_starts();
        let ls = self.line_starts.borrow();
        let v = ls.as_ref().unwrap();
        v.partition_point(|&s| s <= offset).saturating_sub(1)
    }

    /// Writes every piece into one fresh original buffer (keeps lookups fast after many edits).
    pub fn compact(&mut self) {
        let t = self.text();
        *self = PieceTable::new(&t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_delete_lines() {
        let mut t = PieceTable::new("hello\nworld");
        assert_eq!(t.line_count(), 2);
        t.insert(5, ", big");
        assert_eq!(t.line(0), "hello, big");
        t.insert(t.len(), "\nthird");
        assert_eq!(t.line_count(), 3);
        assert_eq!(t.line(2), "third");
        t.delete(0..7);
        assert_eq!(t.text(), "big\nworld\nthird");
        assert_eq!(t.line_start(1), 4);
        assert_eq!(t.line_of_offset(5), 1);
        t.replace(4..9, "there");
        assert_eq!(t.line(1), "there");
        t.insert(2, "\n");
        assert_eq!(t.line_count(), 4);
        assert_eq!(t.line(0), "bi");
        assert_eq!(t.line(1), "g");
    }

    #[test]
    fn line_index_follows_random_edits() {
        let mut t = PieceTable::new("um\ndois\n\ntrês\nquatro");
        let mut seed = 99u64;
        let mut rnd = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % (n as u64 + 1)) as usize
        };
        for i in 0..3000 {
            t.line_start(0); // keep the index alive so the incremental path runs
            let len = t.len();
            let text = t.text();
            let mut a = rnd(len);
            while !text.is_char_boundary(a) {
                a -= 1;
            }
            if i % 3 == 0 && len > 0 {
                let mut b = (a + rnd(6)).min(len);
                while !text.is_char_boundary(b) {
                    b += 1;
                }
                t.delete(a..b);
            } else {
                t.insert(a, ["x", "\n", "é\n\n", "ab"][i % 4]);
            }
            let fresh = PieceTable::new(&t.text());
            assert_eq!(t.line_count(), fresh.line_count());
            for l in 0..t.line_count() {
                assert_eq!(t.line_start(l), fresh.line_start(l), "linha {l} após a edição {i}");
            }
        }
    }

    #[test]
    fn typing_extends_piece() {
        let mut t = PieceTable::new("ab");
        t.insert(1, "x");
        let n = t.piece_count();
        t.insert(2, "y");
        t.insert(3, "z");
        assert_eq!(t.piece_count(), n);
        assert_eq!(t.text(), "axyzb");
    }
}
