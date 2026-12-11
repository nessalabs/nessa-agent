use super::{
    AttachmentAudit, AttachmentAuditRecord, AttachmentStore, AuditDelivery, AuditUnavailable,
    BeginError, Confirmation, ConversationOwnership, Discard, HoldClaim, ImageNormalizer, Kept,
    NormalizeError, Ownership, OwnershipUnavailable, PublishKept, PublishRecord, PublishedFile,
    ReceivedBytes, ReleaseCause, ReleaseError, ReleaseEvidence, ReleaseScope, RetirementEvidence,
    RevertCause, StagedUpload, StoreUnavailable, TicketSecret, TicketSecrets, UploadBody,
    UploadError, UploadRejection,
};
use crate::domain::{
    Attachment, Caller, Hold, ImageModel, MediaType, Redemption, RetiredFrom, TicketBook,
    TicketLifetime, TicketLimits, UploadMismatch, UploadTicket,
};
use futures_util::future::FutureExt;
use futures_util::stream::{FuturesUnordered, StreamExt};
use nessa_auth::{
    application::ports::Clock,
    domain::{OrganizationId, PrincipalId},
};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::permissions::ActionContext;
use nessa_sdk::domain::common::value_objects::Sha256Digest;
use nessa_timer::clock::timeout;
use std::{
    any::Any,
    panic::AssertUnwindSafe,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};
#[cfg(test)]
use tokio::sync::Notify;
use tokio::{
    sync::{oneshot, Semaphore},
    task::JoinHandle,
};

/// How many bulk records were acknowledged while the caller was still waiting.
/// `stop` freezes the count; a later `acknowledge` does not move it.
struct DeliveryTally {
    waiting: bool,
    acknowledged: usize,
}
impl DeliveryTally {
    fn new() -> Self {
        Self {
            waiting: true,
            acknowledged: 0,
        }
    }
    fn acknowledge(&mut self) {
        if self.waiting {
            self.acknowledged += 1;
        }
    }
    fn stop(&mut self) -> usize {
        self.waiting = false;
        self.acknowledged
    }
}

/// A close is admitted by the conversation context and then has to be written
/// down here, so the two bounds on a caller's identifiers are one rule. The
/// domain cannot read the SDK's application layer to say so; this layer can,
/// and a build stops here rather than letting a close reach a release that has
/// nobody to name.
const _: () = assert!(Caller::MAX_BYTES == ActionContext::MAX_IDENTITY_BYTES);
// The largest file an environment may publish is the largest storage keeps:
// one bound, stated by the protocol both ends read, and checked here against
// storage's, so neither stages what the other would refuse.
const _: () = assert!(nessa_protocol::lease::MAX_ARTIFACT_BYTES == Attachment::MAX_BYTES);

/// Verified session identity supplied by the gateway boundary.
#[derive(Clone, Debug)]
pub struct AttachmentCaller {
    pub organization_id: OrganizationId,
    pub principal_id: PrincipalId,
    pub surface_id: String,
}

/// One `attachment.begin`, exactly as submitted. Nothing here has been checked.
#[derive(Clone, Debug)]
pub struct BeginUpload {
    pub conversation_id: String,
    pub request_id: String,
    pub digest: String,
    pub media_type: String,
    pub size: u64,
}

/// What beginning an upload found.
#[derive(Debug, PartialEq, Eq)]
pub enum BeginOutcome {
    /// The conversation already uploaded exactly this file. The attachment is
    /// what it keeps for it, which is what a message must refer to.
    Stored(Attachment),
    /// Upload the bytes under this ticket, by this time.
    UploadRequired {
        ticket: TicketSecret,
        expires_at_ms: u64,
    },
}

/// A verified caller letting go of one conversation's files.
#[derive(Clone, Debug)]
pub struct ReleaseRequest {
    pub organization_id: OrganizationId,
    pub conversation_id: ConversationId,
    pub cause: ReleaseCause,
    pub principal_id: PrincipalId,
    pub surface_id: String,
    pub correlation_id: String,
}

/// Server-selected bounds. Callers cannot choose any of them.
#[derive(Clone, Copy, Debug)]
pub struct AttachmentLimits {
    /// Most tickets outstanding at once: in all, for one organization, and for
    /// one conversation.
    pub tickets: TicketLimits,
    /// Most transfers in progress at once, across every caller. It is not
    /// divided by organization: this gateway serves exactly one, a permit is
    /// held for at most the upload deadline, and a caller refused for want of
    /// one keeps its ticket.
    pub max_uploads: usize,
    /// Most images being normalized at once. Each holds a whole upload, up to
    /// [`Attachment::MAX_BYTES`], and its decoded pixels in memory, so this is
    /// smaller than the number of transfers, which stream to disk.
    pub max_normalizations: usize,
    /// How long one transfer may take from its first byte to its last.
    pub upload_deadline: Duration,
    /// How long reading one file an environment published may take, from
    /// its first byte to its last, retries over the artifact channel
    /// included. Longer than an upload's: the file may be as large as
    /// storage keeps, read over a remote link.
    pub publish_deadline: Duration,
    /// How long one audit record may take to be acknowledged. Every record
    /// gets this much; one slow record does not spend another's time.
    pub audit_deadline: Duration,
    /// How long the caller of one bulk phase waits to learn which records were
    /// acknowledged. A release's withdrawals, hold releases and removals, or
    /// one sweep of expired tickets, can be as long as a conversation's holds
    /// or the book's tickets. The caller stops waiting here. Delivery does not:
    /// a record the budget did not see acknowledged is still handed to the sink
    /// for [`Self::audit_deadline`].
    pub audit_budget: Duration,
    /// How many bulk sink calls may be in flight at once, across every phase
    /// this service is delivering. The next record waits for a slot; that wait
    /// is not taken out of its deadline.
    pub audit_admission: usize,
}
impl Default for AttachmentLimits {
    fn default() -> Self {
        Self {
            tickets: TicketLimits {
                total: 64,
                per_organization: 32,
                per_conversation: 16,
            },
            max_uploads: 4,
            max_normalizations: 2,
            upload_deadline: Duration::from_secs(120),
            publish_deadline: Duration::from_secs(15 * 60),
            audit_deadline: Duration::from_secs(5),
            audit_budget: Duration::from_secs(30),
            audit_admission: 1,
        }
    }
}

/// Every port the service calls, constructed by composition and substituted in tests.
pub struct AttachmentDependencies {
    pub store: Arc<dyn AttachmentStore>,
    pub audit: Arc<dyn AttachmentAudit>,
    pub ownership: Arc<dyn ConversationOwnership>,
    pub secrets: Arc<dyn TicketSecrets>,
    pub normalizer: Arc<dyn ImageNormalizer>,
    pub clock: Arc<dyn Clock>,
}

