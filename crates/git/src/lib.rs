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

    /// Like `run`, feeding `input` on stdin.
    fn run_stdin(&self, args: &[&str], input: &str) -> Result<String, String> {
        use std::io::Write;
        let mut c = Command::new(&self.git);
        c.args(args).current_dir(&self.root).env("GIT_OPTIONAL_LOCKS", "0").env("LC_ALL", "C");
        c.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
        rustide_rpc::no_console_window(&mut c);
        let mut child = c.spawn().map_err(|e| e.to_string())?;
        let mut stdin = child.stdin.take().ok_or("sem stdin")?;
        let data = input.as_bytes().to_vec();
        // Written from another thread so a large file cannot deadlock against stdout.
        let writer = std::thread::spawn(move || {
            let _ = stdin.write_all(&data);
        });
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        let _ = writer.join();
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }

    /// Who last changed each line (`git blame --line-porcelain`). With `contents`, blames that
    /// text instead of the file on disk, so unsaved edits show as not committed yet.
    pub fn blame(&self, path: &Path, contents: Option<&str>) -> Result<Vec<BlameLine>, String> {
        let r = self.rel(path);
        let out = match contents {
            Some(t) => self.run_stdin(&["blame", "--line-porcelain", "--contents", "-", "--", &r], t)?,
            None => self.run(&["blame", "--line-porcelain", "--", &r])?,
        };
        Ok(parse_blame(&out))
    }

    pub fn stash_push(&self, message: &str) -> Result<String, String> {
        let mut args = vec!["stash", "push", "--include-untracked"];
        if !message.trim().is_empty() {
            args.extend(["-m", message.trim()]);
        }
        self.run(&args)
    }

    /// Stashes as (index, description), newest first.
    pub fn stash_list(&self) -> Vec<(usize, String)> {
        self.run(&["stash", "list", "--format=%gs"]).map(|s| s.lines().enumerate().map(|(i, l)| (i, l.to_string())).collect()).unwrap_or_default()
    }

    /// `pop`, `apply` or `drop` on stash `index`.
    pub fn stash(&self, op: &str, index: usize) -> Result<String, String> {
        if !matches!(op, "pop" | "apply" | "drop") {
            return Err(format!("operação de stash desconhecida: {op}"));
        }
        let r = format!("stash@{{{index}}}");
        self.run(&["stash", op, &r])
    }

    pub fn merge(&self, branch: &str) -> Result<String, String> {
        self.run(&["merge", "--no-edit", branch])
    }

    pub fn merge_abort(&self) -> Result<String, String> {
        self.run(&["merge", "--abort"])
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

#[derive(Clone, Debug, PartialEq)]
pub struct BlameLine {
    pub hash: String,
    pub author: String,
    /// Unix time of the commit.
    pub time: i64,
    pub summary: String,
    /// The line has no commit yet (edited in the buffer or not committed).
    pub uncommitted: bool,
}

pub fn parse_blame(out: &str) -> Vec<BlameLine> {
    let mut lines = Vec::new();
    let mut cur = BlameLine { hash: String::new(), author: String::new(), time: 0, summary: String::new(), uncommitted: false };
    for l in out.lines() {
        if l.starts_with('\t') {
            lines.push(cur.clone());
            continue;
        }
        let (k, v) = l.split_once(' ').unwrap_or((l, ""));
        match k {
            "author" => cur.author = v.to_string(),
            "author-time" => cur.time = v.parse().unwrap_or(0),
            "summary" => cur.summary = v.to_string(),
            _ if k.len() == 40 || k.len() == 64 => {
                cur.hash = k[..8].to_string();
                cur.uncommitted = k.bytes().all(|b| b == b'0');
            }
            _ => {}
        }
    }
    lines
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

    /// Stash, blame of unsaved text and merge against a real temporary repository.
    #[test]
    fn stash_blame_and_merge_in_a_real_repo() {
        let Some(git) = rustide_rpc::which("git") else { return };
        let dir = std::env::temp_dir().join(format!("rustide-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let sh = |args: &[&str]| {
            let mut c = Command::new(&git);
            c.args(args)
                .current_dir(&dir)
                .env("GIT_AUTHOR_NAME", "Ana")
                .env("GIT_AUTHOR_EMAIL", "a@x")
                .env("GIT_COMMITTER_NAME", "Ana")
                .env("GIT_COMMITTER_EMAIL", "a@x");
            assert!(c.output().unwrap().status.success(), "git {args:?}");
        };
        sh(&["init", "-q", "-b", "main"]);
        sh(&["config", "user.name", "Ana"]);
        sh(&["config", "user.email", "a@x"]);
        sh(&["config", "commit.gpgsign", "false"]);
        std::fs::write(dir.join("a.txt"), "um\ndois\n").unwrap();
        sh(&["add", "."]);
        sh(&["commit", "-q", "-m", "primeiro"]);
        let r = Repository::open(&dir, None).unwrap();
        let f = r.root.join("a.txt");

        let b = r.blame(&f, Some("um\nnovo\ndois\n")).unwrap();
        assert_eq!(b.len(), 3);
        assert_eq!((b[0].author.as_str(), b[0].summary.as_str()), ("Ana", "primeiro"));
        assert!(b[1].uncommitted && !b[2].uncommitted);

        std::fs::write(&f, "um\ndois\ntres\n").unwrap();
        r.stash_push("teste").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap().replace("\r\n", "\n"), "um\ndois\n");
        let list = r.stash_list();
        assert_eq!(list.len(), 1);
        assert!(list[0].1.contains("teste"));
        r.stash("pop", 0).unwrap();
        assert!(std::fs::read_to_string(&f).unwrap().contains("tres"));
        assert!(r.stash_list().is_empty());
        assert!(r.stash("rm -rf", 0).is_err());

        sh(&["commit", "-q", "-am", "tres"]);
        sh(&["checkout", "-q", "-b", "outra"]);
        std::fs::write(dir.join("b.txt"), "b\n").unwrap();
        sh(&["add", "."]);
        sh(&["commit", "-q", "-m", "b"]);
        sh(&["checkout", "-q", "main"]);
        r.merge("outra").unwrap();
        assert!(r.root.join("b.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn blame_porcelain() {
        let out = "aaaaaaaabbbbbbbbccccccccddddddddeeeeeeee 1 1 1\nauthor Ana\nauthor-time 1700000000\nsummary Primeiro\nfilename a.rs\n\tfn a() {}\n0000000000000000000000000000000000000000 2 2 1\nauthor Not Committed Yet\nauthor-time 1800000000\nsummary Version of a.rs from a.rs\nfilename a.rs\n\tlet x = 1;\n";
        let b = parse_blame(out);
        assert_eq!(b.len(), 2);
        assert_eq!((b[0].author.as_str(), b[0].time, b[0].summary.as_str(), b[0].uncommitted), ("Ana", 1_700_000_000, "Primeiro", false));
        assert!(b[1].uncommitted);
        assert_eq!(b[0].hash, "aaaaaaaa");
    }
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
