//! Searching and installing extensions from an open registry (Open VSX by default,
//! `extensions.registry.url`). Network work runs on background threads.

use super::{Severity, Workbench};
use rustide_extensions::registry::{self, Listing};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

pub enum Msg {
    Search(String, Result<Vec<Listing>, String>),
    Installed(String, Result<Box<rustide_extensions::Extension>, String>),
}

#[derive(Default)]
pub struct Market {
    /// Query typed, and when it last changed (searches wait for typing to settle).
    seen: String,
    changed: Option<Instant>,
    /// Query the current results are for.
    pub searched: String,
    pub results: Vec<Listing>,
    pub error: Option<String>,
    pub searching: bool,
    /// Extension being downloaded and installed.
    pub installing: Option<String>,
    rx: Vec<Receiver<Msg>>,
}

impl Workbench {
    fn registry_url(&self) -> String {
        let u = self.settings.string("extensions.registry.url");
        if u.trim().is_empty() {
            registry::DEFAULT_URL.into()
        } else {
            u
        }
    }

    pub fn market_tick(&mut self) {
        let q = self.ext_query.trim().to_string();
        if q != self.market.seen {
            self.market.seen = q.clone();
            self.market.changed = Some(Instant::now());
        }
        let settled = self.market.changed.is_some_and(|t| t.elapsed() > Duration::from_millis(450));
        if q.chars().count() >= 2 && q != self.market.searched && settled && !self.market.searching {
            self.market.searching = true;
            self.market.searched = q.clone();
            let base = self.registry_url();
            let (tx, rx) = channel();
            self.market.rx.push(rx);
            std::thread::spawn(move || {
                let r = registry::search(&base, &q);
                let _ = tx.send(Msg::Search(q, r));
            });
        }
        let mut done = Vec::new();
        self.market.rx.retain(|rx| match rx.try_recv() {
            Ok(m) => {
                done.push(m);
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(_) => false,
        });
        for m in done {
            match m {
                Msg::Search(q, r) => {
                    self.market.searching = false;
                    if q == self.market.searched {
                        match r {
                            Ok(l) => {
                                self.market.results = l;
                                self.market.error = None;
                            }
                            Err(e) => self.market.error = Some(e),
                        }
                    }
                }
                Msg::Installed(id, r) => {
                    self.market.installing = None;
                    match r {
                        Ok(e) => {
                            self.restart_ext_host();
                            self.selected_extension = Some(e.id.clone());
                            self.notify(Severity::Info, &format!("{} {} instalada.", e.display_name, e.version));
                        }
                        Err(err) => self.notify(Severity::Error, &format!("Não deu para instalar {id}: {err}")),
                    }
                }
            }
        }
    }

    pub fn market_install(&mut self, l: Listing) {
        if self.market.installing.is_some() {
            return;
        }
        self.market.installing = Some(l.id.clone());
        let root = rustide_config::paths::extensions_dir();
        let (tx, rx) = channel();
        self.market.rx.push(rx);
        std::thread::spawn(move || {
            let r = registry::install(&l, &root).map(Box::new);
            let _ = tx.send(Msg::Installed(l.id.clone(), r));
        });
    }
}

/// 1234567 -> "1,2 mi", 4321 -> "4,3 mil".
pub fn short_count(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1_000..=999_999 => format!("{:.1} mil", n as f64 / 1e3).replace('.', ","),
        _ => format!("{:.1} mi", n as f64 / 1e6).replace('.', ","),
    }
}
