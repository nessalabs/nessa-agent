use super::*;
use crate::protected::DeadlineStream;
use crate::read_only_sync::application::driver::finish_records;
use crate::read_only_sync::infrastructure::cache::CheckpointAccess;
use crate::retained::CachedProgress;
use nessa_sync::replication::application::{OpenRecordSource, ReplicaStore};
use nessa_sync::replication::domain::{
    validate_open_page, Checkpoint, CommitPlan, OpenPageRequest, OpenedPage,
};
use nessa_sync::replication::infrastructure::session::CapabilitySessionSource;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::thread;

/// One explicitly selected held grant and the lifetime of its requesting view.
#[derive(Clone)]
pub struct GrantLiveSelection {
    /// Exact scope selected by the admitted view.
    pub scope: Scope,
    /// Closing the selection fences a received page before publication.
    pub lifetime: Arc<ReadStop>,
}

pub(in crate::retained) struct GrantLiveSchedule {
    selection: GrantLiveSelection,
    worker: Option<GrantLiveWorker>,
    retry_at_ms: Option<u64>,
    blocked: bool,
}

impl GrantLiveSchedule {
    pub(in crate::retained) fn owns(&self, conversation: &str) -> bool {
        self.selects(conversation)
            && (self.worker.as_ref().is_some_and(|worker| worker.accepted) || self.blocked)
    }

    pub(in crate::retained) fn selects(&self, conversation: &str) -> bool {
        self.selection.scope.stream().as_str() == conversation
    }

    fn serves(&self, selected: &GrantLiveSelection) -> bool {
        self.selection.scope == selected.scope
            && Arc::ptr_eq(&self.selection.lifetime, &selected.lifetime)
    }

    pub(in crate::retained) fn gave_up(&self, selected: &GrantLiveSelection) -> bool {
        self.serves(selected)
            && self.worker.is_none()
            && self.retry_at_ms.is_none()
            && !self.blocked
    }

    pub(in crate::retained) fn can_park(&self, selected: &GrantLiveSelection) -> bool {
        self.serves(selected)
            && !selected.lifetime.is_stopped()
            && self
                .worker
                .as_ref()
                .is_some_and(|worker| worker.accepted && worker.armed)
    }

    pub(in crate::retained) fn park_reply(&mut self, wait: Duration) {
        if let Some(worker) = self.worker.as_mut() {
            worker.park_reply(wait);
        }
    }

    pub(in crate::retained) fn retire(&mut self) {
        self.worker = None;
        self.retry_at_ms = None;
        self.blocked = true;
    }

    fn finish_attempt(&mut self, error: ReadFailure, now: u64) -> Result<(), ReadFailure> {
        let accepted = self.worker.take().is_some_and(|worker| worker.accepted);
        self.retry_at_ms = None;
        self.blocked = false;
        match error {
            ReadFailure::Refused => self.blocked = accepted,
            ReadFailure::Unreachable | ReadFailure::Away => {
                self.retry_at_ms = Some(now.saturating_add(500));
            }
            ReadFailure::Protocol | ReadFailure::Stopped => {}
            ReadFailure::ResetRequired
            | ReadFailure::CacheDamaged
            | ReadFailure::Cache
            | ReadFailure::CacheUncertain
            | ReadFailure::Quota
            | ReadFailure::CursorAhead
            | ReadFailure::SubscriptionCapacity
            | ReadFailure::Product(_) => return Err(error),
        }
        Ok(())
    }
}

impl RetainedCache {
    pub(in crate::retained) fn service_live_grant<'scope, 'env: 'scope>(
        &mut self,
        workers: &'scope thread::Scope<'scope, 'env>,
        access: ReaderAccess<'env>,
        selected: Option<GrantLiveSelection>,
        schedule: &mut Option<GrantLiveSchedule>,
        budget: Duration,
    ) -> Result<(), ReadFailure> {
        let Some(selected) = selected.filter(|selected| {
            !selected.lifetime.is_stopped() && selected.scope.receiver().as_str() == access.receiver
        }) else {
            *schedule = None;
            return Ok(());
        };
        let same = schedule
            .as_ref()
            .is_some_and(|running| running.serves(&selected));
        if !same {
            *schedule = None;
            if !self.has_live_grant(&selected.scope)? {
                return Ok(());
            }
            *schedule = Some(GrantLiveSchedule {
                selection: selected,
                worker: None,
                retry_at_ms: Some(self.clock.elapsed_ms()),
                blocked: false,
            });
        }
        let Some(running) = schedule.as_mut() else {
            return Ok(());
        };
        if running
            .retry_at_ms
            .is_some_and(|retry| self.clock.elapsed_ms() >= retry)
        {
            running.retry_at_ms = None;
            if !self.has_live_grant(&running.selection.scope)? {
                return Ok(());
            }
            running.worker = Some(GrantLiveWorker::start(
                workers,
                self,
                access,
                running.selection.scope.clone(),
                ReadStop::new(),
                budget,
            )?);
        }
        if let Some(worker) = running.worker.as_mut() {
            match worker.tick(self, &running.selection.scope, &running.selection.lifetime) {
                Ok(advanced) => self.progressed |= advanced,
                Err(error) => {
                    tracing::debug!(?error, "selected retained live route ended");
                    running.finish_attempt(error, self.clock.elapsed_ms())?;
                }
            }
        }
        Ok(())
    }
}

