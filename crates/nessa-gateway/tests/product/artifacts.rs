use super::{library_code, name, named_file, names_no_chat};
use crate::conversation::application::{ConversationError, LibraryRefusal};
use nessa_protocol::product::generated::{ArtifactReadParams, LibraryErrorCode};
use nessa_protocol::protocol::RequestFrame;
use serde_json::{json, Value};

fn frame(params: Value) -> RequestFrame {
    serde_json::from_value(json!({
        "type": "req",
        "id": "one",
        "method": "artifact.get",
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
fn a_refused_change_says_which_part_was_missing_and_never_what_failed_inside() {
    for (error, code) in [
        (
            ConversationError::ArtifactNotFound,
            LibraryErrorCode::ArtifactNotFound,
        ),
        (
            ConversationError::NotFound,
            LibraryErrorCode::ConversationNotFound,
        ),
        (
            ConversationError::Deleted,
            LibraryErrorCode::ConversationNotFound,
        ),
        (ConversationError::OutputsFull, LibraryErrorCode::LinksFull),
        (
            ConversationError::IdempotencyConflict,
            LibraryErrorCode::RequestConflict,
        ),
        (
            ConversationError::Audit,
            LibraryErrorCode::LibraryAuditUnavailable,
        ),
        (
            ConversationError::InvalidInput,
            LibraryErrorCode::InvalidRequest,
        ),
        (
            ConversationError::Metadata,
            LibraryErrorCode::LibraryStorageUnavailable,
        ),
        (
            ConversationError::ChannelNotFound,
            LibraryErrorCode::ProjectNotFound,
        ),
        (
            ConversationError::StaleVersion,
            LibraryErrorCode::StaleChange,
        ),
        (
            ConversationError::Library(LibraryRefusal::FolderNotFound),
            LibraryErrorCode::FolderNotFound,
        ),
        (
            ConversationError::Library(LibraryRefusal::FolderLoop),
            LibraryErrorCode::FolderCycle,
        ),
        (
            ConversationError::Library(LibraryRefusal::Full),
            LibraryErrorCode::LibraryLimitReached,
        ),
        (
            ConversationError::Quota,
            LibraryErrorCode::ArtifactStorageFull,
        ),
        (
            ConversationError::Library(LibraryRefusal::OtherOwner),
            LibraryErrorCode::DifferentOwner,
        ),
        (
            ConversationError::Library(LibraryRefusal::KindChanged),
            LibraryErrorCode::TypeChanged,
        ),
    ] {
        assert_eq!(library_code(&error), code, "{error:?}");
    }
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

#[test]
fn a_name_is_one_file_name() {
    assert!(name("Trips".to_owned()).is_ok());
    for refused in ["", "a/b", "a\nb"] {
        assert!(name(refused.to_owned()).is_err(), "{refused:?}");
    }
}
