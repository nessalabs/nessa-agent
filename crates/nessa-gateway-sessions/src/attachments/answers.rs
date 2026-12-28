use nessa_attachments::application::{
    AuditDelivery, BeginError, BeginOutcome, UploadError, UploadRejection,
};
use nessa_attachments::entrypoint::socket::{PieceError, PieceOutcome};
use nessa_contract_sessions::shapes::{AttachmentsBeginUploadResult, AttachmentsWriteUploadResult};
use nessa_product_values::shapes::SessionErrorCode as Code;
use nessa_product_values::Applied;

pub(super) fn begun(request_id: String, outcome: BeginOutcome) -> AttachmentsBeginUploadResult {
    match outcome {
        BeginOutcome::Stored(stored) => AttachmentsBeginUploadResult {
            request_id,
            state: "stored".into(),
            ticket: None,
            expires_at_ms: None,
            digest: Some(stored.digest().to_string()),
            media_type: Some(stored.media_type().as_str().to_owned()),
            size: Some(stored.size()),
        },
        BeginOutcome::UploadRequired {
            ticket,
            expires_at_ms,
        } => AttachmentsBeginUploadResult {
            request_id,
            state: "upload_required".into(),
            ticket: Some(ticket.expose()),
            expires_at_ms: Some(expires_at_ms),
            digest: None,
            media_type: None,
            size: None,
        },
    }
}

pub(super) fn not_begun(error: BeginError) -> (Code, Applied) {
    match error {
        BeginError::InvalidRequest => (Code::InvalidRequest, Applied::No),
        BeginError::ConversationNotFound => (Code::SessionNotFound, Applied::No),
        BeginError::ConversationDeleted => (Code::SessionDeleted, Applied::No),
        BeginError::ImagesUnsupported => (Code::ImageInputUnsupported, Applied::No),
        BeginError::Capacity => (Code::AttachmentLimitReached, Applied::No),
        BeginError::Storage => (Code::Unavailable, Applied::No),
        BeginError::Audit => (Code::AuditUnavailable, Applied::Unknown),
        BeginError::Unavailable => (Code::Busy, Applied::No),
    }
}

pub(super) fn written(up_to: u64, outcome: PieceOutcome) -> AttachmentsWriteUploadResult {
    match outcome {
        PieceOutcome::Taken { received } => AttachmentsWriteUploadResult {
            received,
            digest: None,
            media_type: None,
            size: None,
        },
        PieceOutcome::Stored(stored) => AttachmentsWriteUploadResult {
            received: up_to,
            digest: Some(stored.digest().to_string()),
            media_type: Some(stored.media_type().as_str().to_owned()),
            size: Some(stored.size()),
        },
    }
}

pub(super) fn not_written(error: PieceError) -> (Code, Applied) {
    match error {
        PieceError::TicketInvalid => (Code::UploadTicketInvalid, Applied::No),
        PieceError::OutOfOrder => (Code::UploadFailed, Applied::Unknown),
        PieceError::Busy | PieceError::Upload(UploadError::Busy) => (Code::Busy, Applied::Unknown),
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
            UploadRejection::StorageUnavailable => (Code::Unavailable, Applied::Unknown),
            UploadRejection::NormalizationFailed => (Code::Unavailable, recorded(evidence)),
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
