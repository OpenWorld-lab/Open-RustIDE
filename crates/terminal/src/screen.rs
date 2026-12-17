//! VT screen: the grid of cells the terminal view draws, with a scroll region, the
//! alternate screen (full-screen apps), SGR colours (16, 256 and true colour), cursor
//! save/restore, line/char insert-delete, OSC window titles and device status replies.

use std::collections::VecDeque;
use vte::{Params, Perform};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    Default,
    Indexed(u8),
    Rgb(u8, u8, u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub fg: Color,
    pub bg: Color,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub inverse: bool,
    pub dim: bool,
}

impl Default for Cell {
    fn default() -> Self {
        Cell { ch: ' ', fg: Color::Default, bg: Color::Default, bold: false, italic: false, underline: false, inverse: false, dim: false }
    }
}

/// Main screen lines and cursor, kept while the alternate screen is active.
type SavedScreen = (Vec<Vec<Cell>>, (usize, usize));

pub struct Screen {
    pub cols: usize,
    pub rows: usize,
    pub lines: Vec<Vec<Cell>>,
    pub scrollback: VecDeque<Vec<Cell>>,
    pub max_scrollback: usize,
    pub cursor: (usize, usize),
    saved: (usize, usize),
    pen: Cell,
    top: usize,
    bottom: usize,
    alt: Option<SavedScreen>,
    pending_wrap: bool,
    pub title: String,
    pub cursor_visible: bool,
    pub app_cursor: bool,
    pub bracketed_paste: bool,
    pub replies: Vec<u8>,
    pub bell: bool,
}

impl Screen {
    pub fn new(cols: usize, rows: usize, max_scrollback: usize) -> Self {
        let cols = cols.max(2);
        let rows = rows.max(1);
        Screen {
            cols,
            rows,
            lines: vec![vec![Cell::default(); cols]; rows],
            scrollback: VecDeque::new(),
            max_scrollback,
            cursor: (0, 0),
            saved: (0, 0),
            pen: Cell::default(),
            top: 0,
            bottom: rows - 1,
            alt: None,
            pending_wrap: false,
            title: String::new(),
            cursor_visible: true,
            app_cursor: false,
            bracketed_paste: false,
            replies: Vec::new(),
            bell: false,
        }
    }

    pub fn is_alt(&self) -> bool {
        self.alt.is_some()
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        let cols = cols.max(2);
        let rows = rows.max(1);
        for l in self.lines.iter_mut() {
            l.resize(cols, Cell::default());
        }
        while self.lines.len() > rows {
            // Keep the cursor visible: push lines above it into scrollback.
            if self.cursor.0 > 0 {
                let l = self.lines.remove(0);
                self.push_scrollback(l);
                self.cursor.0 -= 1;
            } else {
                self.lines.pop();
            }
        }
        while self.lines.len() < rows {
            self.lines.push(vec![Cell::default(); cols]);
        }
        self.cols = cols;
        self.rows = rows;
        self.top = 0;
        self.bottom = rows - 1;
        self.cursor.0 = self.cursor.0.min(rows - 1);
        self.cursor.1 = self.cursor.1.min(cols - 1);
        self.pending_wrap = false;
    }

    fn push_scrollback(&mut self, l: Vec<Cell>) {
        if self.alt.is_some() || self.max_scrollback == 0 {
            return;
        }
        self.scrollback.push_back(l);
        while self.scrollback.len() > self.max_scrollback {
            self.scrollback.pop_front();
        }
    }

    fn blank(&self) -> Vec<Cell> {
        vec![Cell { ch: ' ', bg: self.pen.bg, ..Cell::default() }; self.cols]
    }

    fn scroll_up(&mut self, n: usize) {
        for _ in 0..n {
            let l = self.lines.remove(self.top);
            if self.top == 0 {
                self.push_scrollback(l);
            }
            let b = self.blank();
            self.lines.insert(self.bottom, b);
        }
    }

    fn scroll_down(&mut self, n: usize) {
        for _ in 0..n {
            self.lines.remove(self.bottom);
            let b = self.blank();
            self.lines.insert(self.top, b);
        }
    }

