use super::*;
use crate::conversation::application::MAX_APP_ARTIFACT_BYTES;
use crate::conversation::domain::Conversation;
use nessa_protocol::protocol::MAX_PAYLOAD_BYTES;

#[test]
fn spec_plugin_010_a_retried_save_names_the_same_chat() {
    let first = save_chat("org", "app:person:notes", "r-1").unwrap();
    assert_eq!(save_chat("org", "app:person:notes", "r-1").unwrap(), first);
    assert_ne!(save_chat("org", "app:person:notes", "r-2").unwrap(), first);
    assert_ne!(save_chat("org", "app:person:other", "r-1").unwrap(), first);
    assert_ne!(
        save_chat("other", "app:person:notes", "r-1").unwrap(),
        first
    );
}

#[test]
fn spec_plugin_010_the_longest_request_still_creates_its_chat() {
    let longest = "r".repeat(Conversation::MAX_CREATOR_CONTEXT_BYTES);
    let chat = save_chat("org", "app:person:notes", &longest).unwrap();
    assert!(chat_action(&chat).len() <= Conversation::MAX_CREATOR_CONTEXT_BYTES);
    assert!(longest.len() <= Conversation::MAX_CREATOR_CONTEXT_BYTES);
}

#[test]
fn spec_plugin_010_the_largest_save_fits_one_frame_however_it_is_escaped() {
    let quotes = |bytes: usize| "\"".repeat(bytes);
    let params = ArtifactSaveParams {
        project_id: "ch_aaaaaaaaaa".into(),
        request_id: quotes(Conversation::MAX_CREATOR_CONTEXT_BYTES),
        name: quotes(255),
        media_type: "text/markdown".into(),
        content: "\u{1}".repeat(MAX_APP_ARTIFACT_BYTES),
    };
    let frame = RequestFrame::new(&quotes(256), "artifact.save", &params).unwrap();
    let sent = serde_json::to_string(&frame).unwrap();
    assert!(sent.len() <= MAX_PAYLOAD_BYTES as usize, "{}", sent.len());
    let over = AppArtifactSave {
        app: nessa_types::app_identity::ExtensionAppId::new("notes").unwrap(),
        person: nessa_auth::domain::PrincipalId::new("person").unwrap(),
        name: "Cells.md".into(),
        media_type: "text/markdown".into(),
        content: vec![b'a'; MAX_APP_ARTIFACT_BYTES + 1],
    };
    assert!(over.checked().is_err());
    let at = AppArtifactSave {
        content: vec![b'a'; MAX_APP_ARTIFACT_BYTES],
        ..over
    };
    assert!(at.checked().is_ok());
}
