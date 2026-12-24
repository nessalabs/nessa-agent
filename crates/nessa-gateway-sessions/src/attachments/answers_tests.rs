use nessa_attachments::application::TicketSecret;
use nessa_attachments::test_support::{attachment, digest_of};

use super::*;

#[test]
fn spec_sessarea_068_a_stored_answer_carries_no_ticket_and_a_ticket_carries_no_reference() {
    let stored = begun(
        "begin-1".into(),
        BeginOutcome::Stored(attachment(b"kept", "image/jpeg")),
    );
    assert_eq!(stored.state, "stored");
    assert_eq!(
        (stored.ticket, stored.expires_at_ms),
        (None, None),
        "a stored file needs no upload"
    );
    assert_eq!(stored.digest, Some(digest_of(b"kept").to_string()));
    assert_eq!(stored.mime_type.as_deref(), Some("image/jpeg"));
    assert_eq!(stored.size, Some(4));

    let required = begun(
        "begin-1".into(),
        BeginOutcome::UploadRequired {
            ticket: TicketSecret::from_bytes([0xab; 32]),
            expires_at_ms: 9,
        },
    );
    assert_eq!(required.state, "upload_required");
    assert_eq!(required.ticket, Some("ab".repeat(32)));
    assert_eq!(required.expires_at_ms, Some(9));
    assert_eq!(
        (required.digest, required.mime_type, required.size),
        (None, None, None),
        "nothing is stored yet, so there is nothing to refer to"
    );
    assert_eq!(required.request_id, "begin-1");
}

#[test]
fn spec_sessarea_068_each_reason_not_to_begin_has_its_code() {
    for (error, code, applied) in [
        (
            BeginError::InvalidRequest,
            Code::InvalidRequest,
            Applied::No,
        ),
        (
            BeginError::ConversationNotFound,
            Code::ConversationNotFound,
            Applied::No,
        ),
        (
            BeginError::ConversationDeleted,
            Code::ConversationDeleted,
            Applied::No,
        ),
        (
            BeginError::ImagesUnsupported,
            Code::ImageInputUnsupported,
            Applied::No,
        ),
        (BeginError::Capacity, Code::AttachmentCapacity, Applied::No),
        (
            BeginError::Storage,
            Code::AttachmentStorageUnavailable,
            Applied::No,
        ),
        (BeginError::Audit, Code::AuditUnavailable, Applied::Unknown),
        (
            BeginError::Unavailable,
            Code::TemporarilyUnavailable,
            Applied::No,
        ),
    ] {
        assert_eq!(not_begun(error), (code, applied));
    }
}

#[test]
fn spec_sessarea_069_a_refused_piece_kept_nothing_unless_its_record_is_missing() {
    let rejected = |reason, evidence| {
        not_written(PieceError::Upload(UploadError::Rejected {
            reason,
            evidence,
        }))
    };
    for (reason, code) in [
        (UploadRejection::SizeMismatch, Code::UploadFailed),
        (UploadRejection::DigestMismatch, Code::UploadFailed),
        (UploadRejection::UploadInterrupted, Code::UploadFailed),
        (UploadRejection::UploadTimeout, Code::UploadFailed),
        (
            UploadRejection::ImageInputUnsupported,
            Code::ImageInputUnsupported,
        ),
        (UploadRejection::UnsupportedImage, Code::UnsupportedImage),
        (UploadRejection::ImageTooLarge, Code::ImageTooLarge),
        (
            UploadRejection::NormalizationFailed,
            Code::AttachmentStorageUnavailable,
        ),
    ] {
        assert_eq!(
            rejected(reason, AuditDelivery::Recorded),
            (code, Applied::No)
        );
        let unrecorded = rejected(reason, AuditDelivery::Unavailable);
        assert_eq!(unrecorded, (code, Applied::Unknown));
    }
    let storage = rejected(UploadRejection::StorageUnavailable, AuditDelivery::Recorded);
    let unknown = Applied::Unknown;
    assert_eq!(storage, (Code::AttachmentStorageUnavailable, unknown));
    let unresolved = rejected(UploadRejection::Unresolved, AuditDelivery::Recorded);
    assert_eq!(unresolved, (Code::UploadFailed, unknown));
    let expired =
        |evidence| not_written(PieceError::Upload(UploadError::TicketExpired { evidence }));
    let invalid = Code::UploadTicketInvalid;
    assert_eq!(expired(AuditDelivery::Recorded), (invalid, Applied::No));
    assert_eq!(expired(AuditDelivery::Unavailable), (invalid, unknown));
    for (error, told) in [
        (
            PieceError::TicketInvalid,
            (Code::UploadTicketInvalid, Applied::No),
        ),
        (
            PieceError::Upload(UploadError::TicketInvalid),
            (Code::UploadTicketInvalid, unknown),
        ),
        (PieceError::OutOfOrder, (Code::UploadFailed, unknown)),
        (PieceError::Busy, (Code::TemporarilyUnavailable, unknown)),
        (
            PieceError::Upload(UploadError::Busy),
            (Code::TemporarilyUnavailable, unknown),
        ),
        (
            PieceError::Upload(UploadError::AuditUnavailable),
            (Code::AuditUnavailable, unknown),
        ),
        (
            PieceError::Upload(UploadError::NotKept),
            (Code::UploadFailed, unknown),
        ),
    ] {
        assert_eq!(not_written(error), told);
    }
}
