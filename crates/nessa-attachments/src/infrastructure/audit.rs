//! Durable attachment evidence: one private file per record, synced with its
//! directory before the record is acknowledged. Separate files cannot tear
//! each other. Bulk admission is the service's permit. Dropping the wait at
//! the deadline does not cancel a write already on the blocking pool, and
//! that write does not hold the admission permit. The sink starts one
//! blocking write at a time, so a stuck sync cannot fill the pool.
//!
//! The record's identity and the time it was observed are assigned here, from
//! the injected clock. `requestedAtMs` is when the request that caused the
//! transition was made (a ticket's issue, a release's arrival); it is never
//! presented as the time of the transition itself. Tickets live in memory, so
//! a ticket outstanding when the process stops leaves no record.
use crate::{
    application::{
        AttachmentAudit, AttachmentAuditRecord, AuditUnavailable, PortFuture, ReleaseCause,
        ReleaseEvidence, RetiredHold, RetirementEvidence, RevertCause, UploadRejection,
    },
    domain::{Attachment, Caller, Hold, HoldState, UploadTicket},
};
use nessa_auth::application::ports::Clock;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use nessa_telemetry::{Fact, Run};
use serde_json::{json, Value};
#[cfg(test)]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{io::Write, path::PathBuf, sync::Arc};
use tokio::sync::Semaphore;
use uuid::Uuid;

/// Private host audit storage for attachment transitions.
pub struct DurableAttachmentAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
    /// One blocking write. Held by that write until it finishes, not by the
    /// service's deadline.
    write: Arc<Semaphore>,
    /// How many blocking writes have entered. The cap test reads this.
    #[cfg(test)]
    writes_started: Arc<AtomicUsize>,
    /// When set, a blocking write waits here after it has taken `write`.
    /// The cap test reads the permit count while this is held.
    #[cfg(test)]
    pause_write: Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>,
}
impl DurableAttachmentAudit {
    /// Use a private `directory`. An existing unsafe path fails here; it is
    /// never repaired.
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, AuditUnavailable> {
        create_directory(&directory).map_err(|_| AuditUnavailable)?;
        Ok(Self {
            directory,
            clock,
            write: Arc::new(Semaphore::new(1)),
            #[cfg(test)]
            writes_started: Arc::new(AtomicUsize::new(0)),
            #[cfg(test)]
            pause_write: Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new())),
        })
    }

    #[cfg(test)]
    pub(crate) fn writes_started(&self) -> usize {
        self.writes_started.load(Ordering::SeqCst)
    }

    /// How many write places are free. Zero while a blocking write holds the
    /// only one.
    #[cfg(test)]
    pub(crate) fn write_permits_available(&self) -> usize {
        self.write.available_permits()
    }

    /// The next blocking writes wait inside the pool, still holding the place.
    #[cfg(test)]
    pub(crate) fn pause_writes_for_test(&self) {
        *self
            .pause_write
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = true;
    }

    /// Let paused blocking writes finish and release the place.
    #[cfg(test)]
    pub(crate) fn resume_writes_for_test(&self) {
        let mut hold = self
            .pause_write
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *hold = false;
        self.pause_write.1.notify_all();
    }
}
impl AttachmentAudit for DurableAttachmentAudit {
    fn record(&self, record: AttachmentAuditRecord) -> PortFuture<'_, (), AuditUnavailable> {
        let id = Uuid::new_v4().to_string();
        let mut value = record_value(&record);
        let fact = fact(&record);
        value["recordId"] = json!(id);
        value["observedAtMs"] = json!(self.clock.unix_milliseconds());
        let directory = self.directory.clone();
        let write = Arc::clone(&self.write);
        #[cfg(test)]
        let writes_started = Arc::clone(&self.writes_started);
        #[cfg(test)]
        let pause_write = Arc::clone(&self.pause_write);
        Box::pin(async move {
            // Wait here, on the runtime, not on a blocking thread. The
            // service's deadline can drop this wait. A write that already
            // holds the permit keeps it until that write returns.
            let Ok(permit) = write.acquire_owned().await else {
                return Err(AuditUnavailable);
            };
            nessa_telemetry::blocking(move || {
                // The place stays with this write. Dropping it before the
                // pool runs lets the next record start another blocking write.
                let _permit = permit;
                #[cfg(test)]
                {
                    let (lock, wake) = &*pause_write;
                    let mut paused = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                    writes_started.fetch_add(1, Ordering::SeqCst);
                    while *paused {
                        paused = wake
                            .wait(paused)
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                    }
                }
                let mut file = PrivateTempFile::new_in(&directory)?;
                serde_json::to_writer(file.as_file_mut(), &value)?;
                file.as_file_mut().write_all(b"\n")?;
                file.as_file().sync_all()?;
                file.persist(&directory.join(format!("{id}.json")))?;
                sync_directory(&directory)?;
                Run::here().raise(fact);
                Ok::<_, std::io::Error>(())
            })
            .await
            .map_err(|_| AuditUnavailable)?
            .map_err(|error| {
                tracing::error!(%error, "attachment audit record was not committed");
                AuditUnavailable
            })
        })
    }
}

