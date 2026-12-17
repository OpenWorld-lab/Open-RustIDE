//! Scripted language and debug servers for tests. They speak the real base protocol over
//! stdio, so the clients are exercised end to end: process spawn, framing, reader threads,
//! request/response matching and the start sequences.
#![forbid(unsafe_code)]

use serde_json::Value;
use std::io::{BufReader, Write};

/// Serves `handle` over stdin/stdout until stdin closes or `handle` returns `false`.
/// `handle` gets each incoming message and a sink for outgoing ones.
pub fn serve(mut handle: impl FnMut(&Value, &mut dyn FnMut(Value)) -> bool) {
    let stdin = std::io::stdin();
    let mut input = BufReader::new(stdin.lock());
    let stdout = std::io::stdout();
    let mut send = |v: Value| {
        let mut out = stdout.lock();
        let _ = out.write_all(&rustide_rpc::encode(&v));
        let _ = out.flush();
    };
    while let Ok(Some(msg)) = rustide_rpc::read_message(&mut input) {
        if !handle(&msg, &mut send) {
            break;
        }
    }
}
