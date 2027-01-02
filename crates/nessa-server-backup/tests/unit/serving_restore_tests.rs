use super::{conversation_fields, write_install_marker};
use serde_json::json;

fn exported(app_namespace: Option<&str>) -> serde_json::Value {
    let mut value = json!({
        "organizationId": "org",
        "owner": {"kind": "person", "id": "alice"},
        "agent": "claude",
        "model": "test-model",
        "approvalMode": "ask",
        "creationRevision": 1,
        "changeRevision": 2,
    });
    if let Some(app_namespace) = app_namespace {
        value["appNamespace"] = json!(app_namespace);
    }
    value
}

#[test]
fn conversation_fields_keep_an_extension_app_namespace() {
    let fields = conversation_fields(&exported(Some("acme"))).expect("restorable");
    assert_eq!(fields.app_namespace, "acme");
}

#[test]
fn conversation_fields_default_a_legacy_row_to_nessa() {
    let fields = conversation_fields(&exported(None)).expect("restorable");
    assert_eq!(fields.app_namespace, "nessa");
}

#[test]
fn conversation_fields_skip_an_invalid_app_namespace() {
    assert!(conversation_fields(&exported(Some("Invalid Uppercase"))).is_none());
    assert!(conversation_fields(&json!({
        "organizationId": "org",
        "owner": {"kind": "person", "id": "alice"},
        "agent": "claude",
        "appNamespace": 7,
    }))
    .is_none());
}

#[test]
fn write_install_marker_propagates_missing_journal_error() {
    let root = tempfile::tempdir().unwrap();
    let conversations = root.path().join("conversations");
    let live = root.path().join("live");
    nessa_local_storage::create_directory(&conversations).unwrap();
    nessa_local_storage::create_directory(&live).unwrap();
    assert!(write_install_marker(&conversations, &live).is_ok());
    assert!(!conversations.join("restore-install.txt").exists());
    nessa_local_storage::create_directory(&live.join("journal.txt")).unwrap();
    assert!(
        write_install_marker(&conversations, &live).is_err(),
        "unreadable journal.txt must fail instead of returning Ok(())"
    );
    assert!(!conversations.join("restore-install.txt").exists());
}