struct Inner {
    store: Arc<dyn AttachmentStore>,
    audit: Arc<dyn AttachmentAudit>,
    ownership: Arc<dyn ConversationOwnership>,
    secrets: Arc<dyn TicketSecrets>,
    normalizer: Arc<dyn ImageNormalizer>,
    clock: Arc<dyn Clock>,
    limits: AttachmentLimits,
    book: Mutex<TicketBook>,
    uploads: Arc<Semaphore>,
    normalizations: Semaphore,
    /// Bulk delivery shares these slots. Single-record writes do not.
    /// This is [`AttachmentLimits::audit_admission`], and at least one.
    audit_admission: usize,
    audit_slots: Arc<Semaphore>,
    /// One task per bulk phase still delivering. The caller does not own it:
    /// returning, or being dropped, leaves the task here until it finishes.
    audit_tasks: Mutex<Vec<JoinHandle<()>>>,
    /// Panic payloads already taken from a finished task and not yet resumed.
    /// Resuming one must not drop the rest.
    audit_panics: Mutex<Vec<Box<dyn Any + Send>>>,
    /// The next reap waits here, so a test can accept a record during that
    /// wait. The caller's count is already frozen. Production leaves this empty.
    #[cfg(test)]
    reap_hold: Mutex<Option<oneshot::Receiver<()>>>,
    /// Signalled when a test's reap hold is entered.
    #[cfg(test)]
    reap_reached: Notify,
}

/// Whether this phase resumes a bulk delivery task that already panicked.
enum ParkedPanic {
    /// `release` and `begin` surface it to their caller.
    Resume,
    /// An upload sweep leaves it parked. Awaiting it here would either reject
    /// a ticket the panic did not use, or drop the panic.
    LeaveParked,
}

/// Issues tickets, receives uploads under them, and releases holds. Clones
/// share one ticket book, so the socket that issues a ticket and the route
/// that redeems it agree on what is outstanding.
#[derive(Clone)]
pub struct AttachmentService {
    inner: Arc<Inner>,
}

impl AttachmentService {
    /// Whether the configured upload normalizer can prepare images.
    pub fn offers_images(&self, model: &ImageModel) -> bool {
        self.inner.normalizer.offers_images(model)
    }

    pub fn new(dependencies: AttachmentDependencies, limits: AttachmentLimits) -> Self {
        let AttachmentDependencies {
            store,
            audit,
            ownership,
            secrets,
            normalizer,
            clock,
        } = dependencies;
        // A phase with no slot would report every record lost and never hand
        // one over. One is the smallest admission that can attempt.
        let audit_admission = limits.audit_admission.max(1);
        Self {
            inner: Arc::new(Inner {
                store,
                audit,
                ownership,
                secrets,
                normalizer,
                clock,
                book: Mutex::new(TicketBook::new(limits.tickets)),
                uploads: Arc::new(Semaphore::new(limits.max_uploads)),
                normalizations: Semaphore::new(limits.max_normalizations),
                audit_admission,
                audit_slots: Arc::new(Semaphore::new(audit_admission)),
                audit_tasks: Mutex::new(Vec::new()),
                audit_panics: Mutex::new(Vec::new()),
                #[cfg(test)]
                reap_hold: Mutex::new(None),
                #[cfg(test)]
                reap_reached: Notify::new(),
                limits,
            }),
        }
    }

    /// A poisoned book is still a consistent book: every method on it either
    /// completes or changes nothing, so the tickets in it remain true.
    fn book(&self) -> MutexGuard<'_, TicketBook> {
        self.inner
            .book
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Give one record its own bounded delivery attempt. This is not a bulk
    /// phase, so it does not take an admission slot. Running out of time here
    /// abandons the wait. A durable write already started still finishes, and
    /// that write is outside the bulk cap.
    async fn audit(&self, record: AttachmentAuditRecord) -> AuditDelivery {
        match timeout(
            self.inner.limits.audit_deadline,
            self.inner.audit.record(record),
        )
        .await
        {
            Ok(Ok(())) => AuditDelivery::Recorded,
            Ok(Err(AuditUnavailable)) | Err(_) => AuditDelivery::Unavailable,
        }
    }

    /// Hand one phase's records to the sink. Each gets [`AttachmentLimits::audit_deadline`],
    /// taken only once a delivery slot is free. The service holds that permit
    /// until the deadline drops the wait and does not hand it to the sink, so a
    /// durable write that keeps running cannot take the next record's attempt.
    /// The caller waits at most [`AttachmentLimits::audit_budget`] and then
    /// returns how many were not yet acknowledged. The attempts keep going: an
    /// earlier timeout does not spend a later record's deadline, and the caller
    /// stopping — or being dropped — does not cancel them. A sink that answers
    /// after the caller has returned does not change the count. A refusal or a
    /// deadline is logged from the delivery task, so it stays visible when the
    /// caller is already gone. One record panicking does not skip the rest of
    /// the phase. `parked` says whether this caller resumes a delivery task
    /// that already panicked. `release` and `begin` do. An upload's sweep does
    /// not: `receive` would record that panic as an unresolved upload. The
    /// order is the bulk-audit table in `docs/design/artifact-sync.md`.
    async fn audit_all(&self, records: Vec<AttachmentAuditRecord>, parked: ParkedPanic) -> usize {
        let total = records.len();
        if total == 0 {
            // An earlier phase may have panicked after its caller left. Surface
            // that here too, when this phase has nothing of its own to hand over.
            // An upload sweep does not: receive would spend a ticket the panic
            // did not use, and awaiting the task would drop the panic.
            if matches!(parked, ParkedPanic::Resume) {
                self.reap_audit_tasks().await;
            }
            return 0;
        }
        let tally = Arc::new(Mutex::new(DeliveryTally::new()));
        let (finished_tx, finished_rx) = oneshot::channel();
        let audit = Arc::clone(&self.inner.audit);
        let slots = Arc::clone(&self.inner.audit_slots);
        let deadline = self.inner.limits.audit_deadline;
        let budget = self.inner.limits.audit_budget;
        let admission = self.inner.audit_admission;
        let tally_task = Arc::clone(&tally);
        let supervisor = tokio::spawn(async move {
            let mut pending = records.into_iter();
            let mut in_flight = FuturesUnordered::new();
            let mut panic_payload = None;
            loop {
                // Within this phase only. The semaphore is the cap shared with
                // other phases. Admitting the rest here would queue one blocked
                // future per record, which this task is not.
                while in_flight.len() < admission {
                    let Some(record) = pending.next() else {
                        break;
                    };
                    let audit = Arc::clone(&audit);
                    let slots = Arc::clone(&slots);
                    let tally_task = Arc::clone(&tally_task);
                    in_flight.push(
                        AssertUnwindSafe(async move {
                            // A closed semaphore has no slot to give. Do not call
                            // the sink: a call with no slot would be another write
                            // past the admission cap. The record stays unacknowledged.
                            let Ok(permit) = slots.acquire_owned().await else {
                                tracing::error!(
                                    "attachment bulk audit admission is closed; the record was not handed to the sink"
                                );
                                return;
                            };
                            // Held here, not by the sink. Dropping this wait at
                            // the deadline frees the permit while a write the
                            // sink already started can still finish.
                            let _admission = permit;
                            match timeout(deadline, audit.record(record)).await
                            {
                                Ok(Ok(())) => {
                                    tally_task
                                        .lock()
                                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                                        .acknowledge();
                                }
                                Ok(Err(_)) => {
                                    tracing::error!("attachment audit record was refused");
                                }
                                Err(_) => {
                                    tracing::error!(
                                        "attachment audit record was not acknowledged before its deadline"
                                    );
                                }
                            }
                        })
                        .catch_unwind(),
                    );
                }
                match in_flight.next().await {
                    None => break,
                    Some(Ok(())) => {}
                    Some(Err(payload)) => {
                        if panic_payload.is_none() {
                            panic_payload = Some(payload);
                        }
                    }
                }
            }
            if let Some(payload) = panic_payload {
                std::panic::resume_unwind(payload);
            }
            let _ = finished_tx.send(());
        });
        // The task owns this phase's records before an older panic is resumed,
        // so that panic cannot drop them on the way out. An upload leaves the
        // older task parked: awaiting it here is what receive would turn into
        // an unresolved rejection.
        self.park_audit_task(supervisor);
        if matches!(parked, ParkedPanic::Resume) {
            self.reap_audit_tasks().await;
        }
        // Waiting on the signal, not the task. Dropping this wait — the budget,
        // or the caller — leaves the task parked on the service.
        let _ = timeout(budget, finished_rx).await;
        // Taken under the same lock as acknowledge, before anything else here
        // can await. An accept that lands after the caller has stopped does not
        // change the count.
        let unacknowledged = total
            - tally
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .stop();
        if matches!(parked, ParkedPanic::Resume) {
            self.reap_audit_tasks().await;
        }
        unacknowledged
    }

