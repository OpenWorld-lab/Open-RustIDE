//! Git, driven through the `git` executable exactly like VS Code's built-in git extension
//! (`extensions/git/src/git.ts`): status is `git status -z -uall` with
//! `GIT_OPTIONAL_LOCKS=0`, parsed from the NUL-separated porcelain v1 records.
#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Modified,
    Added,
    Deleted,
    Renamed,
    Copied,
    Untracked,
    Ignored,
    Conflict,
    TypeChanged,
}

impl Status {
    pub fn letter(self) -> &'static str {
        match self {
            Status::Modified => "M",
            Status::Added => "A",
            Status::Deleted => "D",
            Status::Renamed => "R",
            Status::Copied => "C",
            Status::Untracked => "U",
            Status::Ignored => "I",
            Status::Conflict => "!",
            Status::TypeChanged => "T",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Change {
    pub path: PathBuf,
    pub original: Option<PathBuf>,
    pub status: Status,
}

#[derive(Clone, Debug, Default)]
pub struct RepoStatus {
    pub branch: String,
    pub ahead: usize,
    pub behind: usize,
    pub staged: Vec<Change>,
    pub changes: Vec<Change>,
    pub merge: Vec<Change>,
}

#[derive(Clone, Debug)]
pub struct Commit {
    pub hash: String,
    pub author: String,
    pub date: String,
    pub message: String,
}

pub struct Repository {
    pub root: PathBuf,
    pub git: PathBuf,
}

fn code(c: char) -> Option<Status> {
    Some(match c {
        'M' => Status::Modified,
        'A' => Status::Added,
        'D' => Status::Deleted,
        'R' => Status::Renamed,
        'C' => Status::Copied,
        'T' => Status::TypeChanged,
        '?' => Status::Untracked,
        '!' => Status::Ignored,
        _ => return None,
    })
}

/// Parses `git status -z` output (porcelain v1, NUL separated; renames carry the
/// original path as the next record).
pub fn parse_status(root: &Path, out: &str) -> RepoStatus {
    let mut st = RepoStatus::default();
    let mut recs = out.split('\0').filter(|s| !s.is_empty());
    while let Some(r) = recs.next() {
        if r.len() < 4 {
            continue;
        }
        let x = r.chars().next().unwrap();
        let y = r.chars().nth(1).unwrap();
        let path = root.join(&r[3..]);
        let original = if x == 'R' || x == 'C' { recs.next().map(|o| root.join(o)) } else { None };
        let conflict = matches!((x, y), ('D', 'D') | ('A', 'U') | ('U', 'D') | ('U', 'A') | ('D', 'U') | ('A', 'A') | ('U', 'U'));
        if conflict {
            st.merge.push(Change { path, original, status: Status::Conflict });
            continue;
        }
        if x == '?' {
            st.changes.push(Change { path, original, status: Status::Untracked });
            continue;
        }
        if let Some(s) = code(x) {
            st.staged.push(Change { path: path.clone(), original: original.clone(), status: s });
        }
        if let Some(s) = code(y) {
            st.changes.push(Change { path, original, status: s });
        }
    }
    st
}

impl Repository {
    /// Finds the repository containing `dir` (`git rev-parse --show-toplevel`).
    pub fn open(dir: &Path, git_path: Option<&str>) -> Option<Repository> {
        let git = match git_path {
            Some(p) if !p.is_empty() => PathBuf::from(p),
            _ => rustide_rpc::which("git")?,
        };
        let mut c = Command::new(&git);
        c.args(["rev-parse", "--show-toplevel"]).current_dir(dir);
        rustide_rpc::no_console_window(&mut c);
        let out = c.output().ok()?;
        if !out.status.success() {
            return None;
        }
        let root = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
        let root = std::fs::canonicalize(&root).map(|p| strip_unc(&p)).unwrap_or(root);
        Some(Repository { root, git })
    }

    pub fn run(&self, args: &[&str]) -> Result<String, String> {
        let mut c = Command::new(&self.git);
        c.args(args).current_dir(&self.root).env("GIT_OPTIONAL_LOCKS", "0").env("LC_ALL", "C");
        rustide_rpc::no_console_window(&mut c);
        let out = c.output().map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }

    pub fn status(&self) -> Result<RepoStatus, String> {
        let out = self.run(&["status", "-z", "-uall"])?;
        let mut st = parse_status(&self.root, &out);
        st.branch = self.run(&["rev-parse", "--abbrev-ref", "HEAD"]).map(|s| s.trim().to_string()).unwrap_or_else(|_| "(no branch)".into());
        if let Ok(ab) = self.run(&["rev-list", "--left-right", "--count", "HEAD...@{upstream}"]) {
            let mut it = ab.split_whitespace();
            st.ahead = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            st.behind = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        }
        Ok(st)
    }

    fn rel(&self, p: &Path) -> String {
        p.strip_prefix(&self.root).unwrap_or(p).to_string_lossy().replace('\\', "/")
    }

    pub fn stage(&self, paths: &[PathBuf]) -> Result<(), String> {
        let rels: Vec<String> = paths.iter().map(|p| self.rel(p)).collect();
        let mut args = vec!["add", "-A", "--"];
        args.extend(rels.iter().map(String::as_str));
        self.run(&args).map(|_| ())
    }

    pub fn unstage(&self, paths: &[PathBuf]) -> Result<(), String> {
        let rels: Vec<String> = paths.iter().map(|p| self.rel(p)).collect();
        let mut args = vec!["reset", "-q", "HEAD", "--"];
        args.extend(rels.iter().map(String::as_str));
        self.run(&args).map(|_| ())
    }

    /// Discard changes: tracked files are checked out, untracked ones deleted.
    pub fn discard(&self, change: &Change) -> Result<(), String> {
        if change.status == Status::Untracked {
            return std::fs::remove_file(&change.path).map_err(|e| e.to_string());
        }
        let r = self.rel(&change.path);
        self.run(&["checkout", "-q", "--", &r]).map(|_| ())
    }

    pub fn commit(&self, message: &str, all: bool) -> Result<String, String> {
        let mut args = vec!["commit", "--quiet", "-m", message];
        if all {
            args.insert(1, "--all");
        }
        self.run(&args)
    }

    /// The file's content at HEAD (for the gutter diff), `None` if new.
    pub fn show_head(&self, path: &Path) -> Option<String> {
        let spec = format!("HEAD:{}", self.rel(path));
        self.run(&["show", &spec]).ok()
    }

    /// The file as staged in the index (`git show :path`).
    pub fn show_index(&self, path: &Path) -> Option<String> {
        let spec = format!(":{}", self.rel(path));
        self.run(&["show", &spec]).ok()
    }

    pub fn diff(&self, path: &Path, staged: bool) -> String {
        let r = self.rel(path);
        let mut args = vec!["diff", "--no-color"];
        if staged {
            args.push("--cached");
        }
        args.push("--");
        args.push(&r);
        self.run(&args).unwrap_or_default()
    }

    pub fn log(&self, n: usize) -> Vec<Commit> {
        let count = format!("-n{n}");
        parse_log(&self.run(&["log", &count, "--pretty=format:%h%x1f%an%x1f%ar%x1f%s%x1e"]).unwrap_or_default())
    }

    /// The last `n` commits that touched `path`, following renames. `date` holds the Unix time.
    pub fn file_log(&self, path: &Path, n: usize) -> Vec<Commit> {
        let count = format!("-n{n}");
        let r = self.rel(path);
        parse_log(&self.run(&["log", &count, "--follow", "--pretty=format:%h%x1f%an%x1f%at%x1f%s%x1e", "--", &r]).unwrap_or_default())
    }
}

fn parse_log(out: &str) -> Vec<Commit> {
    out.split('\x1e')
        .filter_map(|r| {
            let f: Vec<&str> = r.trim().split('\x1f').collect();
            (f.len() == 4).then(|| Commit { hash: f[0].into(), author: f[1].into(), date: f[2].into(), message: f[3].into() })
        })
        .collect()
}

impl Repository {
    pub fn branches(&self) -> Vec<String> {
        self.run(&["branch", "--format=%(refname:short)"]).map(|s| s.lines().map(String::from).collect()).unwrap_or_default()
    }

    pub fn checkout(&self, branch: &str) -> Result<(), String> {
        self.run(&["checkout", "-q", branch]).map(|_| ())
    }

    pub fn create_branch(&self, name: &str) -> Result<(), String> {
        self.run(&["checkout", "-q", "-b", name]).map(|_| ())
    }

    pub fn pull(&self) -> Result<String, String> {
        self.run(&["pull", "--no-rebase"])
    }
    pub fn push(&self) -> Result<String, String> {
        self.run(&["push"])
    }
    pub fn fetch(&self) -> Result<String, String> {
        self.run(&["fetch", "--all", "--prune"])
    }
}

pub fn strip_unc(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(r) => PathBuf::from(r),
        None => p.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn porcelain() {
        let root = Path::new("/r");
        let st = parse_status(root, "M  a.rs\0 M b.rs\0R  new.rs\0old.rs\0?? c.txt\0UU d.rs\0");
        assert_eq!(st.staged.len(), 2);
        assert_eq!(st.staged[1].status, Status::Renamed);
        assert_eq!(st.staged[1].original.as_deref(), Some(root.join("old.rs").as_path()));
        assert_eq!(st.changes.len(), 2);
        assert_eq!(st.changes[1].status, Status::Untracked);
        assert_eq!(st.merge.len(), 1);
    }
}