pub(in crate::retained) struct PendingPage {
    saved: CachedProgress,
    grant_revision: i64,
    pub(in crate::retained) request: OpenPageRequest,
    pub(in crate::retained) limits: Limits,
}

struct ReceivedPage {
    pending: PendingPage,
    page: OpenedPage,
}

#[cfg(feature = "test-support")]
#[doc(hidden)]
pub struct CapturedLiveGrant {
    receipt: ReceivedPage,
    exchanges: u64,
}

#[cfg(feature = "test-support")]
impl CapturedLiveGrant {
    #[doc(hidden)]
    pub fn target(&self) -> u64 {
        self.receipt.page.target
    }

    #[doc(hidden)]
    pub fn exchanges(&self) -> u64 {
        self.exchanges
    }

    #[doc(hidden)]
    pub fn publish(
        self,
        cache: &mut RetainedCache,
        lifetime: &ReadStop,
    ) -> Result<bool, ReadFailure> {
        cache.publish_grant_page(self.receipt, lifetime)
    }
}

enum LiveReadEvent {
    Accepted,
    Page(Box<ReceivedPage>),
    Failed(ReadFailure),
}

struct GrantLiveWorker {
    stop: Arc<ReadStop>,
    requests: SyncSender<PendingPage>,
    replies: Receiver<LiveReadEvent>,
    parked_reply: Option<LiveReadEvent>,
    armed: bool,
    accepted: bool,
}

impl GrantLiveWorker {
    pub(in crate::retained) fn start<'scope, 'env: 'scope>(
        workers: &'scope thread::Scope<'scope, 'env>,
        cache: &RetainedCache,
        access: ReaderAccess<'env>,
        scope: Scope,
        stop: Arc<ReadStop>,
        budget: Duration,
    ) -> Result<Self, ReadFailure> {
        let (requests, incoming) = mpsc::sync_channel(1);
        let (outgoing, replies) = mpsc::sync_channel(1);
        let clock = cache.clock.clone();
        let ended = stop.clone();
        thread::Builder::new()
            .name("nessa-retained-live-page".to_owned())
            .spawn_scoped(workers, move || {
                let result = (|| {
                    let (io, _) = RetainedCache::select_record_carrier(
                        clock,
                        access,
                        &scope,
                        ended,
                        budget,
                        RecordCarrierMode::LivePage,
                    )?;
                    let session = bind_record(io, &scope)?;
                    outgoing
                        .try_send(LiveReadEvent::Accepted)
                        .map_err(|_| ReadFailure::Stopped)?;
                    let route = if access.relay.is_some() {
                        "relay"
                    } else {
                        "direct"
                    };
                    tracing::info!(
                        route,
                        conversation = scope.stream().as_str(),
                        "retained LivePage accepted"
                    );
                    let outcome = receive_pages(&session, incoming, &outgoing);
                    let _ = session.close();
                    outcome
                })();
                if let Err(error) = result {
                    let _ = outgoing.try_send(LiveReadEvent::Failed(error));
                }
            })
            .map_err(|_| ReadFailure::Unreachable)?;
        Ok(Self {
            stop,
            requests,
            replies,
            parked_reply: None,
            armed: false,
            accepted: false,
        })
    }

    fn park_reply(&mut self, wait: Duration) {
        if self.parked_reply.is_none() {
            self.parked_reply = self.replies.recv_timeout(wait).ok();
        }
    }

    fn take_reply(&mut self) -> Result<LiveReadEvent, TryRecvError> {
        self.parked_reply
            .take()
            .map_or_else(|| self.replies.try_recv(), Ok)
    }

    pub(in crate::retained) fn tick(
        &mut self,
        cache: &mut RetainedCache,
        scope: &Scope,
        lifetime: &ReadStop,
    ) -> Result<bool, ReadFailure> {
        if self.stop.is_stopped() || lifetime.is_stopped() {
            return Err(ReadFailure::Stopped);
        }
        let advanced = match self.take_reply() {
            Ok(LiveReadEvent::Accepted) => {
                self.accepted = true;
                false
            }
            Ok(LiveReadEvent::Page(received)) => {
                self.armed = false;
                cache.publish_grant_page(*received, lifetime)?
            }
            Ok(LiveReadEvent::Failed(error)) => return Err(error),
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => return Err(ReadFailure::Unreachable),
        };
        if self.accepted && !self.armed {
            let Some(pending) = cache.prepare_grant_page(scope)? else {
                return Err(ReadFailure::Refused);
            };
            self.requests
                .try_send(pending)
                .map_err(|_| ReadFailure::Unreachable)?;
            self.armed = true;
        }
        Ok(advanced)
    }
}

