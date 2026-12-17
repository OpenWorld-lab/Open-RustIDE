//! A language server that answers every request the client makes with fixed data.

use serde_json::{json, Value};

fn range(l1: u64, c1: u64, l2: u64, c2: u64) -> Value {
    json!({"start": {"line": l1, "character": c1}, "end": {"line": l2, "character": c2}})
}

fn main() {
    rustide_protocol_tests::serve(|msg, send| {
        let method = msg["method"].as_str().unwrap_or("");
        let uri = msg["params"]["textDocument"]["uri"].clone();
        let reply = |send: &mut dyn FnMut(Value), result: Value| send(json!({"jsonrpc": "2.0", "id": msg["id"], "result": result}));
        match method {
            "initialize" => {
                reply(send, json!({"capabilities": {"hoverProvider": true, "completionProvider": {}}, "serverInfo": {"name": "fake-lsp"}}));
                // A request from the server: the client must answer it.
                send(json!({"jsonrpc": "2.0", "id": "cfg-1", "method": "workspace/configuration", "params": {"items": [{"section": "a"}, {"section": "b"}]}}));
            }
            "textDocument/didOpen" => send(json!({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": {
                "uri": uri,
                "diagnostics": [{"range": range(0, 4, 0, 7), "severity": 2, "message": "unused variable", "source": "fake", "code": 42}]
            }})),
            "textDocument/didChange" => send(json!({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": {
                "uri": uri,
                "diagnostics": [{"range": range(1, 0, 1, 1), "message": format!("version {}", msg["params"]["textDocument"]["version"]), "code": "E1"}]
            }})),
            "textDocument/hover" => reply(send, json!({"contents": {"kind": "markdown", "value": "**fn** main()"}})),
            "textDocument/completion" => reply(
                send,
                json!({"isIncomplete": false, "items": [
                    {"label": "println!", "kind": 3, "detail": "macro", "textEdit": {"range": range(2, 4, 2, 7), "newText": "println!()"}},
                    {"label": "print", "insertText": "print", "sortText": "b"}
                ]}),
            ),
            "textDocument/definition" => reply(send, json!([{"targetUri": uri, "targetRange": range(5, 0, 9, 1), "targetSelectionRange": range(5, 3, 5, 7)}])),
            "textDocument/references" => reply(send, json!([{"uri": uri, "range": range(1, 0, 1, 4)}, {"uri": uri, "range": range(7, 2, 7, 6)}])),
            "textDocument/formatting" => reply(send, json!([{"range": range(0, 0, 0, 2), "newText": format!("{}", msg["params"]["options"]["tabSize"])}])),
            "textDocument/rename" => {
                let mut changes = serde_json::Map::new();
                changes.insert(uri.as_str().unwrap_or("").to_string(), json!([{"range": range(0, 0, 0, 3), "newText": msg["params"]["newName"]}]));
                reply(send, json!({"changes": changes}));
            }
            "textDocument/documentSymbol" => reply(
                send,
                json!([
                    {"name": "main", "kind": 12, "range": range(0, 0, 4, 1), "selectionRange": range(0, 3, 0, 7), "children": [
                        {"name": "x", "kind": 13, "range": range(1, 4, 1, 9), "selectionRange": range(1, 8, 1, 9)}
                    ]}
                ]),
            ),
            "shutdown" => reply(send, Value::Null),
            "exit" => return false,
            "" if msg["id"] == "cfg-1" => send(
                json!({"jsonrpc": "2.0", "method": "window/logMessage", "params": {"type": 3, "message": format!("configuration answered: {}", msg["result"])}}),
            ),
            _ => {}
        }
        true
    });
}
