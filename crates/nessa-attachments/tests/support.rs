//! Test-only ports for the attachment service. Every double can fail the way
//! its real counterpart can, because those are the paths nothing else reaches.
use crate::domain::ImageModel;
use crate::{
    application::{
        ArtifactBytes, ArtifactRange, ArtifactReadError, AttachmentArtifacts, AttachmentAudit,
        AttachmentAuditRecord, AttachmentCaller, AttachmentDependencies, AttachmentLimits,
        AttachmentService, AttachmentStore, AuditUnavailable, BeginOutcome, BeginUpload,
        Confirmation, ConversationOwnership, Discard, HeldReads, HoldClaim, ImageNormalizer, Kept,
        NormalizeError, NormalizeFuture, NormalizedImage, Ownership, OwnershipUnavailable,
        PortFuture, ReceivedBytes, ReleaseEvidence, ReleaseReport, ReleaseScope, RemovedBlob,
        RetiredHold, RetirementEvidence, RevertCause, SecretsUnavailable, StagedUpload,
        StoreUnavailable, TicketSecrets, UploadBody, UploadInterrupted,
    },
    domain::{ArtifactId, Attachment, Hold, MediaType, RetiredFrom},
};
use nessa_auth::{
    application::ports::Clock,
    domain::{OrganizationId, PrincipalId},
};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::domain::common::value_objects::Sha256Digest;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tokio::sync::{mpsc, oneshot, Notify};

pub const CONVERSATION: &str = "00000000-0000-4000-8000-0000000000a1";
pub const OTHER_CONVERSATION: &str = "00000000-0000-4000-8000-0000000000a2";

pub fn conversation(id: &str) -> ConversationId {
    ConversationId::new(id).unwrap()
}
pub fn organization(id: &str) -> OrganizationId {
    OrganizationId::new(id).unwrap()
}
pub fn principal(id: &str) -> PrincipalId {
    PrincipalId::new(id).unwrap()
}
pub fn digest_of(bytes: &[u8]) -> Sha256Digest {
    Sha256Digest::from_bytes(Sha256::digest(bytes).into())
}
pub fn attachment(bytes: &[u8], media_type: &str) -> Attachment {
    Attachment::new(
        digest_of(bytes),
        MediaType::parse(media_type).unwrap(),
        bytes.len() as u64,
    )
    .unwrap()
}
pub fn caller(organization_id: &str, principal_id: &str) -> AttachmentCaller {
    AttachmentCaller {
        organization_id: organization(organization_id),
        principal_id: principal(principal_id),
        surface_id: "panel".into(),
    }
}
pub fn begin_request(conversation_id: &str, bytes: &[u8], media_type: &str) -> BeginUpload {
    BeginUpload {
        conversation_id: conversation_id.into(),
        request_id: "begin-1".into(),
        digest: digest_of(bytes).to_string(),
        media_type: media_type.into(),
        size: bytes.len() as u64,
    }
}

/// A clock a test moves by hand.
pub struct ManualClock(AtomicU64);
impl ManualClock {
    pub fn at(now_ms: u64) -> Self {
        Self(AtomicU64::new(now_ms))
    }
    pub fn set(&self, now_ms: u64) {
        self.0.store(now_ms, Ordering::SeqCst);
    }
}
impl Clock for ManualClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// One record held at the sink until the test lets it go.
struct AuditGate {
    /// Which attempt waits, counting from zero.
    attempt: usize,
    open: oneshot::Receiver<()>,
    /// Whether the record is refused once let go, or kept.
    then_refuse: bool,
}

