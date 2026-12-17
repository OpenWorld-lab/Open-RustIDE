//! Line diff (Myers O(ND)), used for the source-control gutter (VS Code's quick diff)
//! and the diff view. Returns hunks in line numbers of both sides.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    /// Lines `old_start..old_start+old_len` were replaced by `new_start..new_start+new_len`.
    pub old_start: usize,
    pub old_len: usize,
    pub new_start: usize,
    pub new_len: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HunkKind {
    Added,
    Deleted,
    Modified,
}

impl Hunk {
    pub fn kind(&self) -> HunkKind {
        if self.old_len == 0 {
            HunkKind::Added
        } else if self.new_len == 0 {
            HunkKind::Deleted
        } else {
            HunkKind::Modified
        }
    }
}

/// Myers diff over lines. Large inputs fall back to a single hunk past `max_cost` steps.
pub fn diff_lines(a: &[&str], b: &[&str]) -> Vec<Hunk> {
    // Trim common prefix/suffix first.
    let mut pre = 0;
    while pre < a.len() && pre < b.len() && a[pre] == b[pre] {
        pre += 1;
    }
    let mut suf = 0;
    while suf < a.len() - pre && suf < b.len() - pre && a[a.len() - 1 - suf] == b[b.len() - 1 - suf] {
        suf += 1;
    }
    let a2 = &a[pre..a.len() - suf];
    let b2 = &b[pre..b.len() - suf];
    if a2.is_empty() && b2.is_empty() {
        return Vec::new();
    }
    let n = a2.len() as isize;
    let m = b2.len() as isize;
    let max = (n + m) as usize;
    let max_cost = 20_000usize;
    if a2.is_empty() || b2.is_empty() || max > 200_000 {
        return vec![Hunk { old_start: pre, old_len: a2.len(), new_start: pre, new_len: b2.len() }];
    }
    let off = max as isize;
    let mut v = vec![0isize; 2 * max + 2];
    let mut trace: Vec<Vec<isize>> = Vec::new();
    let mut found = false;
    'outer: for d in 0..=max.min(max_cost) as isize {
        trace.push(v.clone());
        let mut k = -d;
        while k <= d {
            let idx = (k + off) as usize;
            let mut x = if k == -d || (k != d && v[idx - 1] < v[idx + 1]) { v[idx + 1] } else { v[idx - 1] + 1 };
            let mut y = x - k;
            while x < n && y < m && a2[x as usize] == b2[y as usize] {
                x += 1;
                y += 1;
            }
            v[idx] = x;
            if x >= n && y >= m {
                found = true;
                break 'outer;
            }
            k += 2;
        }
    }
    if !found {
        return vec![Hunk { old_start: pre, old_len: a2.len(), new_start: pre, new_len: b2.len() }];
    }
    // Backtrack to an edit script of (x, y) moves.
    let mut x = n;
    let mut y = m;
    let mut ops: Vec<(bool, isize, isize)> = Vec::new(); // (is_delete, x, y) before move
    for d in (1..trace.len() as isize).rev() {
        let v = &trace[d as usize];
        let k = x - y;
        let idx = (k + off) as usize;
        let prev_k = if k == -d || (k != d && v[idx - 1] < v[idx + 1]) { k + 1 } else { k - 1 };
        let prev_x = v[(prev_k + off) as usize];
        let prev_y = prev_x - prev_k;
        while x > prev_x && y > prev_y {
            x -= 1;
            y -= 1;
        }
        if x == prev_x {
            ops.push((false, prev_x, prev_y)); // insert b[prev_y]
        } else {
            ops.push((true, prev_x, prev_y)); // delete a[prev_x]
        }
        x = prev_x;
        y = prev_y;
    }
    ops.reverse();
    // Group consecutive ops into hunks.
    let mut hunks: Vec<Hunk> = Vec::new();
    for (is_del, ox, oy) in ops {
        let (ox, oy) = (ox as usize + pre, oy as usize + pre);
        if let Some(h) = hunks.last_mut() {
            if h.old_start + h.old_len == ox && h.new_start + h.new_len == oy {
                if is_del {
                    h.old_len += 1;
                } else {
                    h.new_len += 1;
                }
                continue;
            }
        }
        hunks.push(if is_del {
            Hunk { old_start: ox, old_len: 1, new_start: oy, new_len: 0 }
        } else {
            Hunk { old_start: ox, old_len: 0, new_start: oy, new_len: 1 }
        });
    }
    hunks
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn simple() {
        let a = ["a", "b", "c", "d"];
        let b = ["a", "x", "c", "d", "e"];
        let h = diff_lines(&a, &b);
        assert_eq!(h[0], Hunk { old_start: 1, old_len: 1, new_start: 1, new_len: 1 });
        assert_eq!(h[1].kind(), HunkKind::Added);
        assert_eq!(h[1].new_start, 4);
    }
}
