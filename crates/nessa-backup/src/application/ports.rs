use std::fs::File;

use async_trait::async_trait;

use super::super::domain::{
    DeletionFence, DeletionLog, Fingerprint, RestoreFault, SourceCut, StoreKind,
};

#[async_trait]
pub trait MutationAdmission: Send + Sync {
    async fn hold(&self) -> Result<Box<dyn AdmissionLease + Send + Sync>, AdmissionFailure>;
}

pub trait AdmissionLease: Send + Sync {
    fn retirement_signaled(&self) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdmissionFailure {
    Retired,
}

#[async_trait]
pub trait ExportSource: Send + Sync {
    fn kind(&self) -> StoreKind;

    async fn pin(&self) -> Result<Box<dyn PinnedStore>, ()>;
}

#[async_trait]
pub trait PinnedStore: Send {
    async fn read(&mut self) -> Result<SourceCut, ()>;
}

pub struct CopiedStore {
    cut: SourceCut,
}

impl CopiedStore {
    pub fn new(cut: SourceCut) -> Self {
        Self { cut }
    }
}

#[async_trait]
impl PinnedStore for CopiedStore {
    async fn read(&mut self) -> Result<SourceCut, ()> {
        Ok(self.cut.clone())
    }
}

#[async_trait]
pub trait FenceSource: Send + Sync {
    async fn fences(&self) -> Result<Vec<DeletionFence>, ()>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogStoreError {
    Failed,
    Stale,
}

pub trait InventoryReconciliationLease: Send + Sync {}

#[async_trait]
pub trait DeletionLogStore: Send + Sync {
    async fn hold_reconciliation(&self) -> Result<Box<dyn InventoryReconciliationLease>, ()>;

    async fn load(&self) -> Result<DeletionLog, ()>;