impl Drop for GrantLiveWorker {
    fn drop(&mut self) {
        self.stop.stop();
    }
}

fn receive_pages(
    session: &CapabilityRecordSession<RecordIo<DeadlineStream>>,
    requests: Receiver<PendingPage>,
    replies: &SyncSender<LiveReadEvent>,
) -> Result<(), ReadFailure> {
    let (_, mut source) = session.live_parts();
    for pending in requests {
        let received = receive_page(&mut source, pending)?;
        if replies
            .try_send(LiveReadEvent::Page(Box::new(received)))
            .is_err()
        {
            break;
        }
    }
    Ok(())
}

fn receive_page(
    source: &mut CapabilitySessionSource<RecordIo<DeadlineStream>>,
    pending: PendingPage,
) -> Result<ReceivedPage, ReadFailure> {
    tracing::debug!(
        conversation = pending.request.scope.stream().as_str(),
        after = pending.request.after,
        "retained LivePage arming"
    );
    let page = source
        .open_page(&pending.request)
        .map_err(|error| bind_failure(RecordSessionError::Source(error)))?;
    Ok(ReceivedPage { pending, page })
}

impl RetainedCache {
    pub(in crate::retained) fn has_live_grant(
        &mut self,
        scope: &Scope,
    ) -> Result<bool, ReadFailure> {
        self.read_live_grant(scope).map(|current| current.is_some())
    }

    fn read_live_grant(
        &mut self,
        scope: &Scope,
    ) -> Result<Option<(i64, CachedProgress)>, ReadFailure> {
        let grants = self
            .cache
            .grant_present(scope.receiver().as_str())
            .map_err(|error| cache_failure(&error))?;
        let Some((_, _, revision)) = grants
            .iter()
            .find(|(conversation, _, _)| conversation == scope.stream().as_str())
        else {
            return Ok(None);
        };
        match self.cache.retained_transcript_progress(
            scope.receiver(),
            scope.origin(),
            scope.stream(),
        ) {
            Ok(Some(saved)) if saved.scope == *scope => Ok(Some((*revision, saved))),
            Ok(_) | Err(CacheError::Fenced) => Ok(None),
            Err(error) => Err(cache_failure(&error)),
        }
    }

    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn bump_live_grant_revision_for_test(&mut self, scope: &Scope) {
        let receiver = scope.receiver().as_str();
        let place = self.cache.grant_place(receiver).unwrap().unwrap();
        let (chat, rights, revision) = self
            .cache
            .grant_present(receiver)
            .unwrap()
            .into_iter()
            .find(|(chat, _, _)| chat == scope.stream().as_str())
            .unwrap();
        self.cache
            .commit_grant_entries(
                receiver,
                &place,
                &[(chat, false, Some(rights), revision + 1)],
            )
            .unwrap();
    }

    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn capture_live_grant_for_test(
        &mut self,
        access: ReaderAccess<'_>,
        scope: &Scope,
        stop: Arc<ReadStop>,
        budget: Duration,
    ) -> Result<CapturedLiveGrant, ReadFailure> {
        let pending = self
            .prepare_grant_page(scope)?
            .ok_or(ReadFailure::Refused)?;
        let (io, _) = Self::select_record_carrier(
            self.clock.clone(),
            access,
            scope,
            stop,
            budget,
            RecordCarrierMode::LivePage,
        )?;
        let session = bind_record(io, scope)?;
        let before = session.counters().map_err(bind_failure)?.exchanges;
        let (_, mut source) = session.live_parts();
        let received = receive_page(&mut source, pending).and_then(|receipt| {
            let after = session.counters().map_err(bind_failure)?.exchanges;
            Ok(CapturedLiveGrant {
                receipt,
                exchanges: after - before,
            })
        });
        let _ = session.close();
        received
    }