    /// Test-only: close bulk admission so a release can prove a closed
    /// semaphore is not a reason to call the sink.
    #[cfg(test)]
    pub(crate) fn close_bulk_admission_for_test(&self) {
        self.inner.audit_slots.close();
    }

    /// Test-only: the next reap waits until the sender fires. The count is
    /// taken before that wait, so an accept during it must not move the count.
    #[cfg(test)]
    pub(crate) fn hold_the_next_reap_for_test(&self) -> oneshot::Sender<()> {
        let (sender, receiver) = oneshot::channel();
        *self
            .inner
            .reap_hold
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(receiver);
        sender
    }

    /// Test-only: fired once the reap hold above is entered.
    #[cfg(test)]
    pub(crate) fn reap_reached(&self) -> &Notify {
        &self.inner.reap_reached
    }

    fn park_audit_task(&self, task: JoinHandle<()>) {
        self.audit_tasks().push(task);
    }

    fn audit_tasks(&self) -> MutexGuard<'_, Vec<JoinHandle<()>>> {
        self.inner
            .audit_tasks
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn audit_panics(&self) -> MutexGuard<'_, Vec<Box<dyn Any + Send>>> {
        self.inner
            .audit_panics
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Surface one parked panic. Any other finished panic stays parked for the
    /// next `release` or `begin`. Dropping that payload would lose it: the
    /// unwind never returns to the rest of this loop. A task still handing
    /// records over stays parked.
    async fn reap_audit_tasks(&self) {
        // After the caller's count is frozen. A test holds this so an accept
        // can land during the reap; that accept must not change the count.
        #[cfg(test)]
        {
            let hold = self
                .inner
                .reap_hold
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .take();
            if let Some(hold) = hold {
                self.inner.reap_reached.notify_one();
                let _ = hold.await;
            }
        }
        let finished = {
            let mut tasks = self.audit_tasks();
            let mut running = Vec::new();
            let mut finished = Vec::new();
            for task in tasks.drain(..) {
                if task.is_finished() {
                    finished.push(task);
                } else {
                    running.push(task);
                }
            }
            *tasks = running;
            finished
        };
        let mut payloads = std::mem::take(&mut *self.audit_panics());
        for task in finished {
            if let Err(error) = task.await {
                if error.is_panic() {
                    payloads.push(error.into_panic());
                }
            }
        }
        if payloads.is_empty() {
            return;
        }
        let first = payloads.remove(0);
        if !payloads.is_empty() {
            self.audit_panics().extend(payloads);
        }
        std::panic::resume_unwind(first);
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        let tasks = std::mem::take(
            &mut *self
                .audit_tasks
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        );
        for task in tasks {
            task.abort();
        }
    }
}

impl AttachmentService {
    /// Remove every ticket whose time has passed and hand each expiry to the
    /// sink. The tickets are gone either way. Returns how many were not yet
    /// acknowledged when the caller stopped waiting. A later accept still
    /// writes the original record and does not change this count.
    async fn sweep_expired(&self, now_ms: u64, parked: ParkedPanic) -> usize {
        let expired = self.book().expire(now_ms);
        if expired.is_empty() {
            return self.audit_all(Vec::new(), parked).await;
        }
        let unacknowledged = self
            .audit_all(
                expired
                    .into_iter()
                    .map(|ticket| AttachmentAuditRecord::TicketExpired { ticket })
                    .collect(),
                parked,
            )
            .await;
        if unacknowledged != 0 {
            tracing::error!(
                unacknowledged,
                "expired upload tickets were removed before their audit records were acknowledged"
            );
        }
        unacknowledged
    }

