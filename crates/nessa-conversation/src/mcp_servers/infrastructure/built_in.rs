//! A server the gateway serves itself, on a stand-in's relay connection, in
//! place of a process it would relay to (issue #700): MCP's JSON-RPC, one
//! message a line, as a stdio server speaks it.
//!
//! ```text
//!   initialize ──▶ answered_protocol_version(asked) and its tools capability
//!   tools/list ──▶ BuiltInServer::tools
//!   tools/call ──▶ BuiltInServer::call(session, call, tool, arguments, stop) ──▶ its result
//!     written ──▶ its delivered hook (a cancelled call's is dropped uncalled)
//!   notifications/cancelled ──▶ that call's stop
//!   the stand-in gone, or its grant revoked ──▶ every call's stop ──▶ the end
//! ```
//!
//! Arrows are messages and calls, in order. A call runs on a task of its
//! own, so the connection keeps reading while it runs, and at most
//! [`MAX_BUILT_IN_CALLS`] run at once. A line past [`MAX_BUILT_IN_LINE_BYTES`]
//! ends the connection. Stopping a call asks it to stop; it records its own
//! end, whether or not anyone is left to read its answer.
use crate::application::MAX_DIRECTORY_WRITE_BYTES;
use crate::domain::MAX_DIRECTORY_PATH_BYTES;
use crate::mcp_servers::application::{BuiltInAnswer, BuiltInServer};
use nessa_agent_ports::agent_execution::mcp_servers::{CallGate, GrantedSession, McpOwner};
use nessa_mcp_protocol::{
    answered_protocol_version, handle_skill_method, insert_server_skills_capabilities,
};
use nessa_telemetry::{Runs, StartedBy};
use serde_json::{json, Map, Value};
use std::{
    collections::HashMap,
    io,
    sync::{Arc, Mutex},
};
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt},
    sync::{mpsc, watch},
};

/// The longest message a harness may send, newline included: room for a
/// call's envelope and the largest `directory_write` its schema admits, every
/// character escaped as JSON's longest form (`\uXXXX\uXXXX`, 12 bytes).
pub const MAX_BUILT_IN_LINE_BYTES: usize =
    64 * 1024 + 12 * (MAX_DIRECTORY_WRITE_BYTES + MAX_DIRECTORY_PATH_BYTES);
/// Most tool calls one connection runs at once.
pub const MAX_BUILT_IN_CALLS: usize = 8;

pub(super) struct Served {
    pub(super) server: Arc<dyn BuiltInServer>,
    pub(super) owner: McpOwner,
    pub(super) gate: Option<Arc<dyn CallGate>>,
    pub(super) runs: Runs,
}

pub(super) async fn serve(
    served: Served,
    mut input: impl AsyncBufRead + Unpin,
    mut output: impl AsyncWrite + Unpin,
) {
    let Ok(calls) = served.owner.admit(|| Arc::new(Calls::default())) else {
        return;
    };
    let mut over = calls.over.subscribe();
    let (answers, mut answered) = mpsc::channel::<(String, BuiltInAnswer)>(MAX_BUILT_IN_CALLS);
    let mut line = Vec::new();
    loop {
        tokio::select! {
            read = next_line(&mut input, &mut line) => {
                let Ok(Some(message)) = read else { break };
                let answer = handle(&served, &calls, &answers, &message);
                if let Some(answer) = answer {
                    if write(&mut output, &answer).await.is_err() {
                        break;
                    }
                }
            }
            Some((id, answer)) = answered.recv() => {
                if !calls.finish(&id) {
                    continue;
                }
                let id: Value = serde_json::from_str(&id).unwrap_or(Value::Null);
                let message = json!({"jsonrpc": "2.0", "id": id, "result": answer.result});
                if write(&mut output, &message).await.is_err() {
                    break;
                }
                if let Some(delivered) = answer.delivered {
                    delivered();
                }
            }
            () = async { drop(over.wait_for(|over| *over).await) } => break,
        }
    }
    calls.end();
}

#[derive(Default)]
struct Calls {
    stops: Mutex<HashMap<String, watch::Sender<bool>>>,
    over: watch::Sender<bool>,
}

enum NotStarted {
    Running,
    Full,
    Over,
}

impl Calls {
    fn start(&self, id: String) -> Result<watch::Receiver<bool>, NotStarted> {
        let mut stops = self.stops.lock().expect("running calls");
        if *self.over.borrow() {
            return Err(NotStarted::Over);
        }
        if stops.contains_key(&id) {
            return Err(NotStarted::Running);
        }
        if stops.len() >= MAX_BUILT_IN_CALLS {
            return Err(NotStarted::Full);
        }
        let (stop, stopped) = watch::channel(false);
        stops.insert(id, stop);
        Ok(stopped)
    }

    fn stop(&self, id: &str) {
        if let Some(stop) = self.stops.lock().expect("running calls").get(id) {
            stop.send_replace(true);
        }
    }