fn fact(record: &AttachmentAuditRecord) -> Fact {
    let of_ticket = |name, ticket: &UploadTicket| {
        Fact::new(name).id("conversation", &ticket.conversation_id().to_string())
    };
    let of_hold =
        |name, hold: &Hold| Fact::new(name).id("conversation", &hold.conversation_id().to_string());
    match record {
        AttachmentAuditRecord::TicketIssued { ticket } => {
            of_ticket("attachment.upload_allowed", ticket)
        }
        AttachmentAuditRecord::TicketReplaced { ticket } => {
            of_ticket("attachment.upload_asked_again", ticket)
        }
        AttachmentAuditRecord::TicketExpired { ticket } => {
            of_ticket("attachment.upload_expired", ticket)
        }
        AttachmentAuditRecord::TicketWithdrawn { ticket, release } => {
            of_ticket("attachment.upload_withdrawn", ticket)
                .word("cause", release_word(release.cause))
        }
        AttachmentAuditRecord::UploadRejected { ticket, reason } => {
            of_ticket("attachment.upload_refused", ticket).word("cause", rejection(*reason))
        }
        AttachmentAuditRecord::HoldCreated { hold } => of_hold("attachment.stored", hold),
        AttachmentAuditRecord::AlreadyHeld { hold, .. } => {
            of_hold("attachment.already_there", hold)
        }
        AttachmentAuditRecord::HoldReverted { hold, cause, .. } => {
            of_hold("attachment.taken_back", hold).word("cause", revert_word(*cause))
        }
        AttachmentAuditRecord::HoldReleased { hold, release, .. } => {
            of_hold("attachment.let_go", hold).word("cause", release_word(release.cause))
        }
        AttachmentAuditRecord::BlobRemoved { .. } => Fact::new("attachment.bytes_removed"),
    }
}

const fn release_word(cause: ReleaseCause) -> &'static str {
    match cause {
        ReleaseCause::ConversationClosed => "conversation_closed",
        ReleaseCause::ConversationDeleted => "conversation_deleted",
        ReleaseCause::RevisionSettled => "revision_settled",
    }
}

const fn revert_word(cause: RevertCause) -> &'static str {
    match cause {
        RevertCause::AuditUnconfirmed => "audit_unconfirmed",
        RevertCause::ConfirmationFailed => "confirmation_failed",
        RevertCause::RemovedBeforeUsable => "removed_before_usable",
        RevertCause::UploadUnresolved => "upload_unresolved",
        RevertCause::ConversationDeleted => "conversation_deleted",
        RevertCause::ConversationNotFound => "conversation_not_found",
    }
}

fn hold_state(state: HoldState) -> &'static str {
    match state {
        HoldState::Absent => "absent",
        HoldState::Pending => "pending",
        HoldState::Held => "held",
    }
}

/// The upload route's own words, so one refusal has one name everywhere.
/// `normalization_failed` is finer than the route, which answers it as
/// `storage_unavailable`.
fn rejection(reason: UploadRejection) -> &'static str {
    match reason {
        UploadRejection::SizeMismatch => "size_mismatch",
        UploadRejection::DigestMismatch => "digest_mismatch",
        UploadRejection::UploadInterrupted => "upload_interrupted",
        UploadRejection::UploadTimeout => "upload_timeout",
        UploadRejection::StorageUnavailable => "storage_unavailable",
        UploadRejection::Unresolved => "upload_unresolved",
        UploadRejection::ImageInputUnsupported => "image_input_unsupported",
        UploadRejection::UnsupportedImage => "unsupported_image",
        UploadRejection::ImageTooLarge => "image_too_large",
        UploadRejection::NormalizationFailed => "normalization_failed",
    }
}

