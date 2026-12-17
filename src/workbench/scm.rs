//! Source control: the Git repository of the open folder, refreshed on a worker thread
//! (status, branch, log), and the quick-diff hunks of open documents.

use super::document::Document;
use ferrite_config::Settings;
use ferrite_git::{Commit, RepoStatus, Repository};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

pub enum ScmMsg {
    Status(Result<RepoStatus, String>, Vec<Commit>, Vec<String>),
    Done(String, Result<String, String>),
}

#[derive(Default)]
pub struct ScmState {
    pub root: Option<PathBuf>,
    pub git: Option<PathBuf>,
    pub status: RepoStatus,
    pub log: Vec<Commit>,
    pub branches: Vec<String>,
    pub message: String,
    pub input_focused: bool,
    pub busy: Option<String>,
    pub error: Option<String>,
    rx: Option<Receiver<ScmMsg>>,
    pending_refresh: bool,
    last_refresh: Option<Instant>,
    last_fetch: Option<Instant>,
    head_reload: bool,
}

impl ScmState {
    pub fn open(&mut self, folder: &Path, settings: &Settings) {
        *self = ScmState::default();
        if !settings.bool("git.enabled", true) {
            return;
        }
        let gp = settings.string("git.path");
        if let Some(r) = Repository::open(folder, Some(&gp)) {
            self.root = Some(r.root.clone());
            self.git = Some(r.git.clone());
            self.pending_refresh = true;
        }
    }

    pub fn repo(&self) -> Option<Repository> {
        Some(Repository { root: self.root.clone()?, git: self.git.clone()? })
    }

    pub fn request_refresh(&mut self) {
        self.pending_refresh = true;
    }

    pub fn take_head_requests(&mut self) -> bool {
        std::mem::take(&mut self.head_reload)
    }

    /// Runs a git operation off the UI thread; the status refreshes when it ends.
    pub fn run_op(&mut self, label: &str, f: impl FnOnce(&Repository) -> Result<String, String> + Send + 'static) {
        let Some(repo) = self.repo() else { return };
        let (tx, rx) = channel();
        let l = label.to_string();
        self.busy = Some(label.to_string());
        std::thread::spawn(move || {
            let r = f(&repo);
            let _ = tx.send(ScmMsg::Done(l, r));
        });
        self.rx = Some(rx);
    }

    pub fn poll(&mut self, settings: &Settings) -> Vec<String> {
        let mut logs = Vec::new();
        if let Some(rx) = &self.rx {
            while let Ok(m) = rx.try_recv() {
                match m {
                    ScmMsg::Status(st, log, branches) => {
                        match st {
                            Ok(s) => {
                                self.status = s;
                                self.error = None;
                            }
                            Err(e) => self.error = Some(e),
                        }
                        self.log = log;
                        self.branches = branches;
                        self.busy = None;
                        self.head_reload = true;
                    }
                    ScmMsg::Done(label, r) => {
                        match r {
                            Ok(out) => logs.push(format!("> git {label}\n{out}")),
                            Err(e) => {
                                logs.push(format!("> git {label} failed: {e}"));
                                self.error = Some(e);
                            }
                        }
                        self.busy = None;
                        self.pending_refresh = true;
                    }
                }
            }
        }
        // Auto fetch (git.autofetch, every git.autofetchPeriod seconds).
        if settings.bool("git.autofetch", false) && self.root.is_some() {
            let period = Duration::from_secs(settings.get("git.autofetchPeriod").as_u64().unwrap_or(180));
            if self.last_fetch.map(|t| t.elapsed() > period).unwrap_or(true) && self.busy.is_none() {
                self.last_fetch = Some(Instant::now());
                self.run_op("fetch", |r| r.fetch());
            }
        }
        let due = self.last_refresh.map(|t| t.elapsed() > Duration::from_millis(500)).unwrap_or(true);
        if self.pending_refresh && due && self.busy.is_none() {
            if let Some(repo) = self.repo() {
                self.pending_refresh = false;
                self.last_refresh = Some(Instant::now());
                let (tx, rx) = channel();
                self.busy = Some("status".into());
                std::thread::spawn(move || {
                    let st = repo.status();
                    let log = repo.log(50);
                    let br = repo.branches();
                    let _ = tx.send(ScmMsg::Status(st, log, br));
                });
                self.rx = Some(rx);
            }
        }
        logs
    }

    pub fn load_head(&self, path: &Path, doc: &mut Document) {
        if let Some(repo) = self.repo() {
            if path.starts_with(&repo.root) {
                doc.head_text = repo.show_head(path).map(|t| t.replace("\r\n", "\n"));
                doc.hunks_version = 0;
            }
        }
    }

    pub fn change_count(&self) -> usize {
        self.status.changes.len() + self.status.staged.len() + self.status.merge.len()
    }

    pub fn status_of(&self, p: &Path) -> Option<ferrite_git::Status> {
        self.status.merge.iter().chain(self.status.changes.iter()).chain(self.status.staged.iter()).find(|c| c.path == p).map(|c| c.status)
    }

    /// Whether a folder contains changed files (explorer decorations bubble up).
    pub fn folder_dirty(&self, p: &Path) -> bool {
        self.status.changes.iter().chain(self.status.staged.iter()).any(|c| c.path.starts_with(p))
    }
}

/// Quick diff against HEAD (VS Code `quickDiffModel.ts`).
pub fn compute_hunks(d: &mut Document) {
    d.hunks_version = d.version();
    let Some(head) = &d.head_text else {
        d.hunks.clear();
        return;
    };
    let cur = d.ed.model.text();
    let a: Vec<&str> = head.split('\n').collect();
    let b: Vec<&str> = cur.split('\n').collect();
    d.hunks = ferrite_text::diff::diff_lines(&a, &b);
}