    /// Answer `attachment.begin`: either the conversation already has this
    /// file, or here is a single-use ticket to upload it.
    ///
    /// Repeating the same request (caller, action identifier, conversation and
    /// file) does not add a ticket. It replaces the earlier one, which stops
    /// working; only a fingerprint of a secret is kept, so the earlier ticket
    /// could not be handed out again.
    pub async fn begin(
        &self,
        caller: AttachmentCaller,
        request: BeginUpload,
    ) -> Result<BeginOutcome, BeginError> {
        // Tickets whose time has passed leave the book first, on every begin,
        // whoever asks and whether or not the rest of the request is any good:
        // stale tickets must not be what fills the book. An expiry that was
        // not yet acknowledged fails this request visibly.
        let now_ms = self.inner.clock.unix_milliseconds();
        let unacknowledged = self.sweep_expired(now_ms, ParkedPanic::Resume).await;
        let upload = describe_upload(&caller, &request)?;
        if unacknowledged != 0 {
            return Err(BeginError::Audit);
        }
        let image_model = match self.owns(&caller, &upload.conversation_id).await? {
            Ownership::Owned(image_model) => image_model,
            Ownership::NotFound => return Err(BeginError::ConversationNotFound),
            Ownership::Deleted => return Err(BeginError::ConversationDeleted),
        };
        // An image nothing will ever be prepared from is refused here, before
        // a ticket for it exists. Issuing one would invite bytes to be
        // transferred, normalized and held that no message could ever name.
        let image_model = if upload.uploaded.media_type().is_image() {
            match image_model.filter(|model| self.offers_images(model)) {
                Some(model) => Some(model),
                None => return Err(BeginError::ImagesUnsupported),
            }
        } else {
            None
        };
        if let Some(hold) = self
            .inner
            .store
            .find_upload(
                &caller.organization_id,
                &upload.conversation_id,
                &upload.uploaded,
            )
            .await
            .map_err(|_| BeginError::Storage)?
            // A published file is kept as it was published, never as an
            // upload is (normalized): it does not stand for one.
            .filter(|hold| hold.lease().is_none())
        {
            return Ok(BeginOutcome::Stored(hold.stored().clone()));
        }
        self.issue_and_record(caller.organization_id, upload, image_model, now_ms)
            .await
    }

    /// Whether this conversation exists and belongs to this caller. Another
    /// owner's conversation and one that does not exist are the same answer.
    async fn owns(
        &self,
        caller: &AttachmentCaller,
        conversation_id: &ConversationId,
    ) -> Result<Ownership, BeginError> {
        self.inner
            .ownership
            .owns(
                &caller.organization_id,
                &caller.principal_id,
                conversation_id,
            )
            .await
            .map_err(|_| BeginError::Unavailable)
    }

    /// Make one single-use ticket, put it in the book, and record it before it
    /// leaves this process. A ticket is permission for a verified caller to
    /// write into a conversation, so both the issuance and any replacement it
    /// caused are attempted; unrecorded, the ticket is taken back, which undoes
    /// nothing anyone could have relied on because nobody has seen its secret.
    async fn issue_and_record(
        &self,
        organization_id: OrganizationId,
        upload: DescribedUpload,
        image_model: Option<ImageModel>,
        now_ms: u64,
    ) -> Result<BeginOutcome, BeginError> {
        let secret = TicketSecret::from_bytes(
            self.inner
                .secrets
                .fresh()
                .map_err(|_| BeginError::Unavailable)?,
        );
        let lifetime = TicketLifetime::starting(now_ms).map_err(|_| BeginError::Unavailable)?;
        let ticket = UploadTicket::new(
            organization_id,
            upload.conversation_id,
            upload.uploaded,
            upload.initiator,
            lifetime,
        )
        .fitting(image_model);
        let issued = self
            .book()
            .issue(secret.fingerprint(), ticket.clone())
            .map_err(|_| BeginError::Capacity)?;
        let mut recorded = true;
        if let Some(replaced) = issued.replaced {
            recorded &= self
                .audit(AttachmentAuditRecord::TicketReplaced { ticket: replaced })
                .await
                == AuditDelivery::Recorded;
        }
        recorded &= self
            .audit(AttachmentAuditRecord::TicketIssued { ticket })
            .await
            == AuditDelivery::Recorded;
        if !recorded {
            self.book().withdraw_unissued(&secret.fingerprint());
            return Err(BeginError::Audit);
        }
        Ok(BeginOutcome::UploadRequired {
            ticket: secret,
            expires_at_ms: lifetime.expires_at_ms(),
        })
    }

    /// Receive one upload under `presented`. On success the result is the file
    /// the conversation now keeps, which is what a message must refer to: for
    /// an image it is the normalized image, not the bytes that were sent.
    ///
    /// The ticket is used up the moment it is found, whatever happens next.
    /// The work runs in its own task, so a caller that goes away cannot take
    /// the evidence of a used ticket with it.
    pub async fn receive(
        &self,
        presented: &str,
        declared_length: Option<u64>,
        body: Box<dyn UploadBody>,
    ) -> Result<Attachment, UploadError> {
        let secret = TicketSecret::parse(presented).ok_or(UploadError::TicketInvalid)?;
        let permit = self
            .inner
            .uploads
            .clone()
            .try_acquire_owned()
            .map_err(|_| UploadError::Busy)?;
        // The ticket leaves the book here rather than inside the task, so that
        // whatever becomes of that task this gateway still knows which ticket
        // was used up and can say so.
        let now_ms = self.inner.clock.unix_milliseconds();
        let redemption = self.book().redeem(&secret.fingerprint(), now_ms);
        let used = match &redemption {
            Redemption::Usable(ticket) | Redemption::Expired(ticket) => Some(ticket.clone()),
            Redemption::Unknown => None,
        };
        let pending: Arc<PendingHold> = Arc::default();
        let service = self.clone();
        let written = pending.clone();
        let work = tokio::spawn(async move {
            let _permit = permit;
            service
                .redeem(redemption, now_ms, declared_length, body, &written)
                .await
        });
        match work.await {
            Ok(outcome) => outcome,
            Err(_) => self.unresolved(used, &pending).await,
        }
    }

    /// The work of one upload stopped without an answer. What it had already
    /// done is still this gateway's to account for: a pending or kept hold it left is
    /// taken back by its own claim and no other, and the ticket it used up is
    /// recorded as used without a hold, for the reason that actually applies.
    async fn unresolved(
        &self,
        used: Option<UploadTicket>,
        pending: &PendingHold,
    ) -> Result<Attachment, UploadError> {
        if let Some((hold, claim)) = written_hold(pending) {
            self.take_back(&hold, &claim, RevertCause::UploadUnresolved)
                .await;
        }
        match used {
            Some(ticket) => {
                tracing::error!(
                    conversation_id = %ticket.conversation_id(),
                    "an upload's own work stopped without an answer"
                );
                Err(self.reject(ticket, UploadRejection::Unresolved).await)
            }
            // Nothing left the book, so nothing was used up and there is nobody
            // to attribute anything to: the presented secret matched no ticket.
            None => Err(UploadError::TicketInvalid),
        }
    }