fn release_cause(cause: ReleaseCause) -> Value {
    serde_json::to_value(super::hold_record::StoredReleaseCause::from(cause))
        .expect("a release cause is a string")
}

fn revert_cause(cause: RevertCause) -> Value {
    serde_json::to_value(super::hold_record::StoredRevertCause::from(cause))
        .expect("a reversal cause is a string")
}

fn file(attachment: &Attachment) -> Value {
    json!({
        "digest": attachment.digest().to_string(),
        "mediaType": attachment.media_type().as_str(),
        "size": attachment.size(),
    })
}

fn caller(caller: &Caller) -> Value {
    json!({
        "kind": "caller",
        "principalId": caller.principal_id().as_str(),
        "surfaceId": caller.surface_id(),
    })
}

fn hold_target(hold: &Hold) -> Value {
    json!({
        "organizationId": hold.organization_id().as_str(),
        "conversationId": hold.conversation_id().to_string(),
        "uploaded": file(hold.uploaded()),
        "stored": file(hold.stored()),
    })
}

/// A ticket never reached storage, so its target has no stored file.
fn ticket_target(ticket: &UploadTicket) -> Value {
    json!({
        "organizationId": ticket.organization_id().as_str(),
        "conversationId": ticket.conversation_id().to_string(),
        "uploaded": file(ticket.attachment()),
        "stored": Value::Null,
    })
}

/// A transition of a ticket that its own caller caused.
fn by_ticket_caller(
    kind: &str,
    ticket: &UploadTicket,
    before: &str,
    after: &str,
    cause: &str,
) -> Value {
    json!({
        "kind": kind,
        "target": ticket_target(ticket),
        "transition": {"before": before, "after": after},
        "cause": cause,
        "initiator": caller(ticket.caller()),
        "correlationId": ticket.caller().action_id(),
        "requestedAtMs": ticket.lifetime().issued_at_ms(),
        "expiresAtMs": ticket.lifetime().expires_at_ms(),
    })
}

fn released(
    kind: &str,
    before: &str,
    cause: Value,
    hold: &Hold,
    release: &ReleaseEvidence,
) -> Value {
    json!({
        "kind": kind,
        "target": hold_target(hold),
        "transition": {"before": before, "after": "absent"},
        "cause": cause,
        "initiator": caller(&release.caller),
        "correlationId": release.caller.action_id(),
        "requestedAtMs": release.requested_at_ms,
    })
}

/// Everything except the record's identity and observation time.
fn retirement_value(retired: &RetiredHold) -> Value {
    match retired.evidence() {
        RetirementEvidence::Release(release) => released(
            "attachment_hold_released",
            hold_state(retired.was().into()),
            release_cause(release.cause),
            retired.hold(),
            release,
        ),
        RetirementEvidence::RevertedUpload {
            cause,
            caller: original,
        } => reverted(retired.hold(), retired.was().into(), *cause, original),
    }
}

fn reverted(hold: &Hold, was: HoldState, cause: RevertCause, original: &Caller) -> Value {
    json!({
        "kind": "attachment_hold_reverted",
        "target": hold_target(hold),
        "transition": {"before": hold_state(was), "after": hold_state(HoldState::Absent)},
        "cause": revert_cause(cause),
        "initiator": {"kind": "automatic"},
        "uploadedBy": caller(original),
        "correlationId": original.action_id(),
        "requestedAtMs": hold.ticket_issued_at_ms(),
    })
}

