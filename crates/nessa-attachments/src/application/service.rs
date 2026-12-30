use super::{
    AttachmentAudit, AttachmentAuditRecord, AttachmentStore, AuditDelivery, AuditUnavailable,
    BeginError, Confirmation, ConversationOwnership, Discard, HoldClaim, ImageNormalizer, Kept,
    NormalizeError, Ownership, OwnershipUnavailable, ReceivedBytes, ReleaseCause, ReleaseError,
    ReleaseEvidence, ReleaseScope, RetirementEvidence, RevertCause, StagedUpload, StoreUnavailable,
    TicketSecret, TicketSecrets, UploadBody, UploadError, UploadRejection,
};
use crate::domain::{
    Attachment, Caller, Hold, ImageModel, MediaType, Redemption, RetiredFrom, TicketBook,
    TicketLifetime, TicketLimits, UploadMismatch, UploadTicket,
};
use futures_util::future::FutureExt;
use futures_util::stream::{FuturesUnordered, StreamExt};
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_auth_ports::{
    application::ports::Clock,
    domain::{OrganizationId, PrincipalId},
};
use nessa_conversation_core::ConversationId;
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

const _: () = assert!(Caller::MAX_BYTES == ActionContext::MAX_IDENTITY_BYTES);
const _: () = assert!(nessa_types::leases::MAX_PUBLISHED_FILE_BYTES == Attachment::MAX_BYTES);

#[derive(Clone, Debug)]
pub struct AttachmentCaller {
    pub organization_id: OrganizationId,
    pub principal_id: PrincipalId,
    pub surface_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct TicketSession {
    pub(crate) organization_id: OrganizationId,
    pub(crate) principal_id: PrincipalId,
    pub(crate) surface_id: Box<str>,
}

#[derive(Clone, Debug)]
pub struct BeginUpload {
    pub conversation_id: String,
    pub request_id: String,
    pub digest: String,
    pub media_type: String,
    pub size: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum BeginOutcome {
    Stored(Attachment),
    UploadRequired {
        ticket: TicketSecret,
        expires_at_ms: u64,
    },
}

#[derive(Clone, Debug)]
pub struct ReleaseRequest {
    pub organization_id: OrganizationId,
    pub conversation_id: ConversationId,
    pub cause: ReleaseCause,
    pub principal_id: PrincipalId,
    pub surface_id: String,
    pub correlation_id: String,
}

#[derive(Clone, Copy, Debug)]
pub struct AttachmentLimits {
    pub tickets: TicketLimits,
    pub max_uploads: usize,
    pub max_normalizations: usize,
    pub upload_deadline: Duration,
    pub audit_deadline: Duration,
    pub audit_budget: Duration,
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
            audit_deadline: Duration::from_secs(5),
            audit_budget: Duration::from_secs(30),
            audit_admission: 1,
        }
    }
}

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
    audit_admission: usize,
    audit_slots: Arc<Semaphore>,
    audit_tasks: Mutex<Vec<JoinHandle<()>>>,
    audit_panics: Mutex<Vec<Box<dyn Any + Send>>>,
    #[cfg(test)]
    reap_hold: Mutex<Option<oneshot::Receiver<()>>>,
    #[cfg(test)]
    reap_reached: Notify,
}

enum ParkedPanic {
    Resume,
    LeaveParked,
}

#[derive(Clone)]
pub struct AttachmentService {
    inner: Arc<Inner>,
}

impl AttachmentService {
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

    fn book(&self) -> MutexGuard<'_, TicketBook> {
        self.inner
            .book
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn peek_ticket_session(&self, secret: &TicketSecret) -> Option<TicketSession> {
        let book = self.book();
        let ticket = book.peek(&secret.fingerprint())?;
        Some(TicketSession {
            organization_id: ticket.organization_id().clone(),
            principal_id: ticket.caller().principal_id().clone(),
            surface_id: ticket.caller().surface_id().into(),
        })
    }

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

