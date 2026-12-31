use crate::domain::{Attachment, Caller, Hold, HoldState, ImageModel, RetiredFrom, UploadTicket};
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation_core::ConversationId;
use std::{future::Future, pin::Pin};

pub type PortFuture<'a, T, E> = Pin<Box<dyn Future<Output = Result<T, E>> + Send + 'a>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreUnavailable;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReceivedBytes {
    pub size: u64,
    pub digest: Sha256Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HoldClaim(Box<str>);
impl HoldClaim {
    pub fn new(generation: &str) -> Self {
        Self(generation.into())
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kept {
    Pending(HoldClaim),
    Existing(Box<Hold>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confirmation {
    Confirmed,
    AlreadyKept,
    Gone,
}

#[must_use = "retirement, cleanup and prior-state evidence must be handled"]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Discard {
    Discarded { was: RetiredFrom },
    CleanupIncomplete { was: RetiredFrom },
    NotMine,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetiredHold {
    hold: Hold,
    was: RetiredFrom,
    evidence: RetirementEvidence,
}

impl RetiredHold {
    pub fn new(hold: Hold, was: RetiredFrom, evidence: RetirementEvidence) -> Option<Self> {
        if let RetirementEvidence::RevertedUpload { caller, .. } = &evidence {
            if caller != hold.uploaded_by() {
                return None;
            }
        }
        Some(Self {
            hold,
            was,
            evidence,
        })
    }
    pub fn hold(&self) -> &Hold {
        &self.hold
    }
    pub fn was(&self) -> RetiredFrom {
        self.was
    }
    pub fn evidence(&self) -> &RetirementEvidence {
        &self.evidence
    }
    pub fn into_parts(self) -> (Hold, RetiredFrom, RetirementEvidence) {
        (self.hold, self.was, self.evidence)
    }
}

fn stored_content_agrees(retirements: &[RetiredHold]) -> bool {
    retirements.iter().enumerate().all(|(index, retired)| {
        let stored = retired.hold().stored();
        retirements[..index].iter().all(|prior| {
            prior.hold().stored().digest() != stored.digest()
                || prior.hold().stored().size() == stored.size()
        })
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovedBlob {
    digest: Sha256Digest,
    retirements: Box<[RetiredHold]>,
}

impl RemovedBlob {
    pub fn new(retirements: Vec<RetiredHold>) -> Option<Self> {
        let digest = retirements.first()?.hold().stored().digest();
        if !stored_content_agrees(&retirements)
            || retirements
                .iter()
                .any(|retired| retired.hold().stored().digest() != digest)
        {
            return None;
        }
        Some(Self {
            digest,
            retirements: retirements.into_boxed_slice(),
        })
    }
    pub fn digest(&self) -> Sha256Digest {
        self.digest
    }
    pub fn retirements(&self) -> &[RetiredHold] {
        &self.retirements
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReleaseReport {
    pub retired: Vec<RetiredHold>,
    pub removed: Vec<RemovedBlob>,
    pub failures: usize,
}

impl ReleaseReport {
    pub fn agrees_with(
        &self,
        organization_id: &OrganizationId,
        conversation_id: &ConversationId,
    ) -> bool {
        if !stored_content_agrees(&self.retired) {
            return false;
        }
        for (index, retired) in self.retired.iter().enumerate() {
            let hold = retired.hold();
            if hold.organization_id() != organization_id
                || hold.conversation_id() != conversation_id
                || self.retired[..index].iter().any(|prior| {
                    prior.hold().stored().digest() == hold.stored().digest()
                        && prior.hold().stored().media_type() == hold.stored().media_type()
                })
            {
                return false;
            }
        }
        for (index, removed) in self.removed.iter().enumerate() {
            if self.removed[..index]
                .iter()
                .any(|prior| prior.digest() == removed.digest())
            {
                return false;
            }
            let related_count = self
                .retired
                .iter()
                .filter(|retired| retired.hold().stored().digest() == removed.digest())
                .count();
            if related_count != removed.retirements().len() {
                return false;
            }
            for (index, contributor) in removed.retirements().iter().enumerate() {
                if !self.retired.contains(contributor)
                    || removed.retirements()[..index].contains(contributor)
                {
                    return false;
                }
            }
        }
        true
    }
}

pub trait StagedUpload: Send {
    fn write(&mut self, chunk: Vec<u8>) -> PortFuture<'_, (), StoreUnavailable>;
    fn finish(&mut self) -> PortFuture<'_, ReceivedBytes, StoreUnavailable>;
    fn read(&mut self) -> PortFuture<'_, Vec<u8>, StoreUnavailable>;
    fn keep(self: Box<Self>, hold: Hold) -> PortFuture<'static, Kept, StoreUnavailable>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseScope<'a> {
    All,
    Only(&'a Attachment),
}

impl ReleaseScope<'_> {
    pub fn covers(&self, file: &Attachment) -> bool {
        match self {
            Self::All => true,
            Self::Only(only) => *only == file,
        }
    }
}

pub trait AttachmentStore: Send + Sync {
    fn holds<'a>(
        &'a self,
        organization_id: &'a OrganizationId,
        conversation_id: &'a ConversationId,
        stored: &'a Attachment,
    ) -> PortFuture<'a, bool, StoreUnavailable>;
    fn find_upload<'a>(
        &'a self,
        organization_id: &'a OrganizationId,
        conversation_id: &'a ConversationId,
        uploaded: &'a Attachment,
    ) -> PortFuture<'a, Option<Hold>, StoreUnavailable>;
    fn stage(&self) -> PortFuture<'_, Box<dyn StagedUpload>, StoreUnavailable>;
    fn confirm<'a>(
        &'a self,
        hold: &'a Hold,
        claim: &'a HoldClaim,
    ) -> PortFuture<'a, Confirmation, StoreUnavailable>;
    fn discard<'a>(
        &'a self,
        hold: &'a Hold,
        claim: &'a HoldClaim,
        cause: RevertCause,
    ) -> PortFuture<'a, Discard, StoreUnavailable>;
    fn release<'a>(
        &'a self,
        organization_id: &'a OrganizationId,
        conversation_id: &'a ConversationId,
        scope: ReleaseScope<'a>,
        evidence: &'a ReleaseEvidence,
    ) -> PortFuture<'a, ReleaseReport, StoreUnavailable>;
    fn read(
        &self,
        digest: Sha256Digest,
        limit: u64,
    ) -> PortFuture<'_, Option<Vec<u8>>, StoreUnavailable>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NormalizeError {
    NotOffered,
    Unsupported,
    TooLarge,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NormalizedImage {
    pub bytes: Vec<u8>,
    pub media_type: String,
}

pub type NormalizeFuture<'a> = PortFuture<'a, NormalizedImage, NormalizeError>;

pub trait ImageNormalizer: Send + Sync {
    fn offers_images(&self, model: &ImageModel) -> bool;
    fn normalize<'a>(&'a self, model: &'a ImageModel, original: Vec<u8>) -> NormalizeFuture<'a>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnershipUnavailable;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ownership {
    Owned(Option<ImageModel>),
    NotFound,
    Deleted,
}

pub trait ConversationOwnership: Send + Sync {
    fn owns<'a>(
        &'a self,
        organization_id: &'a OrganizationId,
        principal_id: &'a PrincipalId,
        conversation_id: &'a ConversationId,
    ) -> PortFuture<'a, Ownership, OwnershipUnavailable>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SecretsUnavailable;

pub trait TicketSecrets: Send + Sync {
    fn fresh(&self) -> Result<[u8; 32], SecretsUnavailable>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuditUnavailable;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UploadRejection {
    SizeMismatch,
    DigestMismatch,
    UploadInterrupted,
    UploadTimeout,
    StorageUnavailable,
    Unresolved,
    ImageInputUnsupported,
    UnsupportedImage,
    ImageTooLarge,
    NormalizationFailed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseCause {
    ConversationClosed,
    ConversationDeleted,
    RevisionSettled,
    PictureTaken,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseEvidence {
    pub cause: ReleaseCause,
    pub caller: Caller,
    pub requested_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RetirementEvidence {
    Release(ReleaseEvidence),
    RevertedUpload { cause: RevertCause, caller: Caller },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevertCause {
    AuditUnconfirmed,
    ConfirmationFailed,
    RemovedBeforeUsable,
    UploadUnresolved,
    ConversationDeleted,
    ConversationNotFound,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AttachmentAuditRecord {
    TicketIssued {
        ticket: UploadTicket,
    },
    TicketReplaced {
        ticket: UploadTicket,
    },
    TicketExpired {
        ticket: UploadTicket,
    },
    TicketWithdrawn {
        ticket: UploadTicket,
        release: ReleaseEvidence,
    },
    UploadRejected {
        ticket: UploadTicket,
        reason: UploadRejection,
    },
    HoldCreated {
        hold: Hold,
    },
    AlreadyHeld {
        ticket: UploadTicket,
        hold: Hold,
    },
    HoldReverted {
        hold: Hold,
        was: RetiredFrom,
        cause: RevertCause,
    },
    HoldReleased {
        hold: Hold,
        was: HoldState,
        release: ReleaseEvidence,
    },
    BlobRemoved {
        removed: RemovedBlob,
    },
}

pub trait AttachmentAudit: Send + Sync {
    fn record(&self, record: AttachmentAuditRecord) -> PortFuture<'_, (), AuditUnavailable>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UploadInterrupted;

pub trait UploadBody: Send {
    fn next(&mut self) -> PortFuture<'_, Option<Vec<u8>>, UploadInterrupted>;
}