/// Keeps every record it acknowledged. Can refuse, can never answer, and can
/// hold one chosen record at the door while the test does something else.
#[derive(Default)]
pub struct RecordingAudit {
    gate: Mutex<Option<AuditGate>>,
    /// Signalled when the gated record has arrived and is waiting.
    pub entered: Notify,
    records: Mutex<Vec<AttachmentAuditRecord>>,
    pub refusing: AtomicBool,
    pub stalled: AtomicBool,
    /// The next `record` panics after it has been counted, so a delivery task
    /// can be left finished with a panic.
    pub panic_in_record: AtomicBool,
    /// Panic this many of the next `record` calls, then stop. Unlike
    /// [`Self::panic_in_record`], the count is used up.
    pub panic_next: AtomicUsize,
    pub attempts: AtomicUsize,
    /// Conversation of each `record` call, in the order the sink was entered.
    conversations: Mutex<Vec<ConversationId>>,
    /// How long each `record` future lived, in call order. A deadline drops
    /// the future, so this is the attempt the service actually gave it.
    durations: Mutex<Vec<Duration>>,
    /// Signalled when an attempt has been counted, before it stalls or answers.
    pub counted: Notify,
    /// Signalled when an attempt's span is dropped, including a deadline.
    pub dropped: Notify,
    /// Signalled once per acknowledged record, so a test can wait for one
    /// without guessing how long it takes.
    pub recorded: Notify,
}
impl RecordingAudit {
    /// Hold the record `skip` records after the next one until the returned
    /// sender fires or drops, then refuse it or keep it.
    pub fn hold_after(&self, skip: usize, then_refuse: bool) -> oneshot::Sender<()> {
        let (release, open) = oneshot::channel();
        *self.gate.lock().unwrap() = Some(AuditGate {
            attempt: self.attempts.load(Ordering::SeqCst) + skip,
            open,
            then_refuse,
        });
        release
    }
    /// Every record so far, in order, emptying the list.
    pub fn taken_all(&self) -> Vec<AttachmentAuditRecord> {
        std::mem::take(&mut self.records.lock().unwrap())
    }
    /// The same without `TicketIssued`, which every begin leaves and which
    /// would otherwise lead every list a test about something else reads.
    /// Issuance has tests of its own, which read [`Self::taken_all`].
    pub fn taken(&self) -> Vec<AttachmentAuditRecord> {
        let mut records = self.taken_all();
        records.retain(|record| !matches!(record, AttachmentAuditRecord::TicketIssued { .. }));
        records
    }
    /// How long each attempt lived, in the order the sink was asked.
    pub fn durations(&self) -> Vec<Duration> {
        self.durations
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
    /// Forget timings from earlier phases, so a later assertion reads only
    /// the attempts it is about.
    pub fn clear_durations(&self) {
        self.durations
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clear();
    }
    /// Conversations whose records have entered the sink, in that order.
    pub fn conversations(&self) -> Vec<ConversationId> {
        self.conversations
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

fn record_conversation(record: &AttachmentAuditRecord) -> ConversationId {
    match record {
        AttachmentAuditRecord::TicketIssued { ticket }
        | AttachmentAuditRecord::TicketReplaced { ticket }
        | AttachmentAuditRecord::TicketExpired { ticket }
        | AttachmentAuditRecord::TicketWithdrawn { ticket, .. }
        | AttachmentAuditRecord::UploadRejected { ticket, .. } => ticket.conversation_id().clone(),
        AttachmentAuditRecord::HoldCreated { hold }
        | AttachmentAuditRecord::AlreadyHeld { hold, .. }
        | AttachmentAuditRecord::HoldReverted { hold, .. }
        | AttachmentAuditRecord::HoldReleased { hold, .. } => hold.conversation_id().clone(),
        AttachmentAuditRecord::BlobRemoved { removed } => {
            removed.retirements()[0].hold().conversation_id().clone()
        }
        AttachmentAuditRecord::AlreadyPublished { published, .. }
        | AttachmentAuditRecord::PublishRejected { published, .. } => {
            published.conversation_id().clone()
        }
    }
}

/// Times one sink call, including the drop that ends a deadline.
struct AttemptSpan<'a> {
    audit: &'a RecordingAudit,
    started: nessa_timer::clock::Instant,
}
impl Drop for AttemptSpan<'_> {
    fn drop(&mut self) {
        self.audit
            .durations
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(nessa_timer::clock::now() - self.started);
        self.audit.dropped.notify_one();
    }
}

impl AttachmentAudit for RecordingAudit {
    fn record(&self, record: AttachmentAuditRecord) -> PortFuture<'_, (), AuditUnavailable> {
        let conversation_id = record_conversation(&record);
        Box::pin(async move {
            // The service drops its admission permit when this future ends,
            // including when a deadline drops a stall.
            self.conversations
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(conversation_id);
            let _span = AttemptSpan {
                audit: self,
                started: nessa_timer::clock::now(),
            };
            let attempt = self.attempts.fetch_add(1, Ordering::SeqCst);
            self.counted.notify_one();
            let gate = {
                let mut gate = self.gate.lock().unwrap();
                gate.take_if(|gate| gate.attempt == attempt)
            };
            if let Some(gate) = gate {
                self.entered.notify_one();
                let _ = gate.open.await;
                if gate.then_refuse {
                    return Err(AuditUnavailable);
                }
            }
            // After a held gate, so a test can drop the caller while this
            // attempt is still inside the sink and only then let it panic.
            #[allow(deprecated, reason = "Rust 1.89 MSRV; try_update requires Rust 1.95")]
            let counted_panic = self
                .panic_next
                .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                    left.checked_sub(1)
                })
                .is_ok();
            if self.panic_in_record.load(Ordering::SeqCst) || counted_panic {
                panic!("attachment audit sink panicked");
            }
            if self.stalled.load(Ordering::SeqCst) {
                std::future::pending::<()>().await;
            }
            if self.refusing.load(Ordering::SeqCst) {
                return Err(AuditUnavailable);
            }
            self.records.lock().unwrap().push(record);
            self.recorded.notify_one();
            Ok(())
        })
    }
}

