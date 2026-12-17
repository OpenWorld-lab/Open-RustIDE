//! File watcher. VS Code uses @parcel/watcher (native); Open RustIDE polls modification times on a
//! background thread and reports batches of changes, coalesced like VS Code's
//! `watcher.ts` (one event per path per batch).

use crate::glob::{rel_path, GlobSet};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Added(PathBuf),
    Changed(PathBuf),
    Deleted(PathBuf),
}

pub struct Watcher {
    pub rx: Receiver<Vec<Change>>,
    stop: Arc<AtomicBool>,
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn snapshot(root: &Path, ex: &GlobSet, cap: usize) -> HashMap<PathBuf, SystemTime> {
    let mut m = HashMap::new();
    let it = walkdir::WalkDir::new(root).into_iter().filter_entry(|e| e.depth() == 0 || !ex.is_match(&rel_path(root, e.path())));
    for e in it.filter_map(|e| e.ok()) {
        if let Ok(md) = e.metadata() {
            m.insert(e.path().to_path_buf(), md.modified().unwrap_or(SystemTime::UNIX_EPOCH));
        }
        if m.len() >= cap {
            break;
        }
    }
    m
}

pub fn diff(old: &HashMap<PathBuf, SystemTime>, new: &HashMap<PathBuf, SystemTime>) -> Vec<Change> {
    let mut v = Vec::new();
    for (p, t) in new {
        match old.get(p) {
            None => v.push(Change::Added(p.clone())),
            Some(o) if o != t => v.push(Change::Changed(p.clone())),
            _ => {}
        }
    }
    for p in old.keys() {
        if !new.contains_key(p) {
            v.push(Change::Deleted(p.clone()));
        }
    }
    v
}

impl Watcher {
    /// Polls every `interval`; folders with more than 50 000 entries are only partly watched.
    pub fn start(root: PathBuf, exclude: GlobSet, interval: Duration) -> Watcher {
        let (tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let st = stop.clone();
        std::thread::Builder::new()
            .name("file-watcher".into())
            .spawn(move || {
                let mut prev = snapshot(&root, &exclude, 50_000);
                while !st.load(Ordering::Relaxed) {
                    std::thread::sleep(interval);
                    let cur = snapshot(&root, &exclude, 50_000);
                    let d = diff(&prev, &cur);
                    if !d.is_empty() && tx.send(d).is_err() {
                        break;
                    }
                    prev = cur;
                }
            })
            .ok();
        Watcher { rx, stop }
    }
}