    fn finish(&self, id: &str) -> bool {
        let stop = self.stops.lock().expect("running calls").remove(id);
        stop.is_some_and(|stop| !*stop.borrow())
    }

    fn end(&self) {
        let stops = self.stops.lock().expect("running calls");
        self.over.send_replace(true);
        for stop in stops.values() {
            stop.send_replace(true);
        }
    }
}

impl GrantedSession for Calls {
    fn grant_revoked(self: Arc<Self>) {
        self.end();
    }
}

/// The answer to one message, if it has one; a call answers later.
fn handle(
    served: &Served,
    calls: &Calls,
    answers: &mpsc::Sender<(String, BuiltInAnswer)>,
    message: &[u8],
) -> Option<Value> {
    let Served {
        server,
        owner,
        gate,
        runs,
    } = served;
    let Ok(message) = serde_json::from_slice::<Value>(message) else {
        return Some(error(Value::Null, -32700, "the message is not JSON"));
    };
    if !message.is_object() {
        return Some(error(
            Value::Null,
            -32600,
            "one request a message; batches are not served",
        ));
    }
    let method = message.get("method").and_then(Value::as_str);
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let Some(id) = message.get("id").cloned() else {
        // A notification: only a cancellation is acted on.
        if method == Some("notifications/cancelled") {
            if let Some(request) = params.get("requestId") {
                calls.stop(&request.to_string());
            }
        }
        return None;
    };
    let result = match method {
        // A response to something this server never asks: ignored.
        None => return None,
        Some("initialize") => {
            let version =
                answered_protocol_version(params.get("protocolVersion").and_then(Value::as_str));
            let mut capabilities = Map::new();
            capabilities.insert("tools".to_owned(), json!({"listChanged": false}));
            if server.skills().is_some_and(|catalog| !catalog.is_empty()) {
                insert_server_skills_capabilities(&mut capabilities);
            }
            json!({
                "protocolVersion": version,
                "capabilities": Value::Object(capabilities),
                "serverInfo": {"name": server.name(), "version": env!("CARGO_PKG_VERSION")},
            })
        }
        Some("ping") => json!({}),
        Some("tools/list") => json!({"tools": server.tools()}),
        Some("tools/call") => {
            let key = id.to_string();
            let Some(tool) = params.get("name").and_then(Value::as_str) else {
                return Some(error(id, -32602, "a tool call names its tool"));
            };
            let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
            let stopped = match calls.start(key.clone()) {
                Ok(stopped) => stopped,
                Err(NotStarted::Running) => {
                    return Some(error(id, -32600, "a call with this id is already running"));
                }
                Err(NotStarted::Full) => {
                    return Some(error(
                        id,
                        -32000,
                        "too many calls are running on this server",
                    ));
                }
                Err(NotStarted::Over) => return None,
            };
            let server = server.clone();
            let session = owner.session().clone();
            let tool = tool.to_owned();
            let gate = gate.clone();
            let answers = answers.clone();
            let run = runs.begin(None, StartedBy::Request("agent tool"));
            tokio::spawn(run.carry(async move {
                let admitted = match gate {
                    Some(gate) => gate.admit("tools/call").await,
                    None => Ok(()),
                };
                let result = match admitted {
                    Ok(()) => {
                        server
                            .call(
                                &session,
                                uuid::Uuid::new_v4().to_string(),
                                tool,
                                arguments,
                                stopped,
                            )
                            .await
                    }
                    Err(message) => json!({
                        "content": [{"type": "text", "text": message}],
                        "isError": true,
                    })
                    .into(),
                };
                let _ = answers.send((key, result)).await;
            }));
            return None;
        }
        Some(other) => {
            if let Some(catalog) = server.skills().filter(|catalog| !catalog.is_empty()) {
                if let Some(handled) = handle_skill_method(catalog, other, &params) {
                    return Some(match handled {
                        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
                        Err((code, message)) => error(id, code, &message),
                    });
                }
            }
            return Some(error(id, -32601, "no such method"));
        }
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

async fn write(output: &mut (impl AsyncWrite + Unpin), message: &Value) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(message).map_err(io::Error::other)?;
    bytes.push(b'\n');
    output.write_all(&bytes).await?;
    output.flush().await
}

/// The next line of `input`, newline included, gathered in `line`; `None` at
/// its end. Safe to cancel: what was read stays in `line` for the next call.
async fn next_line(
    input: &mut (impl AsyncBufRead + Unpin),
    line: &mut Vec<u8>,
) -> io::Result<Option<Vec<u8>>> {
    loop {
        let available = input.fill_buf().await?;
        if available.is_empty() {
            return Ok(None);
        }
        let (taken, ended) = match available.iter().position(|byte| *byte == b'\n') {
            Some(at) => (at + 1, true),
            None => (available.len(), false),
        };
        line.extend_from_slice(&available[..taken]);
        input.consume(taken);
        if line.len() > MAX_BUILT_IN_LINE_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "a message longer than the server reads",
            ));
        }
        if ended {
            return Ok(Some(std::mem::take(line)));
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/mcp_servers/built_in.rs"]
mod tests;