/// Who owns which conversation, which were deleted, or no answer at all.
#[derive(Default)]
pub struct FixedOwnership {
    pub models: Mutex<HashMap<ConversationId, ImageModel>>,
    pub owners: Mutex<HashMap<ConversationId, (OrganizationId, PrincipalId)>>,
    pub deleted: Mutex<Vec<ConversationId>>,
    pub unavailable: AtomicBool,
    pub asked: AtomicUsize,
}
impl FixedOwnership {
    pub fn give(&self, conversation_id: &str, organization_id: &str, principal_id: &str) {
        self.owners.lock().unwrap().insert(
            conversation(conversation_id),
            (organization(organization_id), principal(principal_id)),
        );
    }
}
impl ConversationOwnership for FixedOwnership {
    fn owns<'a>(
        &'a self,
        organization_id: &'a OrganizationId,
        principal_id: &'a PrincipalId,
        conversation_id: &'a ConversationId,
    ) -> PortFuture<'a, Ownership, OwnershipUnavailable> {
        Box::pin(async move {
            self.asked.fetch_add(1, Ordering::SeqCst);
            if self.unavailable.load(Ordering::SeqCst) {
                return Err(OwnershipUnavailable);
            }
            let owned = self
                .owners
                .lock()
                .unwrap()
                .get(conversation_id)
                .is_some_and(|(organization, owner)| {
                    organization == organization_id && owner == principal_id
                });
            Ok(if !owned {
                Ownership::NotFound
            } else if self.deleted.lock().unwrap().contains(conversation_id) {
                Ownership::Deleted
            } else {
                Ownership::Owned(Some(
                    self.models
                        .lock()
                        .unwrap()
                        .get(conversation_id)
                        .cloned()
                        .unwrap_or_else(|| {
                            ImageModel::new(nessa_types::agents::AgentId::CLAUDE, "claude-sonnet-5")
                        }),
                ))
            })
        })
    }
}

/// Distinct, reproducible secrets: the n-th is 32 bytes of n.
#[derive(Default)]
pub struct CountingSecrets {
    issued: AtomicU64,
    pub unavailable: AtomicBool,
}
impl TicketSecrets for CountingSecrets {
    fn fresh(&self) -> Result<[u8; 32], SecretsUnavailable> {
        if self.unavailable.load(Ordering::SeqCst) {
            return Err(SecretsUnavailable);
        }
        let next = self.issued.fetch_add(1, Ordering::SeqCst) + 1;
        Ok([next as u8; 32])
    }
}