    async fn redeem(
        &self,
        redemption: Redemption,
        now_ms: u64,
        declared_length: Option<u64>,
        body: Box<dyn UploadBody>,
        pending: &PendingHold,
    ) -> Result<Attachment, UploadError> {
        // An expired ticket is refused and recorded as itself, before the
        // sweep that would otherwise account for it as nobody's doing.
        let expired = match &redemption {
            Redemption::Expired(ticket) => Some(
                self.audit(AttachmentAuditRecord::TicketExpired {
                    ticket: ticket.clone(),
                })
                .await,
            ),
            Redemption::Usable(_) | Redemption::Unknown => None,
        };
        // Every upload also clears out the tickets nobody came back for, so
        // stale tickets cannot fill the book while nobody begins anything. The
        // sweep's count is how many expiries were not yet acknowledged. It is
        // logged and does not fail an upload that had nothing to do with those
        // tickets. This upload's own record does not take a bulk slot. The
        // sweep also does not resume a parked bulk panic: this task is what
        // receive turns into an unresolved rejection when it panics.
        self.sweep_expired(now_ms, ParkedPanic::LeaveParked).await;
        let ticket = match (redemption, expired) {
            (Redemption::Usable(ticket), _) => ticket,
            (_, Some(evidence)) => return Err(UploadError::TicketExpired { evidence }),
            (_, None) => return Err(UploadError::TicketInvalid),
        };
        let (staged, hold) = match self.transfer(&ticket, declared_length, body).await {
            Ok(kept) => kept,
            Err(reason) => return Err(self.reject(ticket, reason).await),
        };
        match staged.keep(hold.clone()).await {
            Err(StoreUnavailable) => Err(self
                .reject(ticket, UploadRejection::StorageUnavailable)
                .await),
            // The conversation keeps this file already. Nothing was written, so
            // the record says the file was already held rather than claiming a
            // hold was created.
            Ok(Kept::Existing(existing)) => {
                let stored = existing.stored().clone();
                let record = AttachmentAuditRecord::AlreadyHeld {
                    ticket,
                    hold: *existing,
                };
                match self.audit(record).await {
                    AuditDelivery::Recorded => Ok(stored),
                    // The hold that was already there is untouched: nothing was
                    // written and nothing was taken back. Only this arrival at
                    // it is missing, which is enough to refuse the upload.
                    AuditDelivery::Unavailable => Err(UploadError::AuditUnavailable),
                }
            }
            Ok(Kept::Pending(claim)) => self.record_then_confirm(hold, claim, None, pending).await,
        }
    }

    /// The one owner of a hold's creation. The hold is written pending, which
    /// nothing can use; its creation is recorded; only then is it made usable.
    /// Whatever goes wrong, this upload takes back its own pending hold and no
    /// other, and a creation that may have reached the trail is followed by a
    /// record saying the hold did not last.
    ///
    /// The hold is left in `pending` for as long as this upload owns it, so
    /// that work stopping here without an answer does not strand it.
    async fn record_then_confirm(
        &self,
        hold: Hold,
        claim: HoldClaim,
        recorded: Option<PublishRecord>,
        pending: &PendingHold,
    ) -> Result<Attachment, UploadError> {
        *lock(pending) = Some((hold.clone(), claim.clone()));
        let settled = self.settle(hold, claim, recorded).await;
        *lock(pending) = None;
        settled
    }

    /// `recorded`, for a published file, is asked once the hold is usable:
    /// the conversation's record of it is what says it may stay.
    async fn settle(
        &self,
        hold: Hold,
        claim: HoldClaim,
        recorded: Option<PublishRecord>,
    ) -> Result<Attachment, UploadError> {
        let created = AttachmentAuditRecord::HoldCreated { hold: hold.clone() };
        if self.audit(created).await == AuditDelivery::Unavailable {
            self.take_back(&hold, &claim, RevertCause::AuditUnconfirmed)
                .await;
            return Err(UploadError::AuditUnavailable);
        }
        // Asked again now that the hold is written. A delete writes its
        // tombstone before it lets go of the conversation's holds, so either
        // this sees the tombstone, or the hold was written before the release
        // that removes it: an upload still transferring when its conversation
        // was deleted cannot leave a hold under it
        // (`an_upload_finishing_after_its_conversation_was_deleted_keeps_nothing`).
        match self
            .inner
            .ownership
            .owns(
                hold.organization_id(),
                hold.uploaded_by().principal_id(),
                hold.conversation_id(),
            )
            .await
        {
            Ok(Ownership::Owned(_)) => {}
            Ok(Ownership::Deleted) => {
                self.take_back(&hold, &claim, RevertCause::ConversationDeleted)
                    .await;
                return Err(UploadError::NotKept);
            }
            // Not a deletion: nothing says one happened, so the record says
            // what was found instead (`an_upload_whose_conversation_is_no_longer_found_is_reverted_as_not_found`).
            Ok(Ownership::NotFound) => {
                self.take_back(&hold, &claim, RevertCause::ConversationNotFound)
                    .await;
                return Err(UploadError::NotKept);
            }
            Err(OwnershipUnavailable) => return Err(self.not_confirmed(&hold, &claim).await),
        }
        match self.inner.store.confirm(&hold, &claim).await {
            Ok(Confirmation::Confirmed | Confirmation::AlreadyKept) => {
                // Recorded only once it is held, so the conversation never
                // names a file it does not hold; one it would not record is
                // taken back, kept for no longer than this.
                let refused = match recorded {
                    Some(recorded) => !recorded().await,
                    None => false,
                };
                if refused {
                    self.take_back(&hold, &claim, RevertCause::NotRecorded)
                        .await;
                    return Err(UploadError::NotKept);
                }
                Ok(hold.stored().clone())
            }
            Ok(Confirmation::Gone) => {
                // Its conversation let go of its files meanwhile, or an upload
                // of the same file that had taken this hold over took it back.
                // Either way the creation on record did not last.
                let reverted = AttachmentAuditRecord::HoldReverted {
                    hold,
                    cause: RevertCause::RemovedBeforeUsable,
                    was: RetiredFrom::Pending,
                };
                if self.audit(reverted).await == AuditDelivery::Unavailable {
                    tracing::error!("a hold removed before it was usable went unrecorded");
                }
                Err(UploadError::NotKept)
            }
            Err(StoreUnavailable) => Err(self.not_confirmed(&hold, &claim).await),
        }
    }

    /// The hold could not be made usable, or whether its conversation may
    /// still keep it could not be asked: take it back, and say how far that
    /// got.
    async fn not_confirmed(&self, hold: &Hold, claim: &HoldClaim) -> UploadError {
        match self
            .take_back(hold, claim, RevertCause::ConfirmationFailed)
            .await
        {
            TakenBack::Retired => UploadError::Rejected {
                reason: UploadRejection::StorageUnavailable,
                evidence: AuditDelivery::Recorded,
            },
            TakenBack::CleanupIncomplete(evidence) => UploadError::Rejected {
                reason: UploadRejection::StorageUnavailable,
                evidence,
            },
            TakenBack::RetiredUnrecorded | TakenBack::Stranded => UploadError::Rejected {
                reason: UploadRejection::StorageUnavailable,
                evidence: AuditDelivery::Unavailable,
            },
            // The hold is not this upload's any more, so this upload
            // neither kept it nor has anything of its own to undo.
            // Whoever owns it now records that for itself.
            TakenBack::NothingLeft => UploadError::NotKept,
        }
    }

