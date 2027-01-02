//! A gated owner's session asks its gate before each request but a ping,
//! from its stand-in and from the host alike, and answers a refusal without
//! sending anything.
use super::fixture::Behaviour;
use super::{conversation, servers, Harness};
use crate::{CallGate, McpOwner};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

#[derive(Default)]
struct Switch {
    refuse: AtomicBool,
    asked: AtomicUsize,
}

#[async_trait::async_trait]
impl CallGate for Switch {
    async fn admit(&self, _method: &str) -> Result<(), String> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        if self.refuse.load(Ordering::SeqCst) {
            Err("connector_use_denied".into())
        } else {
            Ok(())
        }
    }
}

fn request(id: u64, method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

#[tokio::test]
async fn spec_conn_008_call_gate() {
    let (servers, launcher, _) = servers(Behaviour::default());
    let gate = Arc::new(Switch::default());
    let owner = McpOwner::new(conversation()).gated(gate.clone());
    let session = servers.open("fixture", owner).await.unwrap();
    let mut harness = Harness::attach(session);
    harness.send(request(1, "tools/list", json!({}))).await;
    let listed = harness.next().await.unwrap();
    assert_eq!(listed["id"], json!(1));
    assert!(listed.get("result").is_some(), "{listed}");
    let asked_by_list = gate.asked.load(Ordering::SeqCst);
    assert!(asked_by_list >= 1, "a listing asks the gate too");

    harness
        .send(request(
            2,
            "tools/call",
            json!({ "name": "echo", "arguments": { "a": 1 } }),
        ))
        .await;
    let allowed = harness.next().await.unwrap();
    assert_eq!(allowed["id"], json!(2));
    assert!(allowed.get("result").is_some(), "{allowed}");
    assert_eq!(launcher.server(0).with_method("tools/call").len(), 1);

    gate.refuse.store(true, Ordering::SeqCst);
    harness
        .send(request(
            3,
            "tools/call",
            json!({ "name": "echo", "arguments": { "a": 2 } }),
        ))
        .await;
    let refused = harness.next().await.unwrap();
    assert_eq!(
        (refused["id"].clone(), refused["error"]["code"].clone()),
        (json!(3), json!(-32001))
    );
    assert_eq!(refused["error"]["message"], json!("connector_use_denied"));
    assert_eq!(
        launcher.server(0).with_method("tools/call").len(),
        1,
        "nothing more was sent"
    );
    assert_eq!(gate.asked.load(Ordering::SeqCst), asked_by_list + 2);

    let app = servers
        .call_tool(
            &conversation(),
            "fixture",
            "echo",
            Some(json!({ "a": 3 })),
            std::time::Duration::from_secs(5),
        )
        .await;
    assert!(
        matches!(&app, Err(crate::McpError::Remote { code: -32001, .. })),
        "{app:?}"
    );
    assert_eq!(
        launcher.server(0).with_method("tools/call").len(),
        1,
        "an app call is refused too"
    );
}

struct Crashes;

#[async_trait::async_trait]
impl CallGate for Crashes {
    async fn admit(&self, method: &str) -> Result<(), String> {
        assert_ne!(method, "prompts/list");
        Ok(())
    }
}

#[tokio::test]
async fn a_forwarded_call_that_crashes_is_answered_with_an_error_and_its_id_is_free_again() {
    let (servers, _, _) = servers(Behaviour::default());
    let owner = McpOwner::new(conversation()).gated(Arc::new(Crashes));
    let session = servers.open("fixture", owner).await.unwrap();
    let mut harness = Harness::attach(session);
    harness.send(request(7, "prompts/list", json!({}))).await;
    let crashed = harness.next().await.unwrap();
    assert_eq!(
        (crashed["id"].clone(), crashed["error"]["code"].clone()),
        (json!(7), json!(-32603))
    );
    harness.send(request(7, "tools/list", json!({}))).await;
    let answered = harness.next().await.unwrap();
    assert!(answered["result"].is_object(), "{answered}");
}