    pub(in crate::retained) fn prepare_grant_page(
        &mut self,
        scope: &Scope,
    ) -> Result<Option<PendingPage>, ReadFailure> {
        let Some((grant_revision, saved)) = self.read_live_grant(scope)? else {
            return Ok(None);
        };
        let limits = self.policy.suffix_page();
        let request = OpenPageRequest {
            scope: scope.clone(),
            after: saved.downloaded,
            max_records: limits.max_records(),
            max_payload_bytes: limits.max_payload_bytes(),
            max_record_bytes: limits.max_record_bytes(),
        };
        Ok(Some(PendingPage {
            saved,
            grant_revision,
            request,
            limits,
        }))
    }

    fn publish_grant_page(
        &mut self,
        received: ReceivedPage,
        stop: &ReadStop,
    ) -> Result<bool, ReadFailure> {
        let ReceivedPage { pending, page } = received;
        let position = self.publish_grant_plan(&pending, stop, |expected| {
            validate_open_page(expected, &pending.request, page, pending.limits).map_err(|error| {
                match error {
                    nessa_sync::replication::domain::ValidationError::HeadBehindProgress => {
                        SyncError::SourceBehindCheckpoint
                    }
                    other => SyncError::Validation(other),
                }
            })
        })?;
        if let Some(position) = position {
            tracing::debug!(
                conversation = pending.request.scope.stream().as_str(),
                after = pending.request.after,
                position,
                "retained LivePage committed"
            );
        }
        Ok(position.is_some())
    }

    pub(in crate::retained) fn grant_page_is_current(
        &mut self,
        pending: &PendingPage,
    ) -> Result<bool, ReadFailure> {
        Ok(self
            .read_live_grant(&pending.request.scope)?
            .is_some_and(|(revision, saved)| {
                revision == pending.grant_revision && saved == pending.saved
            }))
    }

    pub(in crate::retained) fn publish_grant_plan(
        &mut self,
        pending: &PendingPage,
        stop: &ReadStop,
        validate: impl FnOnce(&Checkpoint) -> Result<(u64, Option<CommitPlan>), SyncError>,
    ) -> Result<Option<u64>, ReadFailure> {
        let scope = &pending.request.scope;
        let Some((revision, saved)) = self.read_live_grant(scope)? else {
            return Err(ReadFailure::Refused);
        };
        if revision != pending.grant_revision || saved != pending.saved {
            return Ok(None);
        }
        self.publish_record_plan(
            scope,
            saved.downloaded,
            CheckpointAccess::Held,
            stop,
            validate,
        )
    }

    pub(in crate::retained) fn publish_record_plan(
        &mut self,
        scope: &Scope,
        after: u64,
        access: CheckpointAccess,
        stop: &ReadStop,
        validate: impl FnOnce(&Checkpoint) -> Result<(u64, Option<CommitPlan>), SyncError>,
    ) -> Result<Option<u64>, ReadFailure> {
        let expected = Checkpoint::new(scope.clone(), after);
        let refused = Cell::new(false);
        let result = {
            let mut records = self.cache.records_with_admission_mode(access, |_| {
                let gate = stop.publication_lock();
                if stop.is_stopped() {
                    refused.set(true);
                    return Err(CacheError::Unavailable);
                }
                Ok(gate)
            });
            let page = (|| {
                let loaded = records
                    .load(scope)
                    .map_err(SyncError::Store)?
                    .unwrap_or_else(|| Checkpoint::new(scope.clone(), 0));
                if loaded != expected {
                    return Err(SyncError::Store(StoreError::Failed));
                }
                let (head, plan) = validate(&expected)?;
                let position = plan.as_ref().map(|plan| plan.next().position());
                if let Some(plan) = plan {
                    records.apply(plan).map_err(SyncError::Store)?;
                }
                Ok((head, position))
            })();
            let _empty_checkpoint =
                if access == CheckpointAccess::Normal && matches!(page, Ok((0, None))) {
                    let gate = stop.publication_lock();
                    if stop.is_stopped() {
                        return Err(ReadFailure::Stopped);
                    }
                    Some(gate)
                } else {
                    None
                };
            finish_records(scope, &mut records, None, page)
        };
        self.finish_selected_record_read(result, refused.get().then_some(ReadFailure::Stopped))
    }
}

#[cfg(test)]
#[path = "../../../tests/retained/grant_live.rs"]
mod tests;