    /// Take back this claim's pending or kept hold and say what became of it. Each
    /// answer is a different thing to say about the hold, and none of them is
    /// evidence that some other upload's record reached the sink.
    async fn take_back(&self, hold: &Hold, claim: &HoldClaim, cause: RevertCause) -> TakenBack {
        match self.inner.store.discard(hold, claim, cause).await {
            Ok(outcome @ (Discard::Discarded { was } | Discard::CleanupIncomplete { was })) => {
                // Attempted with its own bound even when the sink just failed:
                // that failure may have been a late success.
                let reverted = AttachmentAuditRecord::HoldReverted {
                    hold: hold.clone(),
                    cause,
                    was,
                };
                let evidence = self.audit(reverted).await;
                if matches!(outcome, Discard::CleanupIncomplete { .. }) {
                    tracing::error!(stored = %hold.stored().digest(), ?evidence, "hold retired but blob cleanup did not complete");
                    TakenBack::CleanupIncomplete(evidence)
                } else if evidence == AuditDelivery::Recorded {
                    TakenBack::Retired
                } else {
                    tracing::error!(
                        stored = %hold.stored().digest(),
                        "a hold was taken back without audit evidence"
                    );
                    TakenBack::RetiredUnrecorded
                }
            }
            // Another upload owns the hold now, or a release removed it; each
            // of those records itself. Nothing of this claim is left to undo,
            // and this upload wrote nothing that is missing from the trail.
            Ok(Discard::NotMine) => TakenBack::NothingLeft,
            Err(StoreUnavailable) => {
                tracing::error!(
                    stored = %hold.stored().digest(),
                    "a pending hold could not be taken back"
                );
                TakenBack::Stranded
            }
        }
    }

    async fn reject(&self, ticket: UploadTicket, reason: UploadRejection) -> UploadError {
        let evidence = self
            .audit(AttachmentAuditRecord::UploadRejected { ticket, reason })
            .await;
        UploadError::Rejected { reason, evidence }
    }

    /// Bring the body to durable temporary storage, verify it is the file the
    /// ticket described, and produce what will be kept: the same bytes, or for
    /// an image its normalized form staged under its own digest.
    async fn transfer(
        &self,
        ticket: &UploadTicket,
        declared_length: Option<u64>,
        mut body: Box<dyn UploadBody>,
    ) -> Result<(Box<dyn StagedUpload>, Hold), UploadRejection> {
        let uploaded = ticket.attachment();
        if declared_length.is_some_and(|length| length != uploaded.size()) {
            return Err(UploadRejection::SizeMismatch);
        }
        let store = &self.inner.store;
        let unavailable = |_| UploadRejection::StorageUnavailable;
        let mut staged = store.stage().await.map_err(unavailable)?;
        // The deadline covers the transfer, which a caller can stall. What
        // follows is local work the gateway itself bounds.
        let received = timeout(
            self.inner.limits.upload_deadline,
            Self::stream(ticket, staged.as_mut(), body.as_mut()),
        )
        .await
        .map_err(|_| UploadRejection::UploadTimeout)??;
        drop(body);
        ticket
            .check_received(received.size, received.digest)
            .map_err(|mismatch| match mismatch {
                UploadMismatch::Size => UploadRejection::SizeMismatch,
                UploadMismatch::Digest => UploadRejection::DigestMismatch,
            })?;
        let (staged, stored) = if uploaded.media_type().is_image() {
            let model = ticket
                .image_model()
                .ok_or(UploadRejection::ImageInputUnsupported)?;
            self.fit_image(model, staged).await?
        } else {
            (staged, uploaded.clone())
        };
        // The normalizer is outside code. What it answered is kept only if it
        // is an image a message can name: the hold's own rule decides, so a
        // result of another type, or over a message's per-image size, is a
        // failed normalization and not a file nothing could ever refer to.
        let hold = Hold::from_upload(ticket, stored, self.inner.clock.unix_milliseconds())
            .ok_or(UploadRejection::NormalizationFailed)?;
        Ok((staged, hold))
    }

    /// Bring a verified image to the form the conversation will keep, staged
    /// under its own digest.
    ///
    /// Normalizing needs the whole image at once, and its pixels. It is read
    /// only here, after the bytes proved to be the file the ticket described,
    /// and only as many are in memory together as the permit allows; the rest
    /// wait where they are, already safe on disk.
    async fn fit_image(
        &self,
        model: &ImageModel,
        mut staged: Box<dyn StagedUpload>,
    ) -> Result<(Box<dyn StagedUpload>, Attachment), UploadRejection> {
        let unavailable = |_| UploadRejection::StorageUnavailable;
        let _normalizing = self
            .inner
            .normalizations
            .acquire()
            .await
            .map_err(|_| UploadRejection::NormalizationFailed)?;
        let original = staged.read().await.map_err(unavailable)?;
        drop(staged);
        let normalized = self
            .inner
            .normalizer
            .normalize(model, original)
            .await
            .map_err(|error| match error {
                NormalizeError::NotOffered => UploadRejection::ImageInputUnsupported,
                NormalizeError::Unsupported => UploadRejection::UnsupportedImage,
                NormalizeError::TooLarge => UploadRejection::ImageTooLarge,
                NormalizeError::Failed => UploadRejection::NormalizationFailed,
            })?;
        let media_type = MediaType::parse(&normalized.media_type)
            .map_err(|_| UploadRejection::NormalizationFailed)?;
        let mut kept = self.inner.store.stage().await.map_err(unavailable)?;
        kept.write(normalized.bytes).await.map_err(unavailable)?;
        let written = kept.finish().await.map_err(unavailable)?;
        let stored = Attachment::new(written.digest, media_type, written.size)
            .map_err(|_| UploadRejection::NormalizationFailed)?;
        Ok((kept, stored))
    }

    async fn stream(
        ticket: &UploadTicket,
        staged: &mut dyn StagedUpload,
        body: &mut dyn UploadBody,
    ) -> Result<ReceivedBytes, UploadRejection> {
        let mut received = 0_u64;
        while let Some(chunk) = body
            .next()
            .await
            .map_err(|_| UploadRejection::UploadInterrupted)?
        {
            received = received.saturating_add(chunk.len() as u64);
            if ticket.is_exceeded_by(received) {
                return Err(UploadRejection::SizeMismatch);
            }
            staged
                .write(chunk)
                .await
                .map_err(|_| UploadRejection::StorageUnavailable)?;
        }
        staged
            .finish()
            .await
            .map_err(|_| UploadRejection::StorageUnavailable)
    }

