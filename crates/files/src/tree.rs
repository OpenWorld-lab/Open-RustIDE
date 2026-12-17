//! Explorer tree: lazily read folders, folders first then names case-insensitively
//! (VS Code `explorer.sortOrder` "default"), hidden by `files.exclude`.

use crate::glob::{rel_path, GlobSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Node {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub expanded: bool,
    pub children: Option<Vec<Node>>,
}

impl Node {
    fn new(path: PathBuf, is_dir: bool) -> Self {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string_lossy().into_owned());
        Node { path, name, is_dir, expanded: false, children: None }
    }
}

pub struct FileTree {
    pub root: Node,
    pub exclude: GlobSet,
}

pub fn read_dir_sorted(dir: &Path, root: &Path, exclude: &GlobSet) -> Vec<Node> {
    let mut v: Vec<Node> = match std::fs::read_dir(dir) {
        Ok(rd) => rd
            .filter_map(|e| e.ok())
            .filter(|e| !exclude.is_match(&rel_path(root, &e.path())))
            .map(|e| {
                let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                Node::new(e.path(), is_dir)
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    v.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    v
}

impl FileTree {
    pub fn new(root: &Path, exclude: GlobSet) -> Self {
        let mut r = Node::new(root.to_path_buf(), true);
        r.expanded = true;
        r.children = Some(read_dir_sorted(root, root, &exclude));
        FileTree { root: r, exclude }
    }

    pub fn root_path(&self) -> PathBuf {
        self.root.path.clone()
    }

    fn find_mut<'a>(node: &'a mut Node, path: &Path) -> Option<&'a mut Node> {
        if node.path == path {
            return Some(node);
        }
        if !path.starts_with(&node.path) {
            return None;
        }
        for c in node.children.as_mut()?.iter_mut() {
            if let Some(n) = Self::find_mut(c, path) {
                return Some(n);
            }
        }
        None
    }

    pub fn toggle(&mut self, path: &Path) {
        let root = self.root.path.clone();
        let ex = self.exclude.clone();
        if let Some(n) = Self::find_mut(&mut self.root, path) {
            n.expanded = !n.expanded;
            if n.expanded && n.children.is_none() {
                n.children = Some(read_dir_sorted(&n.path, &root, &ex));
            }
        }
    }

    /// Expands every folder down to `path` (reveal in explorer).
    pub fn reveal(&mut self, path: &Path) {
        let root = self.root.path.clone();
        let ex = self.exclude.clone();
        let mut cur = path.parent();
        let mut chain = Vec::new();
        while let Some(p) = cur {
            if !p.starts_with(&root) {
                break;
            }
            chain.push(p.to_path_buf());
            cur = p.parent();
        }
        for p in chain.into_iter().rev() {
            if let Some(n) = Self::find_mut(&mut self.root, &p) {
                n.expanded = true;
                if n.children.is_none() {
                    n.children = Some(read_dir_sorted(&n.path, &root, &ex));
                }
            }
        }
    }

    /// Re-reads every loaded folder, keeping expansion (after a watcher event).
    pub fn refresh(&mut self) {
        fn walk(n: &mut Node, root: &Path, ex: &GlobSet) {
            if !n.is_dir || n.children.is_none() {
                return;
            }
            let old = n.children.take().unwrap_or_default();
            let mut fresh = read_dir_sorted(&n.path, root, ex);
            for f in &mut fresh {
                if let Some(o) = old.iter().find(|o| o.path == f.path) {
                    f.expanded = o.expanded;
                    f.children = o.children.clone();
                    walk(f, root, ex);
                }
            }
            n.children = Some(fresh);
        }
        let root = self.root.path.clone();
        let ex = self.exclude.clone();
        walk(&mut self.root, &root, &ex);
    }

    /// Visible rows (depth, node) in display order.
    pub fn visible(&self) -> Vec<(usize, &Node)> {
        fn walk<'a>(n: &'a Node, d: usize, out: &mut Vec<(usize, &'a Node)>) {
            if let (true, Some(ch)) = (n.expanded, &n.children) {
                for c in ch {
                    out.push((d, c));
                    walk(c, d + 1, out);
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.root, 0, &mut out);
        out
    }
}
