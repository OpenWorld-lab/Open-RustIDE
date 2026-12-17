//! File operations from the explorer: new file/folder, rename, delete, with the undo
//! information VS Code's `workingCopyFileService` keeps (here: the inverse operation).

use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub enum FileOp {
    CreateFile(PathBuf),
    CreateFolder(PathBuf),
    Rename(PathBuf, PathBuf),
    /// Deleted file and its old content (folders are not undoable).
    Delete(PathBuf, Option<Vec<u8>>),
    /// Undo of a delete: write the old content back.
    Restore(PathBuf, Vec<u8>),
}

pub fn validate_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("A file or folder name must be provided.".into());
    }
    if name.contains(['<', '>', ':', '"', '|', '?', '*']) {
        return Err(format!("The name {name} is not valid as a file or folder name."));
    }
    Ok(())
}

pub fn apply(op: &FileOp) -> std::io::Result<Option<FileOp>> {
    Ok(match op {
        FileOp::CreateFile(p) => {
            if p.exists() {
                return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "A file or folder with that name already exists."));
            }
            if let Some(d) = p.parent() {
                std::fs::create_dir_all(d)?;
            }
            std::fs::write(p, b"")?;
            Some(FileOp::Delete(p.clone(), Some(Vec::new())))
        }
        FileOp::CreateFolder(p) => {
            std::fs::create_dir_all(p)?;
            None
        }
        FileOp::Rename(a, b) => {
            if b.exists() {
                return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "A file or folder with that name already exists."));
            }
            std::fs::rename(a, b)?;
            Some(FileOp::Rename(b.clone(), a.clone()))
        }
        FileOp::Delete(p, _) => {
            if p.is_dir() {
                std::fs::remove_dir_all(p)?;
                None
            } else {
                let old = std::fs::read(p).unwrap_or_default();
                std::fs::remove_file(p)?;
                Some(FileOp::Restore(p.clone(), old))
            }
        }
        FileOp::Restore(p, data) => {
            std::fs::write(p, data)?;
            Some(FileOp::Delete(p.clone(), None))
        }
    })
}

/// Writes a file atomically-ish: write a sibling temp file, then rename over the target.
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("{}.rustide-tmp", path.extension().and_then(|e| e.to_str()).unwrap_or("")));
    std::fs::write(&tmp, data)?;
    match std::fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(_) => {
            let r = std::fs::write(path, data);
            let _ = std::fs::remove_file(&tmp);
            r
        }
    }
}