    /// Keep a file an environment published under a lease, reading `body`
    /// only when the conversation does not already keep exactly that file.
    /// The bytes are staged and must be exactly the size and digest the
    /// environment offered; only then is a hold written, pending, its
    /// creation recorded with the lease as cause, and the hold made usable:
    /// the one creation order every hold has. Then `recorded` is asked, and
    /// a file the conversation would not record is taken back, so a file
    /// is kept only while its conversation names it, and named only once
    /// held. A transfer that breaks or differs leaves nothing visible, and
    /// its refusal is audited.
    ///
    /// The work runs in its own task, so a caller that goes away cannot take
    /// a half-written hold's evidence with it.
    pub async fn keep_published(
        &self,
        published: PublishedFile,
        body: Box<dyn UploadBody>,
        recorded: PublishRecord,
    ) -> Result<PublishKept, UploadError> {
        let published = published.offered_at(self.inner.clock.unix_milliseconds());
        let existing = self
            .inner
            .store
            .find_upload(
                published.organization_id(),
                published.conversation_id(),
                published.file(),
            )
            .await;
        // Already kept only when what the conversation keeps is these very
        // bytes: an upload kept normalized does not hold what was published.
        let existing = existing.map(|found| found.filter(|hold| hold.stored() == published.file()));
        match existing {
            Ok(Some(hold)) => return self.already_published(published, hold, recorded).await,
            Ok(None) => {}
            Err(StoreUnavailable) => {
                return Err(self
                    .reject_published(published, UploadRejection::StorageUnavailable)
                    .await)
            }
        }
        let permit = self
            .inner
            .uploads
            .clone()
            .try_acquire_owned()
            .map_err(|_| UploadError::Busy)?;
        let pending: Arc<PendingHold> = Arc::default();
        let service = self.clone();
        let written = pending.clone();
        let offer = published.clone();
        let work = tokio::spawn(async move {
            let _permit = permit;
            service
                .receive_published(offer, body, recorded, &written)
                .await
        });
        match work.await {
            Ok(outcome) => outcome,
            Err(_) => {
                if let Some((hold, claim)) = written_hold(&pending) {
                    self.take_back(&hold, &claim, RevertCause::UploadUnresolved)
                        .await;
                }
                Err(self
                    .reject_published(published, UploadRejection::Unresolved)
                    .await)
            }
        }
    }

    async fn receive_published(
        &self,
        published: PublishedFile,
        mut body: Box<dyn UploadBody>,
        recorded: PublishRecord,
        pending: &PendingHold,
    ) -> Result<PublishKept, UploadError> {
        let file = published.file().clone();
        let unavailable = |_| UploadRejection::StorageUnavailable;
        let staged = async {
            let mut staged = self.inner.store.stage().await.map_err(unavailable)?;
            let received = timeout(
                self.inner.limits.publish_deadline,
                Self::stream_exactly(&file, staged.as_mut(), body.as_mut()),
            )
            .await
            .map_err(|_| UploadRejection::UploadTimeout)??;
            if received.size != file.size() {
                return Err(UploadRejection::SizeMismatch);
            }
            if received.digest != file.digest() {
                return Err(UploadRejection::DigestMismatch);
            }
            Ok(staged)
        }
        .await;
        drop(body);
        let staged = match staged {
            Ok(staged) => staged,
            Err(reason) => return Err(self.reject_published(published, reason).await),
        };
        let Some(hold) = Hold::published(
            published.organization_id().clone(),
            published.conversation_id().clone(),
            file,
            published.caller().clone(),
            published.lease(),
            published.offered_at_ms(),
            self.inner.clock.unix_milliseconds(),
        ) else {
            return Err(self
                .reject_published(published, UploadRejection::StorageUnavailable)
                .await);
        };
        match staged.keep(hold.clone()).await {
            Err(StoreUnavailable) => Err(self
                .reject_published(published, UploadRejection::StorageUnavailable)
                .await),
            Ok(Kept::Existing(existing)) => {
                self.already_published(published, *existing, recorded).await
            }
            Ok(Kept::Pending(claim)) => self
                .record_then_confirm(hold, claim, Some(recorded), pending)
                .await
                .map(PublishKept::Held),
        }
    }

    /// The conversation already keeps exactly the published file: the
    /// publish's finding audited, then recorded under this lease too, it is
    /// already held. Audited first, so a finding that could not be audited
    /// leaves no record, and one the conversation would not record is still
    /// a true finding.
    async fn already_published(
        &self,
        published: PublishedFile,
        hold: Hold,
        recorded: PublishRecord,
    ) -> Result<PublishKept, UploadError> {
        let stored = hold.stored().clone();
        let record = AttachmentAuditRecord::AlreadyPublished { published, hold };
        if self.audit(record).await == AuditDelivery::Unavailable {
            return Err(UploadError::AuditUnavailable);
        }
        match recorded().await {
            true => Ok(PublishKept::AlreadyHeld(stored)),
            false => Err(UploadError::NotKept),
        }
    }

    /// Stream `body` into `staged`, refusing it as soon as it runs longer
    /// than `file` said.
    async fn stream_exactly(
        file: &Attachment,
        staged: &mut dyn StagedUpload,
        body: &mut dyn UploadBody,
    ) -> Result<ReceivedBytes, UploadRejection> {
        let mut received = 0_u64;
        while let Some(chunk) = body
            .next()
            .await
            .map_err(|_| UploadRejection::UploadInterrupted)?
        {
            received = received.saturating_add(chunk.len() as u64);
            if received > file.size() {
                return Err(UploadRejection::SizeMismatch);
            }
            staged
                .write(chunk)
                .await
                .map_err(|_| UploadRejection::StorageUnavailable)?;
        }
        staged
            .finish()
            .await
            .map_err(|_| UploadRejection::StorageUnavailable)
    }

    async fn reject_published(
        &self,
        published: PublishedFile,
        reason: UploadRejection,
    ) -> UploadError {
        let evidence = self
            .audit(AttachmentAuditRecord::PublishRejected { published, reason })
            .await;
        UploadError::Rejected { reason, evidence }
    }

    /// Whether the conversation keeps exactly this stored file.
    /// Whether the conversation's hold on exactly `stored` still stands,
    /// kept or still pending, so a record made now names bytes it holds.
    pub async fn hold_stands(
        &self,
        organization_id: &OrganizationId,
        conversation_id: &ConversationId,
        stored: &Attachment,
    ) -> Result<bool, StoreUnavailable> {
        self.inner
            .store
            .stands(organization_id, conversation_id, stored)
            .await
    }

    pub async fn holds(
        &self,
        organization_id: &OrganizationId,
        conversation_id: &ConversationId,
        stored: &Attachment,
    ) -> Result<bool, StoreUnavailable> {
        self.inner
            .store
            .holds(organization_id, conversation_id, stored)
            .await
    }

