//! What a grant keeps of the results its stand-ins forward: rows S1–S8 and
//! S11 of the "Forwarded results" table in `docs/design/mcp-connections.md`,
//! and rows A1–A6 and A9 of "Forwarded arguments", each test named after its
//! row. The store's own bound and replacement (S9, S10, A7, A8) are tested
//! with it, in `crates/nessa-agent-ports/tests/application/agent_execution/mcp_servers/forwarded.rs`.
use super::super::{framing::MAX_FRAME_BYTES, McpOwner, McpSession};
use super::fixture::{Behaviour, FixtureLauncher};
use super::{conversation, servers, Harness};
use nessa_agent_domain::agent_execution::tools::{
    McpCallArguments, ToolCallId, ToolContent, MAX_MCP_ARGUMENTS_BYTES, MAX_STRUCTURED_RESULT_BYTES,
};
use nessa_agent_ports::agent_execution::mcp_servers::STRUCTURED_RESULT_OMITTED;
use nessa_agent_ports::agent_execution::provider_fields::MAX_IDENTIFIER_BYTES;
use serde_json::{json, Value};
use std::{
    pin::Pin,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    task::{Context, Poll, Waker},
    time::Duration,
};
use tokio::io::{AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader, DuplexStream, WriteHalf};

/// A listed session on `fixture` with `behaviour`, under a grant the test
/// holds, so it can read what the grant kept.
async fn granted(behaviour: Behaviour) -> (McpSession, McpOwner, Arc<FixtureLauncher>) {
    let (servers, launcher, _) = servers(behaviour);
    let owner = McpOwner::new(conversation());
    let session = servers.open("fixture", owner.clone()).await.unwrap();
    session.list_tools().await.unwrap();
    (session, owner, launcher)
}

fn silent(method: &'static str) -> Behaviour {
    let mut behaviour = Behaviour::default();
    behaviour.silent.insert(method);
    behaviour
}

/// A `tools/call` of `tool` with `arguments`, under the harness's `id`, naming
/// the call `call` as Claude's harness does.
fn call(id: Value, tool: &str, arguments: Value, call: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": { "name": tool, "arguments": arguments,
                        "_meta": { "claudecode/toolUseId": call, "progressToken": 3 } } })
}

fn tool_call(id: &str) -> ToolCallId {
    ToolCallId::new(id).unwrap()
}

fn structured(json: &str) -> ToolContent {
    ToolContent::structured(json).unwrap()
}

/// A stand-in's output whose flush never finishes: the bytes it writes reach
/// the harness, but the stand-in stays inside that write. What it does after
/// the write can then not have happened yet when the harness has the answer.
struct HeldFlush(WriteHalf<DuplexStream>);
impl AsyncWrite for HeldFlush {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.0).poll_write(context, bytes)
    }
    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Poll::Pending
    }
    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.0).poll_shutdown(context)
    }
}