/// Answers every image the same way, and remembers what it was shown.
pub struct StubNormalizer {
    answer: Mutex<Result<NormalizedImage, NormalizeError>>,
    offers: bool,
    pub only: Option<nessa_types::agents::AgentId>,
    pub seen: Mutex<Vec<Vec<u8>>>,
    pub fitted_to: Mutex<Vec<ImageModel>>,
}
impl StubNormalizer {
    pub fn producing(bytes: &[u8], media_type: &str) -> Self {
        Self::offering(Ok(NormalizedImage {
            bytes: bytes.to_vec(),
            media_type: media_type.into(),
        }))
    }
    pub fn failing(error: NormalizeError) -> Self {
        Self::offering(Err(error))
    }
    fn offering(answer: Result<NormalizedImage, NormalizeError>) -> Self {
        Self {
            answer: Mutex::new(answer),
            offers: true,
            only: None,
            seen: Mutex::default(),
            fitted_to: Mutex::default(),
        }
    }
    /// A model with no recorded image limits: it is offered no images, so
    /// nothing is prepared for it and it is never asked to prepare anything.
    pub fn offering_nothing() -> Self {
        Self {
            answer: Mutex::new(Err(NormalizeError::NotOffered)),
            offers: false,
            only: None,
            seen: Mutex::default(),
            fitted_to: Mutex::default(),
        }
    }
}
impl ImageNormalizer for StubNormalizer {
    fn offers_images(&self, model: &ImageModel) -> bool {
        self.offers && self.only.is_none_or(|agent| agent == model.agent())
    }
    fn normalize<'a>(&'a self, model: &'a ImageModel, original: Vec<u8>) -> NormalizeFuture<'a> {
        Box::pin(async move {
            self.fitted_to.lock().unwrap().push(model.clone());
            self.seen.lock().unwrap().push(original);
            self.answer.lock().unwrap().clone()
        })
    }
}

/// A body fed by the test: send chunks, send an interruption, drop the sender
/// to finish, or hold it to stall.
pub struct ChannelBody(mpsc::UnboundedReceiver<Result<Vec<u8>, UploadInterrupted>>);
/// The end a test writes to. Named, because the chunk type is a mouthful and
/// appears in every signature that hands one over.
pub type BodySender = mpsc::UnboundedSender<Result<Vec<u8>, UploadInterrupted>>;
impl ChannelBody {
    pub fn open() -> (BodySender, Box<dyn UploadBody>) {
        let (sender, receiver) = mpsc::unbounded_channel();
        (sender, Box::new(Self(receiver)))
    }
    /// A complete body, already delivered, in chunks of `chunk` bytes.
    pub fn of(bytes: &[u8], chunk: usize) -> Box<dyn UploadBody> {
        let (sender, body) = Self::open();
        for part in bytes.chunks(chunk.max(1)) {
            sender.send(Ok(part.to_vec())).unwrap();
        }
        body
    }
}
impl UploadBody for ChannelBody {
    fn next(&mut self) -> PortFuture<'_, Option<Vec<u8>>, UploadInterrupted> {
        Box::pin(async move { self.0.recv().await.transpose() })
    }
}

