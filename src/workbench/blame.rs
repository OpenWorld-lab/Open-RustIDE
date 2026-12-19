//! Blame of the line under the cursor, drawn after its text (VS Code's
//! `git.blame.editorDecoration`). `git blame --contents -` runs on a background thread with
//! the buffer's text, so unsaved edits show as not committed yet.

use super::Workbench;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

pub type BlameResult = (u64, u64, Vec<rustide_git::BlameLine>);

impl Workbench {
    pub fn blame_tick(&mut self) {
        if let Some(rx) = &self.blame_rx {
            match rx.try_recv() {
                Ok((id, v, lines)) => {
                    if let Some(d) = self.docs.get_mut(&id) {
                        d.blame = (v, lines);
                    }
                    self.blame_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.blame_rx = None,
                Err(_) => return,
            }
        }
        if !self.settings.bool("git.blame.editorDecoration.enabled", true) {
            return;
        }
        let Some(id) = self.active_doc_id() else { return };
        let Some(repo) = self.scm.repo() else { return };
        let Some(d) = self.docs.get_mut(&id) else { return };
        let Some(path) = d.path.clone() else { return };
        let v = d.version();
        let settled = d.last_edit.is_none_or(|t| t.elapsed() > Duration::from_millis(700));
        if d.blame.0 == v || d.blame_asked == v || !settled || !path.starts_with(&repo.root) {
            return;
        }
        d.blame_asked = v;
        let text = d.ed.model.text();
        let (tx, rx): (_, Receiver<BlameResult>) = channel();
        self.blame_rx = Some(rx);
        std::thread::spawn(move || {
            let lines = repo.blame(&path, Some(&text)).unwrap_or_default();
            let _ = tx.send((id, v, lines));
        });
    }
}

/// The text shown after the cursor line, or None when there is nothing to say.
pub fn label(b: &rustide_git::BlameLine) -> Option<String> {
    if b.uncommitted {
        return Some("Você, agora • ainda sem commit".into());
    }
    if b.author.is_empty() {
        return None;
    }
    let summary: String = b.summary.chars().take(60).collect();
    Some(format!("{}, {} • {}", b.author, super::sidebar::relative_time(b.time), summary))
}