pub(super) fn record_value(record: &AttachmentAuditRecord) -> Value {
    match record {
        AttachmentAuditRecord::TicketIssued { ticket } => by_ticket_caller(
            "attachment_ticket_issued",
            ticket,
            "absent",
            "ticket_outstanding",
            "upload_requested",
        ),
        AttachmentAuditRecord::TicketReplaced { ticket } => by_ticket_caller(
            "attachment_ticket_replaced",
            ticket,
            "ticket_outstanding",
            "ticket_replaced",
            "upload_requested_again",
        ),
        AttachmentAuditRecord::UploadRejected { ticket, reason } => by_ticket_caller(
            "attachment_upload_rejected",
            ticket,
            "ticket_outstanding",
            "ticket_used_without_hold",
            rejection(*reason),
        ),
        // Nobody expires a ticket. The caller it was issued to is part of what
        // expired, not the initiator of its expiry.
        AttachmentAuditRecord::TicketExpired { ticket } => json!({
            "kind": "attachment_ticket_expired",
            "target": ticket_target(ticket),
            "transition": {"before": "ticket_outstanding", "after": "ticket_expired"},
            "cause": "ticket_lifetime_elapsed",
            "initiator": {"kind": "automatic"},
            "issuedTo": caller(ticket.caller()),
            "correlationId": ticket.caller().action_id(),
            "requestedAtMs": ticket.lifetime().issued_at_ms(),
            "expiresAtMs": ticket.lifetime().expires_at_ms(),
        }),
        AttachmentAuditRecord::TicketWithdrawn { ticket, release } => json!({
            "kind": "attachment_ticket_withdrawn",
            "target": ticket_target(ticket),
            "transition": {"before": "ticket_outstanding", "after": "ticket_withdrawn"},
            "cause": release_cause(release.cause),
            "initiator": caller(&release.caller),
            "issuedTo": caller(ticket.caller()),
            "correlationId": release.caller.action_id(),
            "ticketCorrelationId": ticket.caller().action_id(),
            "requestedAtMs": release.requested_at_ms,
        }),
        // Recorded while the hold is pending: it becomes usable only once this
        // record is committed, and a hold that then does not last is followed
        // by `attachment_hold_reverted` or `attachment_hold_released`.
        AttachmentAuditRecord::HoldCreated { hold } => json!({
            "kind": "attachment_hold_created",
            "target": hold_target(hold),
            "transition": {
                "before": hold_state(HoldState::Absent),
                "after": hold_state(HoldState::Held),
            },
            "cause": "uploaded",
            "initiator": caller(hold.uploaded_by()),
            "correlationId": hold.uploaded_by().action_id(),
            "requestedAtMs": hold.ticket_issued_at_ms(),
            "uploadedAtMs": hold.uploaded_at_ms(),
        }),
        // The ticket was used; the hold is the one already there, unchanged.
        AttachmentAuditRecord::AlreadyHeld { ticket, hold } => json!({
            "kind": "attachment_already_held",
            "target": {
                "organizationId": hold.organization_id().as_str(),
                "conversationId": hold.conversation_id().to_string(),
                "uploaded": file(ticket.attachment()),
                "stored": file(hold.stored()),
            },
            "transition": {
                "before": hold_state(HoldState::Held),
                "after": hold_state(HoldState::Held),
            },
            "cause": "uploaded",
            "initiator": caller(ticket.caller()),
            "correlationId": ticket.caller().action_id(),
            "requestedAtMs": ticket.lifetime().issued_at_ms(),
            "heldSinceMs": hold.uploaded_at_ms(),
        }),
        // Nobody asked for this: the upload's own bookkeeping took it back.
        AttachmentAuditRecord::HoldReverted { hold, cause, was } => {
            reverted(hold, (*was).into(), *cause, hold.uploaded_by())
        }
        AttachmentAuditRecord::HoldReleased { hold, was, release } => released(
            "attachment_hold_released",
            hold_state(*was),
            release_cause(release.cause),
            hold,
            release,
        ),
        AttachmentAuditRecord::BlobRemoved { removed } => json!({
            "kind": "attachment_bytes_removed",
            "target": {"storedDigest": removed.digest().to_string()},
            "transition": {"before": "stored", "after": "absent"},
            "cause": "unheld_cleanup",
            "initiator": {"kind": "automatic"},
            "retirements": removed.retirements().iter().map(retirement_value).collect::<Vec<_>>(),
        }),
    }
}

#[cfg(test)]
#[path = "../../tests/audit.rs"]
mod tests;