/// An in-memory store with the real one's contract, and switches for its failures.
#[derive(Default)]
pub struct MemoryStore {
    state: Arc<Mutex<MemoryState>>,
    pub unavailable: AtomicBool,
    pub keep_fails: Arc<AtomicBool>,
    pub confirm_fails: AtomicBool,
    /// Confirmation committed Kept, but its caller received an unavailable reply.
    pub confirm_reply_fails: AtomicBool,
    /// Stops the work of an upload dead, after its ticket is spent and its
    /// pending hold is written: the one thing no failure path of the store can
    /// report, because nothing is left to report it.
    pub confirm_panics: AtomicBool,
    pub discard_fails: AtomicBool,
    /// An actual substitutable port can return independently valid but unrelated reports.
    pub release_report: Mutex<Option<ReleaseReport>>,
    pub discard_cleanup_incomplete: AtomicBool,
    /// Transfers staged and not yet kept or dropped.
    pub staged: Arc<AtomicUsize>,
    /// Bytes written to staged transfers, ever.
    pub written: Arc<AtomicU64>,
    /// Signalled after each write, so a test waits for a transfer to reach a
    /// point instead of guessing how many turns that takes.
    wrote: Arc<Notify>,
}
struct MemoryRecord {
    hold: Hold,
    kept: bool,
    generation: String,
}
#[derive(Default)]
struct MemoryState {
    blobs: HashMap<Sha256Digest, Vec<u8>>,
    records: Vec<MemoryRecord>,
    generations: u64,
    retired_claims: HashSet<(OrganizationId, ConversationId, String)>,
    /// Stored digests whose hold cannot be released.
    stuck: Vec<Sha256Digest>,
}
impl MemoryStore {
    pub fn blob(&self, digest: Sha256Digest) -> Option<Vec<u8>> {
        self.state.lock().unwrap().blobs.get(&digest).cloned()
    }
    pub fn blob_count(&self) -> usize {
        self.state.lock().unwrap().blobs.len()
    }
    /// Usable holds only, as everything that asks the store sees them.
    pub fn held(&self) -> Vec<Hold> {
        let state = self.state.lock().unwrap();
        let kept = state.records.iter().filter(|record| record.kept);
        kept.map(|record| record.hold.clone()).collect()
    }
    /// Holds written and not yet usable.
    pub fn pending(&self) -> usize {
        let state = self.state.lock().unwrap();
        state.records.iter().filter(|record| !record.kept).count()
    }
    pub fn stick(&self, stored: Sha256Digest) {
        self.state.lock().unwrap().stuck.push(stored);
    }
    /// Wait until transfers have written at least this many bytes in all.
    pub async fn wrote(&self, bytes: u64) {
        loop {
            let next = self.wrote.notified();
            if self.written.load(Ordering::SeqCst) >= bytes {
                return;
            }
            next.await;
        }
    }
    fn check(&self) -> Result<(), StoreUnavailable> {
        if self.unavailable.load(Ordering::SeqCst) {
            Err(StoreUnavailable)
        } else {
            Ok(())
        }
    }
}
impl MemoryState {
    /// A hold is one conversation keeping one stored file: digest and type.
    fn position(&self, hold: &Hold) -> Option<usize> {
        self.records.iter().position(|known| {
            known.hold.keeps(
                hold.organization_id(),
                hold.conversation_id(),
                hold.stored(),
            )
        })
    }
    fn remove_unheld(&mut self, digest: Sha256Digest) -> bool {
        let held = self
            .records
            .iter()
            .any(|record| record.hold.stored().digest() == digest);
        !held && self.blobs.remove(&digest).is_some()
    }
}
impl AttachmentStore for MemoryStore {
    fn stands<'a>(
        &'a self,
        organization_id: &'a OrganizationId,
        conversation_id: &'a ConversationId,
        stored: &'a Attachment,
    ) -> PortFuture<'a, bool, StoreUnavailable> {
        Box::pin(async move {
            self.check()?;
            let state = self.state.lock().unwrap();
            Ok(state
                .records
                .iter()
                .any(|record| record.hold.keeps(organization_id, conversation_id, stored)))
        })
    }
    fn holds<'a>(
        &'a self,
        organization_id: &'a OrganizationId,
        conversation_id: &'a ConversationId,
        stored: &'a Attachment,
    ) -> PortFuture<'a, bool, StoreUnavailable> {
        Box::pin(async move {
            self.check()?;
            let state = self.state.lock().unwrap();
            Ok(state.records.iter().any(|record| {
                record.kept
                    && record.hold.keeps(organization_id, conversation_id, stored)
                    && state.blobs.contains_key(&stored.digest())
            }))
        })
    }
    fn find_upload<'a>(
        &'a self,
        organization_id: &'a OrganizationId,
        conversation_id: &'a ConversationId,
        uploaded: &'a Attachment,
    ) -> PortFuture<'a, Option<Hold>, StoreUnavailable> {
        Box::pin(async move {
            self.check()?;
            let state = self.state.lock().unwrap();
            Ok(state
                .records
                .iter()
                .find(|record| {
                    record.kept
                        && record
                            .hold
                            .came_from(organization_id, conversation_id, uploaded)
                        && state.blobs.contains_key(&record.hold.stored().digest())
                })
                .map(|record| record.hold.clone()))
        })
    }
    fn stage(&self) -> PortFuture<'_, Box<dyn StagedUpload>, StoreUnavailable> {
        Box::pin(async move {
            self.check()?;
            self.staged.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(MemoryStaged {
                state: self.state.clone(),
                keep_fails: self.keep_fails.clone(),
                staged: self.staged.clone(),
                written: self.written.clone(),
                wrote: self.wrote.clone(),
                bytes: Vec::new(),
                finished: false,
            }) as Box<dyn StagedUpload>)
        })
    }
    fn confirm<'a>(
        &'a self,
        hold: &'a Hold,
        claim: &'a HoldClaim,
    ) -> PortFuture<'a, Confirmation, StoreUnavailable> {
        Box::pin(async move {
            assert!(
                !self.confirm_panics.load(Ordering::SeqCst),
                "the store stopped while making a hold usable"
            );
            if self.confirm_fails.load(Ordering::SeqCst) {
                return Err(StoreUnavailable);
            }
            let mut state = self.state.lock().unwrap();
            if state.retired_claims.contains(&(
                hold.organization_id().clone(),
                hold.conversation_id().clone(),
                claim.as_str().to_owned(),
            )) {
                return Ok(Confirmation::Gone);
            }
            let Some(index) = state.position(hold) else {
                return Ok(Confirmation::Gone);
            };
            let record = &mut state.records[index];
            if record.kept {
                return Ok(if record.generation == claim.as_str() {
                    Confirmation::Confirmed
                } else {
                    Confirmation::AlreadyKept
                });
            }
            *record = MemoryRecord {
                hold: hold.clone(),
                kept: true,
                generation: claim.as_str().to_owned(),
            };
            if self.confirm_reply_fails.load(Ordering::SeqCst) {
                Err(StoreUnavailable)
            } else {
                Ok(Confirmation::Confirmed)
            }
        })
    }
    fn discard<'a>(
        &'a self,
        hold: &'a Hold,
        claim: &'a HoldClaim,
        _cause: RevertCause,
    ) -> PortFuture<'a, Discard, StoreUnavailable> {
        Box::pin(async move {
            if self.discard_fails.load(Ordering::SeqCst) {
                return Err(StoreUnavailable);
            }
            let mut state = self.state.lock().unwrap();
            match state.position(hold) {
                Some(index)
                    if state.records[index].generation == claim.as_str()
                        && state.records[index].hold == *hold =>
                {
                    let was = if state.records[index].kept {
                        RetiredFrom::Held
                    } else {
                        RetiredFrom::Pending
                    };
                    let retired = state.records.remove(index);
                    state.retired_claims.insert((
                        retired.hold.organization_id().clone(),
                        retired.hold.conversation_id().clone(),
                        retired.generation,
                    ));
                    if self.discard_cleanup_incomplete.load(Ordering::SeqCst) {
                        return Ok(Discard::CleanupIncomplete { was });
                    }
                    state.remove_unheld(hold.stored().digest());
                    Ok(Discard::Discarded { was })
                }
                _ => Ok(Discard::NotMine),
            }
        })
    }
    fn release<'a>(
        &'a self,
        organization_id: &'a OrganizationId,
        conversation_id: &'a ConversationId,
        scope: ReleaseScope<'a>,
        evidence: &'a ReleaseEvidence,
    ) -> PortFuture<'a, ReleaseReport, StoreUnavailable> {
        Box::pin(async move {
            self.check()?;
            if let Some(report) = self.release_report.lock().unwrap().take() {
                return Ok(report);
            }
            let mut state = self.state.lock().unwrap();
            let mut report = ReleaseReport::default();
            let (mine, others): (Vec<_>, Vec<_>) = std::mem::take(&mut state.records)
                .into_iter()
                .partition(|record| {
                    record.hold.organization_id() == organization_id
                        && record.hold.conversation_id() == conversation_id
                        && scope.covers(record.hold.stored())
                });
            state.records = others;
            for record in mine {
                if state.stuck.contains(&record.hold.stored().digest()) {
                    report.failures += 1;
                    state.records.push(record);
                } else {
                    state.retired_claims.insert((
                        record.hold.organization_id().clone(),
                        record.hold.conversation_id().clone(),
                        record.generation.clone(),
                    ));
                    report.retired.push(
                        RetiredHold::new(
                            record.hold,
                            if record.kept {
                                RetiredFrom::Held
                            } else {
                                RetiredFrom::Pending
                            },
                            RetirementEvidence::Release(evidence.clone()),
                        )
                        .expect("valid original retirement"),
                    );
                }
            }
            let mut considered = Vec::new();
            for released in &report.retired {
                let digest = released.hold().stored().digest();
                if considered.contains(&digest) {
                    continue;
                }
                considered.push(digest);
                if state.remove_unheld(digest) {
                    report.removed.push(
                        RemovedBlob::new(
                            report
                                .retired
                                .iter()
                                .filter(|retired| retired.hold().stored().digest() == digest)
                                .cloned()
                                .collect(),
                        )
                        .expect("nonempty same-digest retirements"),
                    );
                }
            }
            Ok(report)
        })
    }
    fn read(
        &self,
        digest: Sha256Digest,
        limit: u64,
    ) -> PortFuture<'_, Option<Vec<u8>>, StoreUnavailable> {
        Box::pin(async move {
            self.check()?;
            Ok(self.blob(digest).map(|mut bytes| {
                bytes.truncate(limit as usize);
                bytes
            }))
        })
    }
}

