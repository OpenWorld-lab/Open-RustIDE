//! A debug adapter that runs a scripted session: stops at the first breakpoint, shows one
//! frame with one variable, then exits when continued.

use serde_json::{json, Value};

fn main() {
    let mut seq = 1000;
    rustide_protocol_tests::serve(|msg, send| {
        let mut next = || {
            seq += 1;
            seq
        };
        if msg["type"] == "response" {
            // Answer to our reverse request: report what the client said.
            let s = next();
            send(
                json!({"seq": s, "type": "event", "event": "output", "body": {"category": "console", "output": format!("runInTerminal success={}\n", msg["success"])}}),
            );
            return true;
        }
        let command = msg["command"].as_str().unwrap_or("").to_string();
        let args = msg["arguments"].clone();
        let mut respond = |send: &mut dyn FnMut(Value), success: bool, body: Value| {
            let s = next();
            let mut r = json!({"seq": s, "type": "response", "request_seq": msg["seq"], "command": command, "success": success, "body": body});
            if !success {
                r["message"] = json!("cannot launch");
            }
            send(r);
        };
        let event = |send: &mut dyn FnMut(Value), name: &str, body: Value| send(json!({"seq": 0, "type": "event", "event": name, "body": body}));
        match command.as_str() {
            "initialize" => respond(send, true, json!({"supportsConfigurationDoneRequest": true})),
            "launch" => {
                if args["program"] == "fail" {
                    respond(send, false, json!({}));
                } else {
                    respond(send, true, json!({}));
                    event(send, "initialized", json!({}));
                }
            }
            "setBreakpoints" => {
                let bps: Vec<Value> = args["breakpoints"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .map(|b| json!({"line": b["line"], "verified": b["line"] != 99}))
                    .collect();
                respond(send, true, json!({"breakpoints": bps}));
            }
            "setExceptionBreakpoints" => respond(send, true, json!({})),
            "configurationDone" => {
                respond(send, true, json!({}));
                event(send, "output", json!({"category": "stdout", "output": "started\n"}));
                event(send, "stopped", json!({"reason": "breakpoint", "threadId": 1, "description": "Paused on breakpoint"}));
                let s = next();
                send(json!({"seq": s, "type": "request", "command": "runInTerminal", "arguments": {"args": ["echo"]}}));
            }
            "threads" => respond(send, true, json!({"threads": [{"id": 1, "name": "main"}]})),
            "stackTrace" => {
                respond(send, true, json!({"stackFrames": [{"id": 10, "name": "main", "source": {"path": "/src/main.rs"}, "line": 3, "column": 5}]}))
            }
            "scopes" => respond(send, true, json!({"scopes": [{"name": "Locals", "variablesReference": 100}]})),
            "variables" => respond(send, true, json!({"variables": [{"name": "x", "value": "42", "type": "i32", "variablesReference": 0}]})),
            "evaluate" => respond(send, true, json!({"result": format!("{} = 84", args["expression"].as_str().unwrap_or(""))})),
            "continue" => {
                respond(send, true, json!({"allThreadsContinued": true}));
                event(send, "continued", json!({"threadId": 1}));
                event(send, "exited", json!({"exitCode": 0}));
                event(send, "terminated", json!({}));
            }
            "disconnect" => {
                respond(send, true, json!({}));
                return false;
            }
            _ => respond(send, false, json!({})),
        }
        true
    });
}
