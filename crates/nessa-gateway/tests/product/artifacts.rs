use super::{named_file, names_no_chat};
use nessa_protocol::product::generated::ArtifactReadParams;
use nessa_protocol::protocol::RequestFrame;
use serde_json::{json, Value};

fn frame(params: Value) -> RequestFrame {
    serde_json::from_value(json!({
        "type": "req",
        "id": "one",
        "method": "artifact.read",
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

#[test]
fn a_file_is_named_by_its_digest_type_and_size_together() {
    let asked = |digest: &str, mime_type: &str, size: u64| {
        named_file(
            &serde_json::from_value::<ArtifactReadParams>(json!({
                "artifactId": "0123456789abcdef0123456789abcdef",
                "digest": digest,
                "mimeType": mime_type,
                "size": size,
                "offset": 0,
                "maxBytes": 1024,
            }))
            .unwrap(),
        )
    };
    let digest = format!("sha256:{}", "a".repeat(64));
    assert!(asked(&digest, "text/markdown", 4).is_some());
    assert!(asked("sha256:short", "text/markdown", 4).is_none());
    assert!(asked(&digest, "not a type", 4).is_none());
}