struct MemoryStaged {
    state: Arc<Mutex<MemoryState>>,
    keep_fails: Arc<AtomicBool>,
    staged: Arc<AtomicUsize>,
    written: Arc<AtomicU64>,
    wrote: Arc<Notify>,
    bytes: Vec<u8>,
    finished: bool,
}
impl Drop for MemoryStaged {
    fn drop(&mut self) {
        self.staged.fetch_sub(1, Ordering::SeqCst);
    }
}
impl StagedUpload for MemoryStaged {
    fn write(&mut self, chunk: Vec<u8>) -> PortFuture<'_, (), StoreUnavailable> {
        Box::pin(async move {
            self.written.fetch_add(chunk.len() as u64, Ordering::SeqCst);
            self.bytes.extend_from_slice(&chunk);
            self.wrote.notify_one();
            Ok(())
        })
    }
    fn finish(&mut self) -> PortFuture<'_, ReceivedBytes, StoreUnavailable> {
        Box::pin(async move {
            self.finished = true;
            Ok(ReceivedBytes {
                size: self.bytes.len() as u64,
                digest: digest_of(&self.bytes),
            })
        })
    }
    fn read(&mut self) -> PortFuture<'_, Vec<u8>, StoreUnavailable> {
        Box::pin(async move { Ok(self.bytes.clone()) })
    }
    fn keep(self: Box<Self>, hold: Hold) -> PortFuture<'static, Kept, StoreUnavailable> {
        Box::pin(async move {
            if self.keep_fails.load(Ordering::SeqCst)
                || !self.finished
                || digest_of(&self.bytes) != hold.stored().digest()
                || self.bytes.len() as u64 != hold.stored().size()
            {
                return Err(StoreUnavailable);
            }
            let mut state = self.state.lock().unwrap();
            state
                .blobs
                .entry(hold.stored().digest())
                .or_insert_with(|| self.bytes.clone());
            let existing = state.position(&hold);
            if let Some(index) = existing.filter(|index| state.records[*index].kept) {
                return Ok(Kept::Existing(Box::new(state.records[index].hold.clone())));
            }
            if let Some(index) = existing {
                state.records.remove(index);
            }
            state.generations += 1;
            let generation = format!("generation-{}", state.generations);
            state.records.push(MemoryRecord {
                hold,
                kept: false,
                generation: generation.clone(),
            });
            Ok(Kept::Pending(HoldClaim::new(&generation)))
        })
    }
}

