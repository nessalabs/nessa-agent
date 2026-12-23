use super::counted_mount;

const MOUNT: &str = "6f1d6c0e-8f8c-4a52-9b8e-1f6c3d2a4b5c";

#[test]
fn a_mount_is_counted_only_as_dispatch_accepts_it() {
    let conversation = "abcdefab-cdef-4abc-8def-abcdefabcdef";
    let params = serde_json::json!({
        "conversationId": conversation,
        "requestId": "r",
        "server": "s",
        "tool": "t",
        "app": { "executionId": "e", "toolId": "t", "instanceId": MOUNT },
        "argumentsJson": "{\"id\":2}"
    });
    let counted = counted_mount(&params).expect("schema-valid mount");
    assert_eq!(counted.conversation_id, conversation);
    assert_eq!(counted.execution_id, "e");
    assert_eq!(counted.tool_id, "t");
    assert_eq!(counted.instance_id, MOUNT);
    // A conversation id dispatch refuses is not charged to a mount.
    let mut wrong = params.clone();
    wrong["conversationId"] = serde_json::json!("not-a-uuid");
    assert!(counted_mount(&wrong).is_none());
    wrong["conversationId"] = serde_json::json!(conversation.to_uppercase());
    assert!(counted_mount(&wrong).is_none());
    assert!(counted_mount(&serde_json::json!({})).is_none());
}
