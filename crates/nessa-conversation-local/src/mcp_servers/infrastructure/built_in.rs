use futures_util::FutureExt;
use nessa_agent_ports::agent_execution::mcp_servers::{CallGate, GrantedSession, McpOwner};
use nessa_mcp_protocol::{
    answered_protocol_version, handle_skill_method, insert_server_skills_capabilities,
};
use nessa_mcp_servers::application::{
    BuiltInAnswer, BuiltInServer, MAX_BUILT_IN_CALLS, MAX_BUILT_IN_LINE_BYTES,
};
use nessa_telemetry::{Run, Runs, StartedBy};
use serde_json::{json, Map, Value};
use std::{
    collections::HashMap,
    future::Future,
    io,
    panic::AssertUnwindSafe,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt},
    sync::{mpsc, watch},
};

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
    let (answers, mut answered) = mpsc::channel::<Finished>(MAX_BUILT_IN_CALLS);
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
                let (message, delivered) = match answer {
                    Ok(answer) => (
                        json!({"jsonrpc": "2.0", "id": id, "result": answer.result}),
                        answer.delivered,
                    ),
                    Err(Crashed) => (
                        error(id, -32603, "the tool crashed; part of its work may be done"),
                        None,
                    ),
                };
                if write(&mut output, &message).await.is_err() {
                    break;
                }
                if let Some(delivered) = delivered {
                    delivered();
                }
            }
            () = async { drop(over.wait_for(|over| *over).await) } => break,
        }
    }
    calls.end();
}

struct Crashed;
type Finished = (String, Result<BuiltInAnswer, Crashed>);

fn answer_later(
    run: Run,
    answers: mpsc::Sender<Finished>,
    key: String,
    work: impl Future<Output = BuiltInAnswer> + Send + 'static,
) {
    tokio::spawn(run.carry(async move {
        let answer = AssertUnwindSafe(work).catch_unwind().await.map_err(|_| {
            tracing::error!("a built-in tool crashed");
            Crashed
        });
        let _ = answers.send((key, answer)).await;
    }));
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

impl NotStarted {
    fn told(self, id: Value) -> Option<Value> {
        let (code, why) = match self {
            Self::Running => (-32600, "a call with this id is already running"),
            Self::Full => (-32000, "too many calls are running on this server"),
            Self::Over => return None,
        };
        Some(error(id, code, why))
    }
}

impl Calls {
    fn stops(&self) -> MutexGuard<'_, HashMap<String, watch::Sender<bool>>> {
        self.stops.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn start(&self, id: String) -> Result<watch::Receiver<bool>, NotStarted> {
        let mut stops = self.stops();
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
        if let Some(stop) = self.stops().get(id) {
            stop.send_replace(true);
        }
    }

    fn finish(&self, id: &str) -> bool {
        let stop = self.stops().remove(id);
        stop.is_some_and(|stop| !*stop.borrow())
    }

    fn end(&self) {
        let stops = self.stops();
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

fn handle(
    served: &Served,
    calls: &Calls,
    answers: &mpsc::Sender<Finished>,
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
        if method == Some("notifications/cancelled") {
            if let Some(request) = params.get("requestId") {
                calls.stop(&request.to_string());
            }
        }
        return None;
    };
    let result = match method {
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
        Some("tools/list") => {
            let key = id.to_string();
            if let Err(why) = calls.start(key.clone()) {
                return why.told(id);
            }
            let server = server.clone();
            let session = owner.session().clone();
            let run = runs.begin(None, StartedBy::Request("agent tools listed"));
            answer_later(run, answers.clone(), key, async move {
                json!({"tools": server.offered(&session).await}).into()
            });
            return None;
        }
        Some("tools/call") => {
            let key = id.to_string();
            let Some(tool) = params.get("name").and_then(Value::as_str) else {
                return Some(error(id, -32602, "a tool call names its tool"));
            };
            let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
            let stopped = match calls.start(key.clone()) {
                Ok(stopped) => stopped,
                Err(why) => return why.told(id),
            };
            let server = server.clone();
            let session = owner.session().clone();
            let tool = tool.to_owned();
            let gate = gate.clone();
            let run = runs.begin(None, StartedBy::Request("agent tool"));
            answer_later(run, answers.clone(), key, async move {
                let admitted = match gate {
                    Some(gate) => gate.admit("tools/call").await,
                    None => Ok(()),
                };
                match admitted {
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
                }
            });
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

#[cfg(test)]
mod poison_tests {
    use super::*;

    #[test]
    fn poisoned_calls_mutex_recovers_on_start_stop_finish_and_end() {
        let calls = Arc::new(Calls::default());
        let poisoned = Arc::clone(&calls);
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let _guard = poisoned.stops.lock().unwrap();
            panic!("poison running calls mutex");
        }));
        assert!(calls.stops.is_poisoned());

        let stopped = calls
            .start("1".to_owned())
            .ok()
            .expect("start after poison");
        assert!(!*stopped.borrow());
        calls.stop("1");
        assert!(*stopped.borrow());
        assert!(!calls.finish("1"));

        let active = calls.start("2".to_owned()).ok().expect("second call");
        calls.end();
        assert!(*active.borrow());
        assert!(matches!(calls.start("3".to_owned()), Err(NotStarted::Over)));
    }
}
