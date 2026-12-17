//! Base protocol shared by the Language Server Protocol and the Debug Adapter Protocol:
//! `Content-Length: N\r\n\r\n<json>` messages over a child process's stdin/stdout
//! (VS Code: `vscode-languageclient`/`vscode-jsonrpc` and `debugAdapter.ts`).
//! A reader thread parses stdout and a second thread collects stderr, so the UI thread
//! never blocks on the child.
#![forbid(unsafe_code)]

use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};

pub fn encode(v: &Value) -> Vec<u8> {
    let body = serde_json::to_vec(v).unwrap_or_default();
    let mut out = format!("Content-Length: {}\r\n\r\n", body.len()).into_bytes();
    out.extend(body);
    out
}

/// Reads one message; `Ok(None)` at end of stream.
pub fn read_message(r: &mut impl BufRead) -> std::io::Result<Option<Value>> {
    let mut len: Option<usize> = None;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let l = line.trim_end();
        if l.is_empty() {
            if len.is_some() {
                break;
            }
            continue;
        }
        if let Some((k, v)) = l.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().ok();
            }
        }
    }
    let n = len.unwrap_or(0);
    let mut buf = vec![0u8; n];
    r.read_exact(&mut buf)?;
    Ok(Some(serde_json::from_slice(&buf).unwrap_or(Value::Null)))
}

#[derive(Debug)]
pub enum Incoming {
    Message(Value),
    Stderr(String),
    Exited,
}

pub struct Process {
    child: Child,
    stdin: Arc<Mutex<ChildStdin>>,
    pub rx: Receiver<Incoming>,
    pub command: String,
}

impl Process {
    pub fn spawn(cmd: &[String], cwd: Option<&Path>) -> std::io::Result<Process> {
        let (prog, args) = cmd.split_first().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "empty command"))?;
        let mut c = Command::new(resolve_program(prog));
        c.args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Some(d) = cwd {
            c.current_dir(d);
        }
        no_console_window(&mut c);
        let mut child = c.spawn()?;
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        let stdin = Arc::new(Mutex::new(child.stdin.take().unwrap()));
        let (tx, rx) = channel();
        let tx2 = tx.clone();
        std::thread::Builder::new().name(format!("rpc-read {prog}")).spawn(move || {
            let mut r = BufReader::new(stdout);
            loop {
                match read_message(&mut r) {
                    Ok(Some(v)) => {
                        if tx.send(Incoming::Message(v)).is_err() {
                            break;
                        }
                    }
                    _ => {
                        let _ = tx.send(Incoming::Exited);
                        break;
                    }
                }
            }
        })?;
        std::thread::Builder::new().name(format!("rpc-err {prog}")).spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                if tx2.send(Incoming::Stderr(line)).is_err() {
                    break;
                }
            }
        })?;
        Ok(Process { child, stdin, rx, command: cmd.join(" ") })
    }

    pub fn send(&self, v: &Value) -> std::io::Result<()> {
        let mut w = self.stdin.lock().unwrap();
        w.write_all(&encode(v))?;
        w.flush()
    }

    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        self.kill();
    }
}

/// Finds `prog` on PATH (with Windows extensions) so `.cmd` shims such as
/// `typescript-language-server.cmd` start too.
pub fn resolve_program(prog: &str) -> PathBuf {
    let p = Path::new(prog);
    if p.is_absolute() || prog.contains('/') || prog.contains('\\') {
        return p.to_path_buf();
    }
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT").unwrap_or(".COM;.EXE;.BAT;.CMD".into()).split(';').map(|s| s.to_lowercase()).collect()
    } else {
        vec![String::new()]
    };
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            for e in &exts {
                let cand = dir.join(format!("{prog}{e}"));
                if cand.is_file() {
                    return cand;
                }
            }
        }
    }
    p.to_path_buf()
}

pub fn which(prog: &str) -> Option<PathBuf> {
    let p = resolve_program(prog);
    p.is_file().then_some(p)
}

#[cfg(windows)]
pub fn no_console_window(c: &mut Command) {
    use std::os::windows::process::CommandExt;
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
}
#[cfg(not(windows))]
pub fn no_console_window(_c: &mut Command) {}

/// `file:///C:/a%20b/c.rs` style URIs (VS Code `uri.ts`).
pub fn path_to_uri(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let mut enc = String::new();
    for ch in s.chars() {
        match ch {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '/' | '-' | '_' | '.' | '~' => enc.push(ch),
            ':' if enc.len() == 1 || enc.len() == 2 => enc.push_str("%3A"),
            c => {
                let mut b = [0u8; 4];
                for byte in c.encode_utf8(&mut b).bytes() {
                    enc.push_str(&format!("%{byte:02X}"));
                }
            }
        }
    }
    if enc.starts_with('/') {
        format!("file://{enc}")
    } else {
        format!("file:///{enc}")
    }
}

pub fn uri_to_path(uri: &str) -> PathBuf {
    let rest = uri.strip_prefix("file://").unwrap_or(uri);
    let bytes = rest.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&rest[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    let mut s = String::from_utf8_lossy(&out).into_owned();
    if cfg!(windows) {
        if s.len() > 2 && s.as_bytes()[0] == b'/' && s.as_bytes()[2] == b':' {
            s.remove(0);
        }
        s = s.replace('/', "\\");
    }
    PathBuf::from(s)
}

/// LSP positions count UTF-16 code units; the editor counts chars.
pub fn char_to_utf16(line: &str, col: usize) -> usize {
    line.chars().take(col).map(char::len_utf16).sum()
}

pub fn utf16_to_char(line: &str, u16col: usize) -> usize {
    let mut n = 0;
    for (i, c) in line.chars().enumerate() {
        if n >= u16col {
            return i;
        }
        n += c.len_utf16();
    }
    line.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn framing_roundtrip() {
        let v = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "x"});
        let bytes = encode(&v);
        let mut r = std::io::Cursor::new(bytes);
        assert_eq!(read_message(&mut r).unwrap().unwrap(), v);
    }
    #[test]
    fn uris() {
        let p = if cfg!(windows) { PathBuf::from(r"C:\a b\c.rs") } else { PathBuf::from("/a b/c.rs") };
        let u = path_to_uri(&p);
        assert!(u.contains("a%20b"));
        assert_eq!(uri_to_path(&u), p);
        assert_eq!(char_to_utf16("a😀b", 2), 3);
        assert_eq!(utf16_to_char("a😀b", 3), 2);
    }
}
