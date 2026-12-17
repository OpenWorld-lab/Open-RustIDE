//! The DAP client against the scripted adapter: the start sequence, a stop at a breakpoint
//! with its frame, scope and variable, evaluate, reverse requests, continue to exit.

use rustide_dap::{DapClient, DapEvent, State};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn adapter() -> Vec<String> {
    vec![env!("CARGO_BIN_EXE_fake-dap").to_string()]
}

fn collect_until(c: &mut DapClient, all: &mut Vec<DapEvent>, mut done: impl FnMut(&DapEvent) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        for e in c.poll() {
            let stop = done(&e);
            all.push(e);
            if stop {
                return;
            }
        }
        assert!(Instant::now() < deadline, "the adapter did not answer in time; got {all:#?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn full_session() {
    let src = PathBuf::from("/src/main.rs");
    let mut bps = BTreeMap::new();
    // Lines are 0-based in the client; the adapter refuses line 99 (1-based).
    bps.insert(src.clone(), vec![2, 98]);
    let cfg = json!({"type": "fake", "request": "launch", "program": "demo"});
    let mut c = DapClient::start(&adapter(), cfg, &std::env::temp_dir(), bps).expect("spawn fake-dap");
    assert_eq!(c.state, State::Initializing);

    // The stop brings threads, the stack, scopes and variables; the adapter also sends a
    // runInTerminal request, which the client must decline. Wait for both.
    let mut ev = Vec::new();
    let (mut got_vars, mut got_reverse) = (false, false);
    collect_until(&mut c, &mut ev, |e| {
        got_vars |= matches!(e, DapEvent::Variables { .. });
        got_reverse |= matches!(e, DapEvent::Output { text, .. } if text.starts_with("runInTerminal"));
        got_vars && got_reverse
    });
    assert_eq!(c.state, State::Stopped);
    assert_eq!(c.stopped_thread, Some(1));
    assert!(ev.iter().any(|e| matches!(e, DapEvent::Initialized)));
    let verified =
        ev.iter().find_map(|e| if let DapEvent::BreakpointsVerified { path, lines } = e { Some((path.clone(), lines.clone())) } else { None }).unwrap();
    assert_eq!(verified, (src.clone(), vec![(2, true), (98, false)]));
    assert!(ev.iter().any(|e| matches!(e, DapEvent::Output { category, text } if category == "stdout" && text == "started\n")));
    assert!(ev.iter().any(|e| matches!(e, DapEvent::Stopped { thread_id: 1, reason, .. } if reason == "breakpoint")));
    assert!(ev.iter().any(|e| matches!(e, DapEvent::Threads(t) if t == &vec![(1, "main".to_string())])));
    let frames = ev.iter().find_map(|e| if let DapEvent::StackTrace { frames, .. } = e { Some(frames.clone()) } else { None }).unwrap();
    assert_eq!((frames[0].id, frames[0].line, frames[0].column), (10, 2, 4), "1-based lines and columns become 0-based");
    assert_eq!(frames[0].path, Some(src));
    let vars = ev.iter().find_map(|e| if let DapEvent::Variables { reference, variables } = e { Some((*reference, variables.clone())) } else { None }).unwrap();
    assert_eq!(vars.0, 100);
    assert_eq!((vars.1[0].name.as_str(), vars.1[0].value.as_str(), vars.1[0].type_name.as_str()), ("x", "42", "i32"));

    assert!(ev.iter().any(|e| matches!(e, DapEvent::Output { text, .. } if text == "runInTerminal success=false\n")), "reverse requests are declined");

    c.evaluate("x * 2", Some(10));
    let mut ev = Vec::new();
    collect_until(&mut c, &mut ev, |e| matches!(e, DapEvent::Evaluate { .. }));
    assert!(matches!(ev.last(), Some(DapEvent::Evaluate { expression, result }) if expression == "x * 2" && result == "x * 2 = 84"));

    c.continue_();
    let mut ev = Vec::new();
    collect_until(&mut c, &mut ev, |e| matches!(e, DapEvent::Terminated));
    assert!(ev.iter().any(|e| matches!(e, DapEvent::Exited(0))));
    assert_eq!(c.state, State::Ended);
}

#[test]
fn failed_launch_is_reported() {
    let cfg = json!({"type": "fake", "request": "launch", "program": "fail"});
    let mut c = DapClient::start(&adapter(), cfg, &std::env::temp_dir(), BTreeMap::new()).expect("spawn fake-dap");
    let mut ev = Vec::new();
    collect_until(&mut c, &mut ev, |e| matches!(e, DapEvent::Error(_)));
    assert!(matches!(ev.last(), Some(DapEvent::Error(m)) if m == "launch: cannot launch"));
}
