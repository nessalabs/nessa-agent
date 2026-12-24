use super::names_no_chat;
use nessa_protocol::protocol::RequestFrame;
use serde_json::{json, Value};

fn frame(params: Value) -> RequestFrame {
    serde_json::from_value(json!({
        "type": "req",
        "id": "one",
        "method": "artifact.follow",
        "params": params,
    }))
    .unwrap()
}

#[test]
fn a_request_goes_to_the_artifact_only_when_it_names_no_chat() {
    let artifact = "0123456789abcdef0123456789abcdef";
    assert!(names_no_chat(&frame(json!({ "artifactId": artifact }))));
    assert!(!names_no_chat(&frame(json!({
        "artifactId": artifact,
        "conversationId": "00000000-0000-4000-8000-000000000001",
    }))));
    assert!(!names_no_chat(&frame(json!({
        "artifactId": artifact,
        "conversationId": null,
    }))));
}