    async fn audit_all(&self, records: Vec<AttachmentAuditRecord>, parked: ParkedPanic) -> usize {
        let total = records.len();
        if total == 0 {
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
        let supervisor = nessa_telemetry::spawn(async move {
            let mut pending = records.into_iter();
            let mut in_flight = FuturesUnordered::new();
            let mut panic_payload = None;
            loop {
                while in_flight.len() < admission {
                    let Some(record) = pending.next() else {
                        break;
                    };
                    let audit = Arc::clone(&audit);
                    let slots = Arc::clone(&slots);
                    let tally_task = Arc::clone(&tally_task);
                    in_flight.push(
                        AssertUnwindSafe(async move {
                            let Ok(permit) = slots.acquire_owned().await else {
                                tracing::error!(
                                    "attachment bulk audit admission is closed; the record was not handed to the sink"
                                );
                                return;
                            };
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
        self.park_audit_task(supervisor);
        if matches!(parked, ParkedPanic::Resume) {
            self.reap_audit_tasks().await;
        }
        let _ = timeout(budget, finished_rx).await;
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

    #[cfg(test)]
    pub(crate) fn close_bulk_admission_for_test(&self) {
        self.inner.audit_slots.close();
    }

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

    async fn reap_audit_tasks(&self) {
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

    pub async fn begin(
        &self,
        caller: AttachmentCaller,
        request: BeginUpload,
    ) -> Result<BeginOutcome, BeginError> {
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
        {
            return Ok(BeginOutcome::Stored(hold.stored().clone()));
        }
        self.issue_and_record(caller.organization_id, upload, image_model, now_ms)
            .await
    }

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
        let now_ms = self.inner.clock.unix_milliseconds();
        let redemption = self.book().redeem(&secret.fingerprint(), now_ms);
        let used = match &redemption {
            Redemption::Usable(ticket) | Redemption::Expired(ticket) => Some(ticket.clone()),
            Redemption::Unknown => None,
        };
        let pending: Arc<PendingHold> = Arc::default();
        let service = self.clone();
        let written = pending.clone();
        let work = nessa_telemetry::spawn(async move {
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
        let expired = match &redemption {
            Redemption::Expired(ticket) => Some(
                self.audit(AttachmentAuditRecord::TicketExpired {
                    ticket: ticket.clone(),
                })
                .await,
            ),
            Redemption::Usable(_) | Redemption::Unknown => None,
        };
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
            Ok(Kept::Existing(existing)) => {
                let stored = existing.stored().clone();
                let record = AttachmentAuditRecord::AlreadyHeld {
                    ticket,
                    hold: *existing,
                };
                match self.audit(record).await {
                    AuditDelivery::Recorded => Ok(stored),
                    AuditDelivery::Unavailable => Err(UploadError::AuditUnavailable),
                }
            }
            Ok(Kept::Pending(claim)) => self.record_then_confirm(hold, claim, pending).await,
        }
    }

    async fn record_then_confirm(
        &self,
        hold: Hold,
        claim: HoldClaim,
        pending: &PendingHold,
    ) -> Result<Attachment, UploadError> {
        *lock(pending) = Some((hold.clone(), claim.clone()));
        let settled = self.settle(hold, claim).await;
        *lock(pending) = None;
        settled
    }

    async fn settle(&self, hold: Hold, claim: HoldClaim) -> Result<Attachment, UploadError> {
        let created = AttachmentAuditRecord::HoldCreated { hold: hold.clone() };
        if self.audit(created).await == AuditDelivery::Unavailable {
            self.take_back(&hold, &claim, RevertCause::AuditUnconfirmed)
                .await;
            return Err(UploadError::AuditUnavailable);
        }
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
            Ok(Ownership::NotFound) => {
                self.take_back(&hold, &claim, RevertCause::ConversationNotFound)
                    .await;
                return Err(UploadError::NotKept);
            }
            Err(OwnershipUnavailable) => return Err(self.not_confirmed(&hold, &claim).await),
        }
        match self.inner.store.confirm(&hold, &claim).await {
            Ok(Confirmation::Confirmed | Confirmation::AlreadyKept) => Ok(hold.stored().clone()),
            Ok(Confirmation::Gone) => {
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
            TakenBack::NothingLeft => UploadError::NotKept,
        }
    }

    async fn take_back(&self, hold: &Hold, claim: &HoldClaim, cause: RevertCause) -> TakenBack {
        match self.inner.store.discard(hold, claim, cause).await {
            Ok(outcome @ (Discard::Discarded { was } | Discard::CleanupIncomplete { was })) => {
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
        let hold = Hold::from_upload(ticket, stored, self.inner.clock.unix_milliseconds())
            .ok_or(UploadRejection::NormalizationFailed)?;
        Ok((staged, hold))
    }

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

    pub async fn release(&self, request: ReleaseRequest) -> Result<(), ReleaseError> {
        self.release_holds(request, ReleaseScope::All)
            .await
            .map(|_| ())
    }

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
        let withdrawn = match scope {
            ReleaseScope::All => self
                .book()
                .withdraw(&request.organization_id, &request.conversation_id),
            ReleaseScope::Only(_) => Vec::new(),
        };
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

type PendingHold = Mutex<Option<(Hold, HoldClaim)>>;

fn lock(pending: &PendingHold) -> MutexGuard<'_, Option<(Hold, HoldClaim)>> {
    pending
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn written_hold(pending: &PendingHold) -> Option<(Hold, HoldClaim)> {
    lock(pending).take()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TakenBack {
    Retired,
    RetiredUnrecorded,
    CleanupIncomplete(AuditDelivery),
    NothingLeft,
    Stranded,
}

struct DescribedUpload {
    conversation_id: ConversationId,
    uploaded: Attachment,
    initiator: Caller,
}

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