    async fn store(&self, base: &DeletionLog, next: &DeletionLog) -> Result<(), LogStoreError>;
}

#[async_trait]
pub trait ManifestPublisher: Send + Sync {
    async fn put(&self, manifest: &str, records: &[PublishedRecord]) -> Result<(), ()>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublishedRecord {
    pub store: StoreKind,
    pub identity: String,
    pub bytes: Vec<u8>,
}

pub trait ExportClock: Send + Sync {
    fn unix_ms(&self) -> u64;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MacError {
    Key,
}

pub trait Authenticator: Send + Sync {
    fn mac(&self, canonical: &str) -> Result<Fingerprint, MacError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MacKey(pub [u8; 32]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InventoryCause {
    CommittedFence,
    Operator,
}

impl InventoryCause {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CommittedFence => "committed-fence",
            Self::Operator => "operator",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InventoryAction {
    Record,
    Capture,
}

impl InventoryAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Record => "deletion.inventory.record",
            Self::Capture => "deletion.inventory.capture",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryFacts<'a> {
    pub kind: &'a str,
    pub cause: InventoryCause,
    pub action: InventoryAction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InventoryDecision {
    Allow { policies: Vec<String> },
    Deny(InventoryDenial),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InventoryDenial {
    Forbidden { policies: Vec<String> },
    NotPermitted,
    Unavailable,
}

pub trait InventoryCapturePolicyEvaluator: Send + Sync {
    fn evaluate(&self, facts: &InventoryFacts<'_>) -> InventoryDecision;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecisionAuditError {
    NotStored,
}

pub trait InventoryDecisionAudit: Send + Sync {
    fn record(
        &self,
        facts: &InventoryFacts<'_>,
        decision: &InventoryDecision,
    ) -> Result<(), DecisionAuditError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestoreAction {
    Stage,
    Accept,
    Fetch,
}

impl RestoreAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stage => "backup.restore.stage",
            Self::Accept => "backup.restore.accept",
            Self::Fetch => "backup.deferred.fetch",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RestoreFacts<'a> {
    pub kind: &'a str,
    pub cause: InventoryCause,
    pub action: RestoreAction,
}

pub trait RestorePolicyEvaluator: Send + Sync {
    fn evaluate(&self, facts: &RestoreFacts<'_>) -> InventoryDecision;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RestoreEvidence<'a> {
    pub target: &'a str,
    pub before: &'a str,
    pub after: &'a str,
    pub cause: &'a str,
    pub initiator: &'a str,
    pub decision: &'a str,
    pub policies: &'a [String],
    pub attestations: &'a str,
    pub journal_digest: &'a str,
    pub root_generation: &'a str,
}

pub trait RestoreAudit: Send + Sync {
    fn append(&self, evidence: &RestoreEvidence<'_>) -> Result<(), DecisionAuditError>;

    fn available(
        &self,
        conversation_id: &str,
        publication: &str,
    ) -> Result<bool, DecisionAuditError>;

    fn sealed(&self, target: &str, digest: &str) -> Result<Option<String>, DecisionAuditError>;

    fn trusted_journal(
        &self,
        target: &str,
        digest: &str,
        staging_id: Option<&str>,
    ) -> Result<bool, DecisionAuditError>;

    fn is_accepted_live(
        &self,
        target: &str,
        digest: &str,
        staging_id: Option<&str>,
    ) -> Result<bool, DecisionAuditError> {
        let _ = (target, digest, staging_id);
        Ok(false)
    }
}

#[derive(Clone, Copy)]
pub struct SealFields<'a> {
    pub target: &'a str,
    pub before: &'a str,
    pub after: &'a str,
    pub cause: &'a str,
    pub decision: &'a str,
    pub attestations: &'a str,
}

#[derive(Clone, Copy)]
pub struct JournalFields<'a> {
    pub seal: SealFields<'a>,
    pub journal_digest: &'a str,
    pub root_generation: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromotionCause {
    Accepted,
    Unsynced,
    SourceRetained,
    SourceRetainedUnsynced,
    Restricted,
    RestrictedUnsynced,
    SourceRetainedRestricted,
    SourceRetainedRestrictedUnsynced,
}

impl PromotionCause {
    pub const fn from_effects(
        durable: bool,
        source_retirement_failed: bool,
        publication_restricted: bool,
    ) -> Self {
        match (durable, source_retirement_failed, publication_restricted) {
            (true, false, false) => Self::Accepted,
            (false, false, false) => Self::Unsynced,
            (true, true, false) => Self::SourceRetained,
            (false, true, false) => Self::SourceRetainedUnsynced,
            (true, false, true) => Self::Restricted,
            (false, false, true) => Self::RestrictedUnsynced,
            (true, true, true) => Self::SourceRetainedRestricted,
            (false, true, true) => Self::SourceRetainedRestrictedUnsynced,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Unsynced => "unsynced",
            Self::SourceRetained => "retained",
            Self::SourceRetainedUnsynced => "retained-unsynced",
            Self::Restricted => "restricted",
            Self::RestrictedUnsynced => "restricted-unsynced",
            Self::SourceRetainedRestricted => "retained-restricted",
            Self::SourceRetainedRestrictedUnsynced => "retained-restricted-unsynced",
        }
    }

    pub fn parse(cause: &str) -> Option<Self> {
        [
            Self::Accepted,
            Self::Unsynced,
            Self::SourceRetained,
            Self::SourceRetainedUnsynced,
            Self::Restricted,
            Self::RestrictedUnsynced,
            Self::SourceRetainedRestricted,
            Self::SourceRetainedRestrictedUnsynced,
        ]
        .into_iter()
        .find(|value| value.as_str() == cause)
    }
}

pub fn current_staging_id<'a>(
    lines: impl IntoIterator<Item = JournalFields<'a>>,
    target: &str,
    digest: &str,
) -> Option<String> {
    match current_root_authority(lines, target, digest) {
        RootAuthority::Staged(id) => Some(id),
        RootAuthority::Untrusted
        | RootAuthority::PendingStage(_)
        | RootAuthority::Pending { .. }
        | RootAuthority::Live { .. } => None,
    }
}

pub fn current_journal_is_trusted<'a>(
    lines: impl IntoIterator<Item = JournalFields<'a>>,
    target: &str,
    digest: &str,
    staging_id: Option<&str>,
) -> bool {
    match current_root_authority(lines, target, digest) {
        RootAuthority::Staged(id) => Some(id.as_str()) == staging_id,
        RootAuthority::Live {
            generation,
            digest: authorized_digest,
        } => authorized_digest == digest && Some(generation) == staging_id,
        RootAuthority::Untrusted
        | RootAuthority::PendingStage(_)
        | RootAuthority::Pending { .. } => false,
    }
}

pub fn current_journal_is_live<'a>(
    lines: impl IntoIterator<Item = JournalFields<'a>>,
    target: &str,
    digest: &str,
    staging_id: Option<&str>,
) -> bool {
    matches!(
        current_root_authority(lines, target, digest),
        RootAuthority::Live {
            generation,
            digest: authorized_digest,
        } if authorized_digest == digest && Some(generation) == staging_id
    )
}

enum RootAuthority<'a> {
    Untrusted,
    PendingStage(String),
    Staged(String),
    Pending {
        generation: &'a str,
        digest: &'a str,
    },
    Live {
        generation: &'a str,
        digest: &'a str,
    },
}

fn current_root_authority<'a>(
    lines: impl IntoIterator<Item = JournalFields<'a>>,
    target: &str,
    digest: &str,
) -> RootAuthority<'a> {
    let mut authority = RootAuthority::Untrusted;
    for line in lines {
        let fields = line.seal;
        if fields.target != target || fields.decision != "effect" {
            continue;
        }
        if fields.before == "absent" && fields.after == "verified" && fields.cause == "sealed" {
            authority = crate::domain::seal_staging_id(fields.attestations, digest)
                .map(RootAuthority::PendingStage)
                .unwrap_or(RootAuthority::Untrusted);
        } else if fields.after == "ready" {
            authority = match authority {
                RootAuthority::PendingStage(id) | RootAuthority::Staged(id)
                    if fields.before == "verified"
                        && fields.cause == "ready"
                        && id == line.root_generation
                        && line.journal_digest == digest =>
                {
                    RootAuthority::Staged(id)
                }
                _ => RootAuthority::Untrusted,
            };
        } else if fields.after == "promoting" {
            authority = if fields.before == "verified"
                && fields.cause == "accepting"
                && crate::domain::staging_id_is_usable(line.root_generation)
                && !line.journal_digest.is_empty()
            {
                RootAuthority::Pending {
                    generation: line.root_generation,
                    digest: line.journal_digest,
                }
            } else {
                RootAuthority::Untrusted
            };
        } else if fields.after == "live" {
            authority = match authority {
                RootAuthority::Pending { generation, digest }
                | RootAuthority::Live { generation, digest }
                    if fields.before == "verified"
                        && PromotionCause::parse(fields.cause).is_some()
                        && generation == line.root_generation
                        && digest == line.journal_digest =>
                {
                    RootAuthority::Live { generation, digest }
                }
                _ => RootAuthority::Untrusted,
            };
        } else if let RootAuthority::PendingStage(id) | RootAuthority::Staged(id) = &authority {
            if crate::domain::attestation_mentions(fields.attestations, id) {
                authority = RootAuthority::Untrusted;
            }
        }
    }
    authority
}

#[cfg(test)]
#[path = "../../tests/root_generation.rs"]
mod root_generation_tests;

pub trait PublicationIds: Send + Sync {
    fn publication_id(&self) -> Result<String, RestoreFault>;
}

pub trait StagingIds: Send + Sync {
    fn staging_id(&self) -> Result<String, RestoreFault>;
}

pub fn fetch_names_conversation(target: &str, conversation_id: &str) -> bool {
    target
        .split_once('\n')
        .is_some_and(|(id, _root)| id == conversation_id)
}

pub trait FetchProgress {
    fn report(&mut self, read: u64, total: u64);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionSourceError {
    Missing,
    Interrupted,
    Unreadable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionCut {
    pub size: u64,
    pub digest: Fingerprint,
}

pub trait DeferredSessionSource {
    fn write_session(
        &self,
        conversation_id: &str,
        destination: &mut File,
        progress: &mut dyn FetchProgress,
    ) -> Result<(), SessionSourceError>;
}

impl Authenticator for MacKey {
    fn mac(&self, canonical: &str) -> Result<Fingerprint, MacError> {
        use hmac::{Hmac, Mac};
        use sha2::Sha256;
        let mut mac =
            Hmac::<Sha256>::new_from_slice(&self.0).expect("HMAC-SHA256 accepts a 32-byte key");
        mac.update(canonical.as_bytes());
        let bytes = mac.finalize().into_bytes();
        let mut digest = [0u8; 32];
        digest.copy_from_slice(&bytes);
        Ok(Fingerprint::from_digest(digest))
    }
}
