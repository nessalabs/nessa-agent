use nessa_attachments::application::{
    AuditDelivery, BeginError, BeginOutcome, UploadError, UploadRejection,
};
use nessa_attachments::entrypoint::socket::{PieceError, PieceOutcome};
use nessa_contract_sessions::shapes::{AttachmentBeginResult, AttachmentWriteResult};
use nessa_product_values::shapes::ConversationErrorCode as Code;
use nessa_product_values::Applied;

pub(super) fn begun(request_id: String, outcome: BeginOutcome) -> AttachmentBeginResult {
    match outcome {
        BeginOutcome::Stored(stored) => AttachmentBeginResult {
            request_id,
            state: "stored".into(),
            ticket: None,
            expires_at_ms: None,
            digest: Some(stored.digest().to_string()),
            mime_type: Some(stored.media_type().as_str().to_owned()),
            size: Some(stored.size()),
        },
        BeginOutcome::UploadRequired {
            ticket,
            expires_at_ms,
        } => AttachmentBeginResult {
            request_id,
            state: "upload_required".into(),
            ticket: Some(ticket.expose()),
            expires_at_ms: Some(expires_at_ms),
            digest: None,
            mime_type: None,
            size: None,
        },
    }
}

pub(super) fn not_begun(error: BeginError) -> (Code, Applied) {
    match error {
        BeginError::InvalidRequest => (Code::InvalidRequest, Applied::No),
        BeginError::ConversationNotFound => (Code::ConversationNotFound, Applied::No),
        BeginError::ConversationDeleted => (Code::ConversationDeleted, Applied::No),
        BeginError::ImagesUnsupported => (Code::ImageInputUnsupported, Applied::No),
        BeginError::Capacity => (Code::AttachmentCapacity, Applied::No),
        BeginError::Storage => (Code::AttachmentStorageUnavailable, Applied::No),
        BeginError::Audit => (Code::AuditUnavailable, Applied::Unknown),
        BeginError::Unavailable => (Code::TemporarilyUnavailable, Applied::No),
    }
}

pub(super) fn written(up_to: u64, outcome: PieceOutcome) -> AttachmentWriteResult {
    match outcome {
        PieceOutcome::Taken { received } => AttachmentWriteResult {
            received,
            digest: None,
            mime_type: None,
            size: None,
        },
        PieceOutcome::Stored(stored) => AttachmentWriteResult {
            received: up_to,
            digest: Some(stored.digest().to_string()),
            mime_type: Some(stored.media_type().as_str().to_owned()),
            size: Some(stored.size()),
        },
    }
}

pub(super) fn not_written(error: PieceError) -> (Code, Applied) {
    match error {
        PieceError::TicketInvalid => (Code::UploadTicketInvalid, Applied::No),
        PieceError::OutOfOrder => (Code::UploadFailed, Applied::Unknown),
        PieceError::Busy | PieceError::Upload(UploadError::Busy) => {
            (Code::TemporarilyUnavailable, Applied::Unknown)
        }
        PieceError::Upload(UploadError::TicketInvalid) => {
            (Code::UploadTicketInvalid, Applied::Unknown)
        }
        PieceError::Upload(UploadError::TicketExpired { evidence }) => {
            (Code::UploadTicketInvalid, recorded(evidence))
        }
        PieceError::Upload(UploadError::AuditUnavailable) => {
            (Code::AuditUnavailable, Applied::Unknown)
        }
        PieceError::Upload(UploadError::NotKept) => (Code::UploadFailed, Applied::Unknown),
        PieceError::Upload(UploadError::Rejected { reason, evidence }) => match reason {
            UploadRejection::SizeMismatch
            | UploadRejection::DigestMismatch
            | UploadRejection::UploadInterrupted
            | UploadRejection::UploadTimeout => (Code::UploadFailed, recorded(evidence)),
            UploadRejection::Unresolved => (Code::UploadFailed, Applied::Unknown),
            UploadRejection::ImageInputUnsupported => {
                (Code::ImageInputUnsupported, recorded(evidence))
            }
            UploadRejection::UnsupportedImage => (Code::UnsupportedImage, recorded(evidence)),
            UploadRejection::ImageTooLarge => (Code::ImageTooLarge, recorded(evidence)),
            UploadRejection::StorageUnavailable => {
                (Code::AttachmentStorageUnavailable, Applied::Unknown)
            }
            UploadRejection::NormalizationFailed => {
                (Code::AttachmentStorageUnavailable, recorded(evidence))
            }
        },
    }
}

fn recorded(evidence: AuditDelivery) -> Applied {
    match evidence {
        AuditDelivery::Recorded => Applied::No,
        AuditDelivery::Unavailable => Applied::Unknown,
    }
}

#[cfg(test)]
#[path = "answers_tests.rs"]
mod tests;