#[tokio::test]
async fn s1_a_structured_result_is_kept_under_the_harness_call_id_before_the_harness_is_answered() {
    let (session, owner, _) = granted(Behaviour::default()).await;
    let (harness, served) = tokio::io::duplex(64 * 1024);
    let (input, output) = tokio::io::split(served);
    tokio::spawn(session.serve(input, HeldFlush(output)));
    let (read, mut write) = tokio::io::split(harness);
    let mut lines = BufReader::new(read).lines();
    let mut request = serde_json::to_vec(&call(
        json!(1),
        "echo",
        json!({ "rows": [1, 2] }),
        json!("toolu_1"),
    ))
    .unwrap();
    request.push(b'\n');
    write.write_all(&request).await.unwrap();
    let answer: Value = serde_json::from_str(
        &tokio::time::timeout(Duration::from_secs(5), lines.next_line())
            .await
            .expect("answered within 5 s")
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        answer["result"]["structuredContent"],
        json!({ "rows": [1, 2] })
    );
    assert_eq!(owner.forwarded().take(&tool_call("toolu_1"), "other"), None);
    assert_eq!(
        owner.forwarded().take(&tool_call("toolu_1"), "fixture"),
        Some(structured(r#"{"rows":[1,2]}"#))
    );
}

#[tokio::test]
async fn s2_a_structured_result_past_the_bound_is_kept_as_said_never_cut() {
    let (session, owner, _) = granted(Behaviour::default()).await;
    let mut harness = Harness::attach(session);
    let past = "a".repeat(MAX_STRUCTURED_RESULT_BYTES);
    harness
        .send(call(
            json!(1),
            "echo",
            json!({ "pad": past }),
            json!("toolu_big"),
        ))
        .await;
    let answer = harness.next().await.unwrap();
    assert_eq!(answer["result"]["structuredContent"]["pad"], json!(past));
    assert_eq!(
        owner.forwarded().take(&tool_call("toolu_big"), "fixture"),
        Some(ToolContent::text(STRUCTURED_RESULT_OMITTED))
    );
    let mut harness = Harness::attach(granted_again(&owner).await);
    let fits = "a".repeat(MAX_STRUCTURED_RESULT_BYTES - 8);
    harness
        .send(call(
            json!(2),
            "echo",
            json!({ "p": fits }),
            json!("toolu_fits"),
        ))
        .await;
    harness.next().await.unwrap();
    assert_eq!(
        owner.forwarded().take(&tool_call("toolu_fits"), "fixture"),
        Some(structured(&json!({ "p": fits }).to_string()))
    );
}

/// Another listed session under `owner`'s grant.
async fn granted_again(owner: &McpOwner) -> McpSession {
    let (servers, _, _) = servers(Behaviour::default());
    let session = servers.open("fixture", owner.clone()).await.unwrap();
    session.list_tools().await.unwrap();
    session
}

#[tokio::test]
async fn s3_a_result_without_structured_content_keeps_nothing() {
    let (session, owner, _) = granted(Behaviour::default()).await;
    let mut harness = Harness::attach(session);
    harness
        .send(call(json!(1), "echo", Value::Null, json!("toolu_null")))
        .await;
    harness
        .send(call(json!(2), "remember", json!({}), json!("toolu_text")))
        .await;
    let answers = [harness.next().await.unwrap(), harness.next().await.unwrap()];
    assert!(answers.iter().all(|answer| answer.get("result").is_some()));
    assert_eq!(owner.forwarded().results_len(), 0);
}

#[tokio::test]
async fn s4_an_error_answer_keeps_nothing() {
    let (session, owner, _) = granted(Behaviour::default()).await;
    let mut harness = Harness::attach(session);
    harness
        .send(call(json!(1), "nope", json!({}), json!("toolu_error")))
        .await;
    let answer = harness.next().await.unwrap();
    assert_eq!(answer["error"]["code"], -32602);
    assert_eq!(owner.forwarded().results_len(), 0);
}

#[tokio::test]
async fn s4_a_result_too_large_to_answer_the_harness_with_keeps_nothing() {
    let (session, owner, launcher) = granted(silent("tools/call")).await;
    let server = launcher.server(0);
    let mut harness = Harness::attach(session);
    let id = json!("i".repeat(200));
    harness
        .send(call(id.clone(), "echo", json!({}), json!("toolu_huge")))
        .await;
    server.arrived("tools/call", 1).await;
    let upstream = server.with_method("tools/call")[0]["id"].clone();
    let answer = |text: String| {
        json!({ "jsonrpc": "2.0", "id": upstream, "result": {
            "content": [{ "type": "text", "text": text }], "structuredContent": { "rows": 1 } } })
    };
    let padding = MAX_FRAME_BYTES - serde_json::to_vec(&answer(String::new())).unwrap().len();
    server.send(answer("a".repeat(padding)));
    let refused = harness.next().await.unwrap();
    assert_eq!(
        (refused["id"].clone(), refused["error"]["code"].clone()),
        (id, json!(-32603))
    );
    assert_eq!(owner.forwarded().results_len(), 0);
}

#[tokio::test]
async fn s5_a_call_naming_no_usable_call_id_keeps_nothing() {
    let (session, owner, _) = granted(Behaviour::default()).await;
    let mut harness = Harness::attach(session);
    harness
        .send(json!({ "jsonrpc": "2.0", "id": 0, "method": "tools/call",
                      "params": { "name": "echo", "arguments": { "rows": 1 } } }))
        .await;
    harness.next().await.unwrap();
    let unusable = [
        json!(7),
        json!(""),
        json!("   "),
        json!(null),
        json!("t".repeat(MAX_IDENTIFIER_BYTES + 1)),
    ];
    for (id, unusable) in unusable.into_iter().enumerate() {
        harness
            .send(call(json!(id + 1), "echo", json!({ "rows": 1 }), unusable))
            .await;
        harness.next().await.unwrap();
    }
    assert_eq!(owner.forwarded().results_len(), 0);
    harness
        .send(call(
            json!(9),
            "echo",
            json!({ "rows": 1 }),
            json!("t".repeat(MAX_IDENTIFIER_BYTES)),
        ))
        .await;
    harness.next().await.unwrap();
    assert_eq!(
        owner
            .forwarded()
            .take(&tool_call(&"t".repeat(MAX_IDENTIFIER_BYTES)), "fixture"),
        Some(structured(r#"{"rows":1}"#))
    );
}

#[tokio::test]
async fn s6_a_call_cancelled_before_its_answer_keeps_nothing() {
    let (session, owner, launcher) = granted(silent("tools/call")).await;
    let server = launcher.server(0);
    let mut harness = Harness::attach(session);
    harness
        .send(call(
            json!("a"),
            "echo",
            json!({}),
            json!("toolu_cancelled"),
        ))
        .await;
    server.arrived("tools/call", 1).await;
    let upstream = server.with_method("tools/call")[0]["id"].clone();
    harness
        .send(json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": "a" } }))
        .await;
    server.arrived("notifications/cancelled", 1).await;
    server.send(json!({ "jsonrpc": "2.0", "id": upstream,
                        "result": { "content": [], "structuredContent": { "late": true } } }));
    harness
        .send(json!({ "jsonrpc": "2.0", "id": "a", "method": "ping" }))
        .await;
    assert_eq!(harness.next().await.unwrap()["id"], "a");
    assert_eq!(owner.forwarded().results_len(), 0);
}

#[tokio::test]
async fn s1_an_is_error_result_is_kept_like_any_result() {
    let (session, owner, launcher) = granted(silent("tools/call")).await;
    let server = launcher.server(0);
    let mut harness = Harness::attach(session);
    harness
        .send(call(json!(1), "echo", json!({}), json!("toolu_error")))
        .await;
    server.arrived("tools/call", 1).await;
    let upstream = server.with_method("tools/call")[0]["id"].clone();
    server.send(json!({ "jsonrpc": "2.0", "id": upstream, "result": {
        "isError": true, "content": [], "structuredContent": { "reason": "busy" } } }));
    assert_eq!(harness.next().await.unwrap()["result"]["isError"], true);
    assert_eq!(
        owner.forwarded().take(&tool_call("toolu_error"), "fixture"),
        Some(structured(r#"{"reason":"busy"}"#))
    );
}

/// A stand-in's output whose flush waits while `held` is set: the stand-in is
/// kept inside one write while the test lines up what it finds next.
struct GatedFlush {
    output: WriteHalf<DuplexStream>,
    held: Arc<AtomicBool>,
    waiting: Arc<Mutex<Option<Waker>>>,
}
impl AsyncWrite for GatedFlush {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.output).poll_write(context, bytes)
    }
    fn poll_flush(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        if self.held.load(Ordering::SeqCst) {
            *self.waiting.lock().unwrap() = Some(context.waker().clone());
            return Poll::Pending;
        }
        Poll::Ready(Ok(()))
    }
    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.output).poll_shutdown(context)
    }
}

#[tokio::test]
async fn s6_a_call_finished_but_cancelled_before_its_answer_was_given_keeps_nothing() {
    let (session, owner, launcher) = granted(silent("tools/call")).await;
    let server = launcher.server(0);
    let held = Arc::new(AtomicBool::new(false));
    let waiting = Arc::new(Mutex::new(None::<Waker>));
    let (harness, served) = tokio::io::duplex(64 * 1024);
    let (input, output) = tokio::io::split(served);
    tokio::spawn(session.serve(
        input,
        GatedFlush {
            output,
            held: held.clone(),
            waiting: waiting.clone(),
        },
    ));
    let (read, write) = tokio::io::split(harness);
    let mut harness = Harness {
        lines: BufReader::new(read).lines(),
        write,
    };
    let (mut given, mut withheld) = (0, 0);
    for run in 0..32 {
        let id = format!("a{run}");
        let call_id = format!("toolu_{run}");
        harness
            .send(call(json!(id), "echo", json!({}), json!(call_id)))
            .await;
        server.arrived("tools/call", run + 1).await;
        let upstream = server.with_method("tools/call")[run]["id"].clone();
        held.store(true, Ordering::SeqCst);
        harness
            .send(json!({ "jsonrpc": "2.0", "id": format!("p{run}"), "method": "ping" }))
            .await;
        assert_eq!(harness.next().await.unwrap()["id"], format!("p{run}"));
        server.send(json!({ "jsonrpc": "2.0", "id": upstream,
                            "result": { "content": [], "structuredContent": { "run": run } } }));
        harness
            .send(
                json!({ "jsonrpc": "2.0", "method": "notifications/cancelled",
                          "params": { "requestId": id } }),
            )
            .await;
        for _ in 0..64 {
            tokio::task::yield_now().await;
        }
        held.store(false, Ordering::SeqCst);
        if let Some(waker) = waiting.lock().unwrap().take() {
            waker.wake();
        }
        let mut answered = false;
        harness
            .send(json!({ "jsonrpc": "2.0", "id": format!("z{run}"), "method": "ping" }))
            .await;
        loop {
            let frame = harness.next().await.unwrap();
            if frame["id"] == json!(id) {
                answered = true;
            } else if frame["id"] == format!("z{run}") {
                break;
            }
        }
        let kept = owner.forwarded().take(&tool_call(&call_id), "fixture");
        assert_eq!(kept.is_some(), answered, "run {run}");
        if answered {
            given += 1;
        } else {
            withheld += 1;
        }
    }
    assert!(
        given > 0 && withheld > 0,
        "{given} given, {withheld} withheld"
    );
}

#[tokio::test]
async fn s7_a_refused_call_to_a_hidden_tool_keeps_nothing() {
    let behaviour = Behaviour {
        pages: vec![vec![
            json!({ "name": "echo", "_meta": { "ui": { "resourceUri": "ui://f/c", "visibility": ["app"] } } }),
        ]],
        ..Behaviour::default()
    };
    let (session, owner, launcher) = granted(behaviour).await;
    let mut harness = Harness::attach(session);
    harness
        .send(call(
            json!(1),
            "echo",
            json!({ "rows": 1 }),
            json!("toolu_hidden"),
        ))
        .await;
    assert_eq!(harness.next().await.unwrap()["error"]["code"], -32602);
    assert_eq!(launcher.server(0).with_method("tools/call").len(), 0);
    assert_eq!(owner.forwarded().results_len(), 0);
}

#[tokio::test]
async fn s8_an_answer_to_any_other_method_keeps_nothing() {
    let (session, owner, launcher) = granted(silent("ping")).await;
    let server = launcher.server(0);
    let mut harness = Harness::attach(session);
    harness
        .send(json!({ "jsonrpc": "2.0", "id": 1, "method": "ping",
                      "params": { "_meta": { "claudecode/toolUseId": "toolu_ping" } } }))
        .await;
    server.arrived("ping", 1).await;
    let upstream = server.with_method("ping")[0]["id"].clone();
    server.send(json!({ "jsonrpc": "2.0", "id": upstream,
                        "result": { "structuredContent": { "rows": 1 } } }));
    assert_eq!(harness.next().await.unwrap()["id"], 1);
    assert_eq!(owner.forwarded().results_len(), 0);
}

#[tokio::test]
async fn s11_a_grant_keeps_only_its_own_stand_ins_results() {
    let (session, owner, _) = granted(Behaviour::default()).await;
    let other = McpOwner::new(conversation());
    let (servers, _, _) = servers(Behaviour::default());
    let others = servers.open("fixture", other.clone()).await.unwrap();
    others.list_tools().await.unwrap();
    let mut harness = Harness::attach(session);
    harness
        .send(call(
            json!(1),
            "echo",
            json!({ "rows": 1 }),
            json!("toolu_mine"),
        ))
        .await;
    harness.next().await.unwrap();
    assert_eq!(other.forwarded().results_len(), 0);
    assert_eq!(owner.clone().forwarded().results_len(), 1);
    assert_eq!(
        owner.forwarded().take(&tool_call("toolu_mine"), "fixture"),
        Some(structured(r#"{"rows":1}"#))
    );
}

fn kept_arguments(owner: &McpOwner, call: &str) -> Option<String> {
    owner
        .forwarded()
        .take_arguments(&tool_call(call), "fixture")
        .map(|arguments| arguments.as_str().to_owned())
}

#[tokio::test]
async fn a1_arguments_are_kept_under_the_call_id_when_the_call_is_accepted() {
    let (session, owner, launcher) = granted(silent("tools/call")).await;
    let server = launcher.server(0);
    let mut harness = Harness::attach(session);
    harness
        .send(call(
            json!(1),
            "echo",
            json!({ "city": "Oslo" }),
            json!("toolu_args"),
        ))
        .await;
    server.arrived("tools/call", 1).await;
    assert_eq!(owner.forwarded().results_len(), 0);
    assert_eq!(owner.forwarded().arguments_len(), 1);
    let upstream = server.with_method("tools/call")[0]["id"].clone();
    harness
        .send(json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": 1 } }))
        .await;
    server.arrived("notifications/cancelled", 1).await;
    server.send(json!({ "jsonrpc": "2.0", "id": upstream, "result": {
        "content": [], "structuredContent": { "late": true } } }));
    harness
        .send(json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }))
        .await;
    assert_eq!(harness.next().await.unwrap()["id"], 1);
    assert_eq!(owner.forwarded().results_len(), 0);
    assert_eq!(
        kept_arguments(&owner, "toolu_args").as_deref(),
        Some(r#"{"city":"Oslo"}"#)
    );
}

#[tokio::test]
async fn a2_absent_or_null_arguments_are_kept_as_an_empty_object() {
    let (session, owner, _) = granted(Behaviour::default()).await;
    let mut harness = Harness::attach(session);
    harness
        .send(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                      "params": { "name": "echo", "_meta": { "claudecode/toolUseId": "toolu_absent" } } }))
        .await;
    harness
        .send(call(json!(2), "echo", Value::Null, json!("toolu_null")))
        .await;
    harness.next().await.unwrap();
    harness.next().await.unwrap();
    assert_eq!(
        kept_arguments(&owner, "toolu_absent").as_deref(),
        Some("{}")
    );
    assert_eq!(kept_arguments(&owner, "toolu_null").as_deref(), Some("{}"));
}

#[tokio::test]
async fn an_error_answer_keeps_the_call_arguments() {
    let (session, owner, _) = granted(Behaviour::default()).await;
    let mut harness = Harness::attach(session);
    harness
        .send(call(
            json!(1),
            "nope",
            json!({ "city": "Oslo" }),
            json!("toolu_error"),
        ))
        .await;
    let answer = harness.next().await.unwrap();
    assert_eq!(answer["error"]["code"], -32602);
    assert_eq!(owner.forwarded().results_len(), 0);
    assert_eq!(
        kept_arguments(&owner, "toolu_error").as_deref(),
        Some(r#"{"city":"Oslo"}"#)
    );
}

#[tokio::test]
async fn a3_arguments_that_are_not_an_object_are_not_kept() {
    let (session, owner, _) = granted(Behaviour::default()).await;
    let mut harness = Harness::attach(session);
    for (id, arguments) in [json!([1]), json!(3), json!("text"), json!(true)]
        .into_iter()
        .enumerate()
    {
        harness
            .send(call(
                json!(id + 1),
                "echo",
                arguments,
                json!(format!("toolu_{id}")),
            ))
            .await;
        harness.next().await.unwrap();
    }
    assert_eq!(owner.forwarded().arguments_len(), 0);
}

#[tokio::test]
async fn a4_arguments_past_the_bound_are_not_kept_and_arguments_at_it_are() {
    let (session, owner, _) = granted(Behaviour::default()).await;
    let mut harness = Harness::attach(session);
    let past = "x".repeat(MAX_MCP_ARGUMENTS_BYTES - 7);
    harness
        .send(call(
            json!(1),
            "echo",
            json!({ "a": past }),
            json!("toolu_past"),
        ))
        .await;
    harness.next().await.unwrap();
    assert_eq!(owner.forwarded().arguments_len(), 0);
    let fits = "x".repeat(MAX_MCP_ARGUMENTS_BYTES - 8);
    let encoded = json!({ "a": fits }).to_string();
    assert_eq!(encoded.len(), MAX_MCP_ARGUMENTS_BYTES);
    harness
        .send(call(
            json!(2),
            "echo",
            json!({ "a": fits }),
            json!("toolu_fits"),
        ))
        .await;
    harness.next().await.unwrap();
    assert_eq!(
        kept_arguments(&owner, "toolu_fits").as_deref(),
        Some(encoded.as_str())
    );
    let _ = McpCallArguments::new(encoded).unwrap();
}

#[tokio::test]
async fn a5_a_call_naming_no_usable_call_id_keeps_no_arguments() {
    let (session, owner, _) = granted(Behaviour::default()).await;
    let mut harness = Harness::attach(session);
    harness
        .send(json!({ "jsonrpc": "2.0", "id": 0, "method": "tools/call",
                      "params": { "name": "echo", "arguments": { "city": "Oslo" } } }))
        .await;
    harness.next().await.unwrap();
    assert_eq!(owner.forwarded().arguments_len(), 0);
}

#[tokio::test]
async fn a6_a_refused_call_to_a_hidden_tool_keeps_no_arguments() {
    let behaviour = Behaviour {
        pages: vec![vec![
            json!({ "name": "echo", "_meta": { "ui": { "resourceUri": "ui://f/c", "visibility": ["app"] } } }),
        ]],
        ..Behaviour::default()
    };
    let (session, owner, launcher) = granted(behaviour).await;
    let mut harness = Harness::attach(session);
    harness
        .send(call(
            json!(1),
            "echo",
            json!({ "city": "Oslo" }),
            json!("toolu_hidden"),
        ))
        .await;
    assert_eq!(harness.next().await.unwrap()["error"]["code"], -32602);
    assert_eq!(launcher.server(0).with_method("tools/call").len(), 0);
    assert_eq!(owner.forwarded().arguments_len(), 0);
    assert_eq!(owner.forwarded().results_len(), 0);
}

#[tokio::test]
async fn a9_a_grant_keeps_only_its_own_stand_ins_arguments() {
    let (session, owner, _) = granted(Behaviour::default()).await;
    let other = McpOwner::new(conversation());
    let (servers, _, _) = servers(Behaviour::default());
    let others = servers.open("fixture", other.clone()).await.unwrap();
    others.list_tools().await.unwrap();
    let mut harness = Harness::attach(session);
    harness
        .send(call(
            json!(1),
            "echo",
            json!({ "city": "Oslo" }),
            json!("toolu_mine"),
        ))
        .await;
    harness.next().await.unwrap();
    assert_eq!(other.forwarded().arguments_len(), 0);
    assert_eq!(
        kept_arguments(&owner, "toolu_mine").as_deref(),
        Some(r#"{"city":"Oslo"}"#)
    );
}

#[tokio::test]
async fn stand_in_classifies_mcp_tool_outcomes_across_success_errors_exit_codes_and_transport() {
    use nessa_agent_domain::agent_execution::tools::ToolOutcomeClass;

    let behaviour = Behaviour {
        pages: vec![vec![
            json!({ "name": "echo" }),
            json!({ "name": "secret_ui", "_meta": { "ui": { "resourceUri": "ui://f/c", "visibility": ["app"] } } }),
        ]],
        ..silent("tools/call")
    };
    let (session, owner, launcher) = granted(behaviour).await;
    let server = launcher.server(0);
    let mut harness = Harness::attach(session);

    harness
        .send(call(
            json!(1),
            "secret_ui",
            json!({}),
            json!("toolu_hidden"),
        ))
        .await;
    assert_eq!(harness.next().await.unwrap()["error"]["code"], -32602);
    assert_eq!(
        owner
            .forwarded()
            .take_outcome(&tool_call("toolu_hidden"), "fixture", "secret_ui"),
        Some(ToolOutcomeClass::DeniedByPolicy)
    );

    harness
        .send(call(json!(2), "echo", json!({}), json!("toolu_ok")))
        .await;
    server.arrived("tools/call", 1).await;
    let id_ok = server.with_method("tools/call")[0]["id"].clone();
    server.send(json!({ "jsonrpc": "2.0", "id": id_ok, "result": { "content": [] } }));
    harness.next().await.unwrap();
    assert_eq!(
        owner
            .forwarded()
            .take_outcome(&tool_call("toolu_ok"), "fixture", "echo"),
        Some(ToolOutcomeClass::Ok)
    );

    harness
        .send(call(json!(3), "echo", json!({}), json!("toolu_is_err")))
        .await;
    server.arrived("tools/call", 2).await;
    let id_err = server.with_method("tools/call")[1]["id"].clone();
    server.send(
        json!({ "jsonrpc": "2.0", "id": id_err, "result": { "isError": true, "content": [] } }),
    );
    harness.next().await.unwrap();
    assert_eq!(
        owner
            .forwarded()
            .take_outcome(&tool_call("toolu_is_err"), "fixture", "echo"),
        Some(ToolOutcomeClass::ProviderToolError)
    );

    harness
        .send(call(json!(4), "echo", json!({}), json!("toolu_exit")))
        .await;
    server.arrived("tools/call", 3).await;
    let id_exit = server.with_method("tools/call")[2]["id"].clone();
    server.send(json!({
        "jsonrpc": "2.0",
        "id": id_exit,
        "result": { "content": [], "structuredContent": { "exitCode": 2 } }
    }));
    harness.next().await.unwrap();
    assert_eq!(
        owner
            .forwarded()
            .take_outcome(&tool_call("toolu_exit"), "fixture", "echo"),
        Some(ToolOutcomeClass::NonZeroExit { code: 2 })
    );

    harness
        .send(call(json!(5), "echo", json!({}), json!("toolu_timeout")))
        .await;
    server.arrived("tools/call", 4).await;
    let id_timeout = server.with_method("tools/call")[3]["id"].clone();
    server.send(json!({
        "jsonrpc": "2.0",
        "id": id_timeout,
        "result": { "content": [], "structuredContent": { "timedOut": true } }
    }));
    harness.next().await.unwrap();
    assert_eq!(
        owner
            .forwarded()
            .take_outcome(&tool_call("toolu_timeout"), "fixture", "echo"),
        Some(ToolOutcomeClass::TimedOut)
    );

    harness
        .send(json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": { "name": "echo", "arguments": {} }
        }))
        .await;
    server.arrived("tools/call", 5).await;
    server.exit();
    if let Some(broken) = harness.next().await {
        assert_eq!(broken["error"]["code"], -32603);
    }
    assert_eq!(
        owner
            .forwarded()
            .take_outcome(&tool_call("codex-call-1"), "fixture", "echo"),
        Some(ToolOutcomeClass::McpTransportFailure)
    );
}