    fn linefeed(&mut self) {
        self.pending_wrap = false;
        if self.cursor.0 == self.bottom {
            self.scroll_up(1);
        } else if self.cursor.0 + 1 < self.rows {
            self.cursor.0 += 1;
        }
    }

    /// All rows: scrollback first, then the screen (used by the view to scroll back).
    pub fn total_lines(&self) -> usize {
        self.scrollback.len() + self.rows
    }

    pub fn line_at(&self, i: usize) -> &[Cell] {
        if i < self.scrollback.len() {
            &self.scrollback[i]
        } else {
            &self.lines[(i - self.scrollback.len()).min(self.rows - 1)]
        }
    }

    pub fn text(&self) -> String {
        (0..self.total_lines()).map(|i| self.line_at(i).iter().map(|c| c.ch).collect::<String>().trim_end().to_string()).collect::<Vec<_>>().join("\n")
    }

    fn erase(&mut self, row: usize, from: usize, to: usize) {
        let b = Cell { bg: self.pen.bg, ..Cell::default() };
        for c in from..to.min(self.cols) {
            self.lines[row][c] = b;
        }
    }

    fn sgr(&mut self, params: &Params) {
        let flat: Vec<u16> = params.iter().flat_map(|p| p.iter().copied()).collect();
        if flat.is_empty() {
            self.pen = Cell::default();
            return;
        }
        let mut i = 0;
        while i < flat.len() {
            let p = flat[i];
            match p {
                0 => {
                    let ch = self.pen.ch;
                    self.pen = Cell::default();
                    self.pen.ch = ch;
                }
                1 => self.pen.bold = true,
                2 => self.pen.dim = true,
                3 => self.pen.italic = true,
                4 => self.pen.underline = true,
                7 => self.pen.inverse = true,
                22 => {
                    self.pen.bold = false;
                    self.pen.dim = false;
                }
                23 => self.pen.italic = false,
                24 => self.pen.underline = false,
                27 => self.pen.inverse = false,
                30..=37 => self.pen.fg = Color::Indexed((p - 30) as u8),
                39 => self.pen.fg = Color::Default,
                40..=47 => self.pen.bg = Color::Indexed((p - 40) as u8),
                49 => self.pen.bg = Color::Default,
                90..=97 => self.pen.fg = Color::Indexed((p - 90 + 8) as u8),
                100..=107 => self.pen.bg = Color::Indexed((p - 100 + 8) as u8),
                38 | 48 => {
                    let c = match flat.get(i + 1) {
                        Some(5) => {
                            i += 2;
                            flat.get(i).map(|&n| Color::Indexed(n as u8))
                        }
                        Some(2) => {
                            let r = flat.get(i + 2).copied().unwrap_or(0) as u8;
                            let g = flat.get(i + 3).copied().unwrap_or(0) as u8;
                            let b = flat.get(i + 4).copied().unwrap_or(0) as u8;
                            i += 4;
                            Some(Color::Rgb(r, g, b))
                        }
                        _ => None,
                    };
                    if let Some(c) = c {
                        if p == 38 {
                            self.pen.fg = c;
                        } else {
                            self.pen.bg = c;
                        }
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }
}

fn arg(params: &Params, i: usize, default: usize) -> usize {
    params.iter().nth(i).and_then(|p| p.first().copied()).filter(|&v| v != 0).map(|v| v as usize).unwrap_or(default)
}

impl Perform for Screen {
    fn print(&mut self, c: char) {
        if self.pending_wrap {
            self.cursor.1 = 0;
            self.linefeed();
        }
        let (r, col) = self.cursor;
        let mut cell = self.pen;
        cell.ch = c;
        if col < self.cols {
            self.lines[r][col] = cell;
        }
        if col + 1 >= self.cols {
            self.pending_wrap = true;
        } else {
            self.cursor.1 += 1;
        }
    }

    fn execute(&mut self, b: u8) {
        match b {
            b'\n' | 0x0b | 0x0c => self.linefeed(),
            b'\r' => {
                self.cursor.1 = 0;
                self.pending_wrap = false;
            }
            0x08 => {
                self.cursor.1 = self.cursor.1.saturating_sub(1);
                self.pending_wrap = false;
            }
            b'\t' => {
                self.cursor.1 = ((self.cursor.1 / 8 + 1) * 8).min(self.cols - 1);
            }
            0x07 => self.bell = true,
            _ => {}
        }
    }

    fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], _ignore: bool, action: char) {
        let private = intermediates.first() == Some(&b'?');
        let rows = self.rows;
        let cols = self.cols;
        if action != 'm' {
            self.pending_wrap = false;
        }
        match action {
            'A' => self.cursor.0 = self.cursor.0.saturating_sub(arg(params, 0, 1)).max(if self.cursor.0 >= self.top { self.top } else { 0 }),
            'B' | 'e' => self.cursor.0 = (self.cursor.0 + arg(params, 0, 1)).min(if self.cursor.0 <= self.bottom { self.bottom } else { rows - 1 }),
            'C' | 'a' => self.cursor.1 = (self.cursor.1 + arg(params, 0, 1)).min(cols - 1),
            'D' => self.cursor.1 = self.cursor.1.saturating_sub(arg(params, 0, 1)),
            'E' => {
                self.cursor.0 = (self.cursor.0 + arg(params, 0, 1)).min(rows - 1);
                self.cursor.1 = 0;
            }
            'F' => {
                self.cursor.0 = self.cursor.0.saturating_sub(arg(params, 0, 1));
                self.cursor.1 = 0;
            }
            'G' | '`' => self.cursor.1 = (arg(params, 0, 1) - 1).min(cols - 1),
            'd' => self.cursor.0 = (arg(params, 0, 1) - 1).min(rows - 1),
            'H' | 'f' => {
                self.cursor.0 = (arg(params, 0, 1) - 1).min(rows - 1);
                self.cursor.1 = (arg(params, 1, 1) - 1).min(cols - 1);
            }
            'J' => {
                let (r, c) = self.cursor;
                match params.iter().next().and_then(|p| p.first().copied()).unwrap_or(0) {
                    0 => {
                        self.erase(r, c, cols);
                        for row in r + 1..rows {
                            self.erase(row, 0, cols);
                        }
                    }
                    1 => {
                        for row in 0..r {
                            self.erase(row, 0, cols);
                        }
                        self.erase(r, 0, c + 1);
                    }
                    2 => {
                        for row in 0..rows {
                            self.erase(row, 0, cols);
                        }
                    }
                    3 => self.scrollback.clear(),
                    _ => {}
                }
            }
            'K' => {
                let (r, c) = self.cursor;
                match params.iter().next().and_then(|p| p.first().copied()).unwrap_or(0) {
                    0 => self.erase(r, c, cols),
                    1 => self.erase(r, 0, c + 1),
                    _ => self.erase(r, 0, cols),
                }
            }
            'X' => {
                let (r, c) = self.cursor;
                let n = arg(params, 0, 1);
                self.erase(r, c, c + n);
            }
            'P' => {
                let (r, c) = self.cursor;
                for _ in 0..arg(params, 0, 1).min(cols - c) {
                    self.lines[r].remove(c);
                    self.lines[r].push(Cell::default());
                }
            }
            '@' => {
                let (r, c) = self.cursor;
                for _ in 0..arg(params, 0, 1).min(cols - c) {
                    self.lines[r].insert(c, Cell::default());
                    self.lines[r].pop();
                }
            }
            'L' => {
                if self.cursor.0 >= self.top && self.cursor.0 <= self.bottom {
                    let saved_top = self.top;
                    self.top = self.cursor.0;
                    self.scroll_down(arg(params, 0, 1).min(self.bottom - self.top + 1));
                    self.top = saved_top;
                }
            }
            'M' => {
                if self.cursor.0 >= self.top && self.cursor.0 <= self.bottom {
                    let saved_top = self.top;
                    self.top = self.cursor.0;
                    let n = arg(params, 0, 1).min(self.bottom - self.top + 1);
                    for _ in 0..n {
                        self.lines.remove(self.top);
                        let b = self.blank();
                        self.lines.insert(self.bottom, b);
                    }
                    self.top = saved_top;
                }
            }
            'S' => self.scroll_up(arg(params, 0, 1)),
            'T' => self.scroll_down(arg(params, 0, 1)),
            'r' => {
                let t = arg(params, 0, 1) - 1;
                let b = arg(params, 1, rows) - 1;
                if t < b && b < rows {
                    self.top = t;
                    self.bottom = b;
                }
                self.cursor = (0, 0);
            }
            's' => self.saved = self.cursor,
            'u' => self.cursor = self.saved,
            'm' => self.sgr(params),
            'n' => {
                if arg(params, 0, 0) == 6 {
                    let s = format!("\x1b[{};{}R", self.cursor.0 + 1, self.cursor.1 + 1);
                    self.replies.extend(s.as_bytes());
                } else if arg(params, 0, 0) == 5 {
                    self.replies.extend(b"\x1b[0n");
                }
            }
            'c' if !private => self.replies.extend(b"\x1b[?1;2c"),
            'h' | 'l' if private => {
                let on = action == 'h';
                for p in params.iter().flat_map(|p| p.iter().copied()) {
                    match p {
                        1 => self.app_cursor = on,
                        25 => self.cursor_visible = on,
                        2004 => self.bracketed_paste = on,
                        47 | 1047 | 1049 => {
                            if on && self.alt.is_none() {
                                let saved = std::mem::replace(&mut self.lines, vec![vec![Cell::default(); cols]; rows]);
                                self.alt = Some((saved, self.cursor));
                                self.cursor = (0, 0);
                            } else if !on {
                                if let Some((lines, cur)) = self.alt.take() {
                                    self.lines = lines;
                                    self.lines.resize(rows, vec![Cell::default(); cols]);
                                    for l in self.lines.iter_mut() {
                                        l.resize(cols, Cell::default());
                                    }
                                    self.cursor = (cur.0.min(rows - 1), cur.1.min(cols - 1));
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    fn esc_dispatch(&mut self, intermediates: &[u8], _ignore: bool, byte: u8) {
        if !intermediates.is_empty() {
            return;
        }
        match byte {
            b'7' => self.saved = self.cursor,
            b'8' => self.cursor = self.saved,
            b'D' => self.linefeed(),
            b'E' => {
                self.cursor.1 = 0;
                self.linefeed();
            }
            b'M' => {
                if self.cursor.0 == self.top {
                    self.scroll_down(1);
                } else {
                    self.cursor.0 = self.cursor.0.saturating_sub(1);
                }
            }
            b'c' => {
                let (c, r, m) = (self.cols, self.rows, self.max_scrollback);
                *self = Screen::new(c, r, m);
            }
            _ => {}
        }
    }

    fn osc_dispatch(&mut self, params: &[&[u8]], _bell_terminated: bool) {
        if let (Some(kind), Some(text)) = (params.first(), params.get(1)) {
            if *kind == b"0" || *kind == b"2" {
                self.title = String::from_utf8_lossy(text).into_owned();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn basic_vt() {
        let mut s = Screen::new(10, 3, 100);
        let mut p = vte::Parser::new();
        p.advance(&mut s, b"hello\r\nworld\x1b[31mX\x1b[0m\r\n\r\nnext");
        assert_eq!(s.scrollback.len(), 1);
        assert_eq!(s.lines[0][5].ch, 'X');
        assert_eq!(s.lines[0][5].fg, Color::Indexed(1));
        p.advance(&mut s, b"\x1b[2J\x1b[1;1Hab\x1b[6n");
        assert_eq!(s.lines[0][1].ch, 'b');
        assert_eq!(s.replies, b"\x1b[1;3R");
        p.advance(&mut s, b"\x1b]0;my title\x07");
        assert_eq!(s.title, "my title");
    }
}
