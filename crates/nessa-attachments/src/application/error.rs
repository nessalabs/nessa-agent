use super::UploadRejection;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeginError {
    InvalidRequest,
    ConversationNotFound,
    ConversationDeleted,
    ImagesUnsupported,
    Capacity,
    Storage,
    Audit,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditDelivery {
    Recorded,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UploadError {
    TicketInvalid,
    TicketExpired {
        evidence: AuditDelivery,
    },
    Busy,
    Rejected {
        reason: UploadRejection,
        evidence: AuditDelivery,
    },
    AuditUnavailable,
    NotKept,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseError {
    Unattributable,
    Incomplete {
        storage_failures: usize,
        audit_failures: usize,
    },
}