    /// Let go of everything one conversation holds, and of the uploads it had
    /// been permitted and not begun. Every ticket and hold is tried and every
    /// transition that happened is recorded; what could not be completed is
    /// reported afterwards, and never stops the rest.
    ///
    /// Who is letting go is settled before anything is touched. A caller that
    /// cannot be written down changes nothing here.
    pub async fn release(&self, request: ReleaseRequest) -> Result<(), ReleaseError> {
        self.release_holds(request, ReleaseScope::AllBut(&[]))
            .await
            .map(|_| ())
    }

    pub async fn release_all_but(
        &self,
        request: ReleaseRequest,
        kept: &[Attachment],
    ) -> Result<(), ReleaseError> {
        self.release_holds(request, ReleaseScope::AllBut(kept))
            .await
            .map(|_| ())
    }

    /// Let go of the one hold the conversation has on `file`, as
    /// [`Self::release`] does for all of them, and erase its bytes when no
    /// other hold remains on them. Whether a hold was let go.
    pub async fn release_file(
        &self,
        request: ReleaseRequest,
        file: &Attachment,
    ) -> Result<bool, ReleaseError> {
        self.release_holds(request, ReleaseScope::Only(file)).await
    }

    async fn release_holds(
        &self,
        request: ReleaseRequest,
        scope: ReleaseScope<'_>,
    ) -> Result<bool, ReleaseError> {
        let caller = Caller::new(
            request.principal_id,
            &request.surface_id,
            &request.correlation_id,
        )
        .map_err(|_| ReleaseError::Unattributable)?;
        let release = ReleaseEvidence {
            cause: request.cause,
            caller,
            requested_at_ms: self.inner.clock.unix_milliseconds(),
        };
        // Tickets go first, so an upload that has not begun cannot begin after
        // the holds are gone.
        let withdrawn = match scope {
            ReleaseScope::AllBut(_) => self
                .book()
                .withdraw(&request.organization_id, &request.conversation_id),
            ReleaseScope::Only(_) => Vec::new(),
        };
        // Without a report there is nothing to record about holds. The
        // withdrawn tickets are still gone, and still accounted for below.
        let report = self
            .inner
            .store
            .release(
                &request.organization_id,
                &request.conversation_id,
                scope,
                &release,
            )
            .await
            .ok()
            .filter(|report| {
                report.agrees_with(&request.organization_id, &request.conversation_id)
            });
        let storage_failures = report.as_ref().map_or(1, |report| report.failures);
        let ours = RetirementEvidence::Release(release.clone());
        let released = report.as_ref().is_some_and(|report| {
            report
                .retired
                .iter()
                .any(|retired| retired.evidence() == &ours && scope.covers(retired.hold().stored()))
        });
        let mut records: Vec<_> = withdrawn
            .into_iter()
            .map(|ticket| AttachmentAuditRecord::TicketWithdrawn {
                ticket,
                release: release.clone(),
            })
            .collect();
        if let Some(report) = report {
            records.extend(report.retired.into_iter().map(|retired| {
                let (hold, was, evidence) = retired.into_parts();
                match evidence {
                    RetirementEvidence::Release(release) => AttachmentAuditRecord::HoldReleased {
                        hold,
                        was: was.into(),
                        release,
                    },
                    RetirementEvidence::RevertedUpload { cause, .. } => {
                        AttachmentAuditRecord::HoldReverted { hold, was, cause }
                    }
                }
            }));
            records.extend(
                report
                    .removed
                    .into_iter()
                    .map(|removed| AttachmentAuditRecord::BlobRemoved { removed }),
            );
        }
        // Cleanup is already done. The caller waits at most the phase budget;
        // every record is still attempted for its own deadline.
        let audit_failures = self.audit_all(records, ParkedPanic::Resume).await;
        if storage_failures == 0 && audit_failures == 0 {
            return Ok(released);
        }
        tracing::error!(
            conversation_id = %request.conversation_id,
            storage_failures,
            audit_failures,
            "releasing a conversation's attachments did not complete"
        );
        Err(ReleaseError::Incomplete {
            storage_failures,
            audit_failures,
        })
    }
}

/// A hold one upload has written and has not finished with. Its own work
/// clears it; whoever was waiting on that work reads it when the work stops
/// without an answer, and takes the hold back by this claim and no other.
type PendingHold = Mutex<Option<(Hold, HoldClaim)>>;

/// A pending hold is a fact about the store, not about the lock that guards
/// it, so a panic elsewhere never makes it unreadable.
fn lock(pending: &PendingHold) -> MutexGuard<'_, Option<(Hold, HoldClaim)>> {
    pending
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn written_hold(pending: &PendingHold) -> Option<(Hold, HoldClaim)> {
    lock(pending).take()
}

/// What became of a pending or kept hold its own upload tried to take back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TakenBack {
    /// Retired by this upload, with cleanup completed and evidence recorded.
    Retired,
    /// Retired by this upload; its audit write was not acknowledged.
    RetiredUnrecorded,
    /// Retirement succeeded; cleanup did not. Keep the independent audit result.
    CleanupIncomplete(AuditDelivery),
    /// Nothing of this claim was left: another upload of the same file owns
    /// the hold now, or a release removed it. Each of those records itself,
    /// and this upload wrote nothing that is missing from the trail.
    NothingLeft,
    /// Retirement was not confirmed. No successful state or byte cleanup is inferred.
    Stranded,
}

/// One `attachment.begin` as this context understands it: a conversation, the
/// file, and the verified caller every later record of it will name.
struct DescribedUpload {
    conversation_id: ConversationId,
    uploaded: Attachment,
    initiator: Caller,
}

/// Read one submitted request, before anything is looked up or changed.
fn describe_upload(
    caller: &AttachmentCaller,
    request: &BeginUpload,
) -> Result<DescribedUpload, BeginError> {
    Ok(DescribedUpload {
        conversation_id: ConversationId::new(&request.conversation_id)
            .map_err(|_| BeginError::InvalidRequest)?,
        uploaded: Attachment::new(
            Sha256Digest::parse(&request.digest).map_err(|_| BeginError::InvalidRequest)?,
            MediaType::parse(&request.media_type).map_err(|_| BeginError::InvalidRequest)?,
            request.size,
        )
        .map_err(|_| BeginError::InvalidRequest)?,
        initiator: Caller::new(
            caller.principal_id.clone(),
            &caller.surface_id,
            &request.request_id,
        )
        .map_err(|_| BeginError::InvalidRequest)?,
    })
}

#[cfg(test)]
mod delivery_tally_tests {
    use super::DeliveryTally;

    #[test]
    fn an_accept_while_the_caller_is_waiting_is_counted() {
        let mut tally = DeliveryTally::new();
        tally.acknowledge();
        assert_eq!(tally.stop(), 1);
    }

    #[test]
    fn a_late_accept_after_the_caller_stops_does_not_change_the_count() {
        let mut tally = DeliveryTally::new();
        assert_eq!(tally.stop(), 0);
        tally.acknowledge();
        assert_eq!(tally.stop(), 0);
    }
}
