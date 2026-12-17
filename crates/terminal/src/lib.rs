//! Integrated terminal. VS Code runs shells in a separate "pty host" process through
//! node-pty (ConPTY on Windows) and renders with xterm.js; Open RustIDE opens the pty in-process
//! (portable-pty), parses the output with a VT state machine (vte) into its own screen
//! model (`screen.rs`) and keeps `terminal.integrated.scrollback` lines (default 1000).
//! A reader thread owns the parser, so the UI never waits on the shell.

pub mod screen;

pub use screen::{Cell, Color, Screen};

use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub struct Terminal {
    pub screen: Arc<Mutex<Screen>>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn Child + Send + Sync>,
    pub exited: Arc<AtomicBool>,
    /// Set by the reader when new output arrived (the UI repaints).
    pub dirty: Arc<AtomicBool>,
    pub shell_name: String,
}

/// The default shell, following VS Code's default profiles (PowerShell on Windows,
/// `$SHELL` elsewhere).
pub fn default_shell(profile: &str) -> (String, Vec<String>) {
    if cfg!(windows) {
        match profile {
            "Command Prompt" => ("cmd.exe".into(), vec![]),
            "Git Bash" => {
                let candidates = [r"C:\Program Files\Git\bin\bash.exe", r"C:\Program Files (x86)\Git\bin\bash.exe"];
                for c in candidates {
                    if Path::new(c).exists() {
                        return (c.into(), vec!["--login".into(), "-i".into()]);
                    }
                }
                ("powershell.exe".into(), vec!["-NoLogo".into()])
            }
            _ => {
                let pwsh = std::env::var_os("ProgramFiles").map(|p| Path::new(&p).join("PowerShell").join("7").join("pwsh.exe"));
                match pwsh {
                    Some(p) if p.exists() => (p.to_string_lossy().into_owned(), vec!["-NoLogo".into()]),
                    _ => ("powershell.exe".into(), vec!["-NoLogo".into()]),
                }
            }
        }
    } else {
        (std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into()), vec![])
    }
}

impl Terminal {
    pub fn spawn(shell: &str, args: &[String], cwd: &Path, cols: u16, rows: u16, scrollback: usize) -> Result<Terminal, String> {
        let pty = native_pty_system();
        let pair = pty.openpty(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 }).map_err(|e| e.to_string())?;
        let mut cmd = CommandBuilder::new(shell);
        for a in args {
            cmd.arg(a);
        }
        cmd.cwd(cwd);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd.env("TERM_PROGRAM", "open-rustide");
        let child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
        let writer: Arc<Mutex<Box<dyn Write + Send>>> = Arc::new(Mutex::new(pair.master.take_writer().map_err(|e| e.to_string())?));
        let screen = Arc::new(Mutex::new(Screen::new(cols as usize, rows as usize, scrollback)));
        let exited = Arc::new(AtomicBool::new(false));
        let dirty = Arc::new(AtomicBool::new(true));
        let (s2, e2, d2, w2) = (screen.clone(), exited.clone(), dirty.clone(), writer.clone());
        std::thread::Builder::new()
            .name("terminal-reader".into())
            .spawn(move || {
                let mut parser = vte::Parser::new();
                let mut buf = [0u8; 8192];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            let replies = {
                                let mut s = s2.lock().unwrap();
                                parser.advance(&mut *s, &buf[..n]);
                                std::mem::take(&mut s.replies)
                            };
                            if !replies.is_empty() {
                                let mut w = w2.lock().unwrap();
                                let _ = w.write_all(&replies);
                                let _ = w.flush();
                            }
                            d2.store(true, Ordering::Relaxed);
                        }
                    }
                }
                e2.store(true, Ordering::Relaxed);
                d2.store(true, Ordering::Relaxed);
            })
            .map_err(|e| e.to_string())?;
        let shell_name = Path::new(shell).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| shell.into());
        Ok(Terminal { screen, writer, master: pair.master, child, exited, dirty, shell_name })
    }

    pub fn write(&self, bytes: &[u8]) {
        let mut w = self.writer.lock().unwrap();
        let _ = w.write_all(bytes);
        let _ = w.flush();
    }

    /// Pastes text, wrapped in bracketed-paste markers when the shell asked for them.
    pub fn paste(&self, text: &str) {
        let bracketed = self.screen.lock().unwrap().bracketed_paste;
        let t = text.replace("\r\n", "\r").replace('\n', "\r");
        if bracketed {
            self.write(format!("\x1b[200~{t}\x1b[201~").as_bytes());
        } else {
            self.write(t.as_bytes());
        }
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        let mut s = self.screen.lock().unwrap();
        if s.cols == cols as usize && s.rows == rows as usize {
            return;
        }
        s.resize(cols as usize, rows as usize);
        drop(s);
        let _ = self.master.resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 });
    }

    pub fn is_exited(&self) -> bool {
        self.exited.load(Ordering::Relaxed)
    }

    pub fn kill(&mut self) {
        let _ = self.child.kill();
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.kill();
    }
}

/// Keys the UI forwards to the shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Enter,
    Backspace,
    Tab,
    Escape,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Delete,
    Insert,
    F(u8),
}

/// The bytes xterm sends for a key (application cursor mode changes the arrows).
pub fn key_bytes(k: Key, ctrl: bool, alt: bool, shift: bool, app_cursor: bool) -> Vec<u8> {
    let modc = 1 + (shift as u8) + 2 * (alt as u8) + 4 * (ctrl as u8);
    let arrow = |c: char| -> Vec<u8> {
        if modc > 1 {
            format!("\x1b[1;{modc}{c}").into_bytes()
        } else if app_cursor {
            format!("\x1bO{c}").into_bytes()
        } else {
            format!("\x1b[{c}").into_bytes()
        }
    };
    let tilde = |n: u8| -> Vec<u8> {
        if modc > 1 {
            format!("\x1b[{n};{modc}~").into_bytes()
        } else {
            format!("\x1b[{n}~").into_bytes()
        }
    };
    match k {
        Key::Enter => b"\r".to_vec(),
        Key::Backspace => {
            if ctrl {
                vec![0x08]
            } else {
                vec![0x7f]
            }
        }
        Key::Tab => {
            if shift {
                b"\x1b[Z".to_vec()
            } else {
                b"\t".to_vec()
            }
        }
        Key::Escape => vec![0x1b],
        Key::Up => arrow('A'),
        Key::Down => arrow('B'),
        Key::Right => arrow('C'),
        Key::Left => arrow('D'),
        Key::Home => arrow('H'),
        Key::End => arrow('F'),
        Key::Insert => tilde(2),
        Key::Delete => tilde(3),
        Key::PageUp => tilde(5),
        Key::PageDown => tilde(6),
        Key::F(n) => match n {
            1 => b"\x1bOP".to_vec(),
            2 => b"\x1bOQ".to_vec(),
            3 => b"\x1bOR".to_vec(),
            4 => b"\x1bOS".to_vec(),
            5 => tilde(15),
            6 => tilde(17),
            7 => tilde(18),
            8 => tilde(19),
            9 => tilde(20),
            10 => tilde(21),
            11 => tilde(23),
            _ => tilde(24),
        },
    }
}

/// Ctrl+letter as a control byte (Ctrl+C = 0x03).
pub fn ctrl_char(c: char) -> Option<u8> {
    let c = c.to_ascii_lowercase();
    match c {
        'a'..='z' => Some(c as u8 - b'a' + 1),
        '[' => Some(0x1b),
        '\\' => Some(0x1c),
        ']' => Some(0x1d),
        ' ' | '@' => Some(0),
        _ => None,
    }
}