/// One file a conversation keeps, as [`HeldFiles`] serves it.
struct HeldFile {
    organization: OrganizationId,
    conversation: ConversationId,
    stored: Attachment,
    bytes: Vec<u8>,
}

/// Held files as `artifact.read` reads them back.
#[derive(Default)]
pub struct HeldFiles {
    files: Mutex<Vec<HeldFile>>,
}
impl HeldFiles {
    pub fn hold(
        &self,
        organization_id: &str,
        conversation_id: &str,
        bytes: &[u8],
        media_type: &str,
    ) -> Attachment {
        let stored = attachment(bytes, media_type);
        self.files.lock().unwrap().push(HeldFile {
            organization: organization(organization_id),
            conversation: conversation(conversation_id),
            stored: stored.clone(),
            bytes: bytes.to_vec(),
        });
        stored
    }
    pub fn release_all(&self) {
        self.files.lock().unwrap().clear();
    }
}
impl AttachmentArtifacts for HeldFiles {
    fn read_held<'a>(
        &'a self,
        organization: &'a OrganizationId,
        conversation: &'a ConversationId,
        stored: &'a Attachment,
        offset: u64,
        max_bytes: usize,
        _: Duration,
    ) -> PortFuture<'a, ArtifactBytes, ArtifactReadError> {
        let read = self
            .files
            .lock()
            .unwrap()
            .iter()
            .find(|file| {
                file.organization == *organization
                    && file.conversation == *conversation
                    && file.stored == *stored
            })
            .map(|file| {
                let start = offset as usize;
                let end = file.bytes.len().min(start + max_bytes);
                ArtifactBytes::new(file.bytes[start..end].to_vec())
            })
            .ok_or(ArtifactReadError::Missing);
        Box::pin(async move { read })
    }
    fn manifest<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: &'a ConversationId,
        _: &'a ArtifactId,
    ) -> PortFuture<'a, Option<crate::application::ArtifactState>, ArtifactReadError> {
        Box::pin(async { Err(ArtifactReadError::Unavailable) })
    }
    fn chunk<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: &'a ConversationId,
        _: &'a ArtifactRange,
    ) -> PortFuture<'a, ArtifactBytes, ArtifactReadError> {
        Box::pin(async { Err(ArtifactReadError::Unavailable) })
    }
    fn shutdown(&self) -> PortFuture<'_, (), ArtifactReadError> {
        Box::pin(async { Ok(()) })
    }
}

