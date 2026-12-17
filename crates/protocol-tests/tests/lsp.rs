//! The LSP client against the scripted server: every feature the workbench uses.

use rustide_lsp::{LspClient, LspEvent, Severity};
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn server() -> Vec<String> {
    vec![env!("CARGO_BIN_EXE_fake-lsp").to_string()]
}

/// Polls until `pick` returns something, or fails after 10 s.
fn wait<T>(c: &mut LspClient, mut pick: impl FnMut(LspEvent) -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        for e in c.poll() {
            if let Some(t) = pick(e) {
                return t;
            }
        }
        assert!(Instant::now() < deadline, "the server did not answer in time");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn file() -> PathBuf {
    std::env::temp_dir().join("rustide-lsp-test").join("main.rs")
}

fn started() -> LspClient {
    let mut c = LspClient::start("rust", &server(), &std::env::temp_dir()).expect("spawn fake-lsp");
    let name = wait(&mut c, |e| match e {
        LspEvent::Ready { server } => Some(server),
        _ => None,
    });
    assert_eq!(name, "fake-lsp");
    assert!(c.capabilities["hoverProvider"].as_bool().unwrap());
    c
}

#[test]
fn requests_before_initialize_are_queued_and_diagnostics_arrive() {
    let mut c = LspClient::start("rust", &server(), &std::env::temp_dir()).expect("spawn fake-lsp");
    // Sent before the initialize answer: must be queued, not lost.
    c.did_open(&file(), "rust", "let abc = 1;");
    let d = wait(&mut c, |e| match e {
        LspEvent::Diagnostics { path, diagnostics } => Some((path, diagnostics)),
        _ => None,
    });
    assert_eq!(d.0, file());
    assert_eq!(d.1.len(), 1);
    let diag = &d.1[0];
    assert_eq!(diag.severity, Severity::Warning);
    assert_eq!((diag.range.start, diag.range.end), ((0, 4), (0, 7)));
    assert_eq!((diag.message.as_str(), diag.source.as_str(), diag.code.as_str()), ("unused variable", "fake", "42"));

    c.did_change(&file(), "let abc = 2;");
    let msg = wait(&mut c, |e| match e {
        LspEvent::Diagnostics { diagnostics, .. } => diagnostics.first().map(|d| (d.message.clone(), d.code.clone(), d.severity)),
        _ => None,
    });
    assert_eq!(msg, ("version 2".to_string(), "E1".to_string(), Severity::Error));
}

#[test]
fn server_requests_are_answered() {
    let mut c = started();
    let log = wait(&mut c, |e| match e {
        LspEvent::Log(l) if l.contains("configuration answered") => Some(l),
        _ => None,
    });
    assert!(log.ends_with("[null,null]"), "{log}");
}

#[test]
fn hover_completion_and_navigation() {
    let mut c = started();
    let f = file();
    c.hover(&f, 0, 4);
    assert_eq!(wait(&mut c, |e| if let LspEvent::Hover { text, .. } = e { Some(text) } else { None }), "**fn** main()");

    c.completion(&f, 2, 7);
    let items = wait(&mut c, |e| if let LspEvent::Completion { items, .. } = e { Some(items) } else { None });
    assert_eq!(items.len(), 2);
    assert_eq!((items[0].label.as_str(), items[0].insert_text.as_str(), items[0].kind), ("println!", "println!()", 3));
    assert_eq!(items[0].range.as_ref().map(|r| (r.start, r.end)), Some(((2, 4), (2, 7))));
    assert_eq!((items[1].insert_text.as_str(), items[1].sort_text.as_str()), ("print", "b"));
    assert!(items[1].range.is_none());

    c.definition(&f, 1, 0);
    let defs = wait(&mut c, |e| if let LspEvent::Definition(l) = e { Some(l) } else { None });
    assert_eq!(defs.len(), 1);
    assert_eq!(defs[0].range.start, (5, 3), "a LocationLink jumps to its selection range");

    c.references(&f, 1, 0);
    let refs = wait(&mut c, |e| if let LspEvent::References(l) = e { Some(l) } else { None });
    assert_eq!(refs.iter().map(|l| l.range.start).collect::<Vec<_>>(), vec![(1, 0), (7, 2)]);
}

#[test]
fn edits_symbols_and_shutdown() {
    let mut c = started();
    let f = file();
    c.formatting(&f, 2, true);
    let edits = wait(&mut c, |e| if let LspEvent::Edits { edits, .. } = e { Some(edits) } else { None });
    assert_eq!(edits[0].new_text, "2", "the tab size reaches the server");

    c.rename(&f, 0, 0, "renamed");
    let ws = wait(&mut c, |e| if let LspEvent::WorkspaceEdit(v) = e { Some(v) } else { None });
    assert_eq!(ws.len(), 1);
    assert_eq!(ws[0].1[0].new_text, "renamed");

    c.document_symbols(&f);
    let syms = wait(&mut c, |e| if let LspEvent::Symbols { symbols, .. } = e { Some(symbols) } else { None });
    assert_eq!(syms.iter().map(|s| (s.name.as_str(), s.depth)).collect::<Vec<_>>(), vec![("main", 0), ("x", 1)]);

    c.shutdown();
    wait(&mut c, |e| matches!(e, LspEvent::Exited(_)).then_some(()));
    assert!(!c.alive);
}