/// A service over doubles, with every double reachable.
pub struct Fixture {
    pub service: AttachmentService,
    pub store: Arc<MemoryStore>,
    pub audit: Arc<RecordingAudit>,
    pub ownership: Arc<FixedOwnership>,
    pub secrets: Arc<CountingSecrets>,
    pub normalizer: Arc<StubNormalizer>,
    pub clock: Arc<ManualClock>,
    pub held: Arc<HeldFiles>,
}
pub const NOW_MS: u64 = 1_700_000_000_000;

impl Fixture {
    pub fn new(limits: AttachmentLimits) -> Self {
        Self::with_normalizer(limits, StubNormalizer::failing(NormalizeError::Failed))
    }
    pub fn with_normalizer(limits: AttachmentLimits, normalizer: StubNormalizer) -> Self {
        let store = Arc::new(MemoryStore::default());
        Self::over(store.clone(), store, limits, normalizer)
    }
    /// The same doubles over any store, so the real one can be driven too.
    pub fn over(
        store: Arc<dyn AttachmentStore>,
        memory: Arc<MemoryStore>,
        limits: AttachmentLimits,
        normalizer: StubNormalizer,
    ) -> Self {
        let audit = Arc::new(RecordingAudit::default());
        let ownership = Arc::new(FixedOwnership::default());
        ownership.give(CONVERSATION, "org", "owner");
        ownership.give(OTHER_CONVERSATION, "org", "owner");
        let secrets = Arc::new(CountingSecrets::default());
        let normalizer = Arc::new(normalizer);
        let clock = Arc::new(ManualClock::at(NOW_MS));
        let service = AttachmentService::new(
            AttachmentDependencies {
                store,
                audit: audit.clone(),
                ownership: ownership.clone(),
                secrets: secrets.clone(),
                normalizer: normalizer.clone(),
                clock: clock.clone(),
            },
            limits,
        );
        Self {
            held: Arc::new(HeldFiles::default()),
            service,
            store: memory,
            audit,
            ownership,
            secrets,
            normalizer,
            clock,
        }
    }
    /// Reads back the files [`Self::held`] keeps.
    pub fn reads(&self) -> HeldReads {
        HeldReads::new(self.held.clone(), self.ownership.clone())
    }
    /// Begin an upload as the owner and return the ticket's text.
    pub async fn ticket(&self, conversation_id: &str, bytes: &[u8], media_type: &str) -> String {
        self.ticket_as("begin-1", conversation_id, bytes, media_type)
            .await
    }
    /// The same, under a chosen action identifier: a different request.
    pub async fn ticket_as(
        &self,
        request_id: &str,
        conversation_id: &str,
        bytes: &[u8],
        media_type: &str,
    ) -> String {
        let mut request = begin_request(conversation_id, bytes, media_type);
        request.request_id = request_id.into();
        match self
            .service
            .begin(caller("org", "owner"), request)
            .await
            .unwrap()
        {
            BeginOutcome::UploadRequired { ticket, .. } => ticket.expose(),
            BeginOutcome::Stored(_) => panic!("a ticket was expected"),
        }
    }
    /// Begin and complete an upload as the owner.
    pub async fn upload(
        &self,
        conversation_id: &str,
        bytes: &[u8],
        media_type: &str,
    ) -> Attachment {
        let ticket = self.ticket(conversation_id, bytes, media_type).await;
        self.service
            .receive(&ticket, Some(bytes.len() as u64), ChannelBody::of(bytes, 7))
            .await
            .unwrap()
    }
}
