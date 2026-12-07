//! Bounded Product transcript fetches for the retained grant writer.
use super::super::{
    connect_reader, failure, Arc, AtomicBool, CachedProgress, ConversationId, CopyStop,
    GatewayConnection, GatewayError, GrantLiveSelection, Id, ReadFailure, ReadStop, ReaderAccess,
    RetainedCache, Stopping, HANDSHAKE_MS,
};
use super::grant_live::PendingPage;
use crate::read_only_sync::application::Cancellation;
use nessa_protocol::product_contract::generated::RecordReadErrorCode;
use nessa_sync::replication::{
    application::{RecordSource, SyncError},
    domain::{validate_page, Limits, OpenPageRequest, Page, Scope},
};
use std::{
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    thread::{self, ScopedJoinHandle},
};

pub(in crate::retained) enum Fetched {
    Page(Page),
    AtHead { scope: Scope, head: u64 },
    Withdrawn,
}

pub(in crate::retained) struct GrantCopy {
    pub(in crate::retained) grant: Arc<()>,
    pub(in crate::retained) conversation: ConversationId,
    pub(in crate::retained) receiver: Id,
    pub(in crate::retained) saved: Option<CachedProgress>,
    pub(in crate::retained) limits: Limits,
}

enum ProductRead {
    Held(PendingPage),
    Grant(GrantCopy),
}

impl ProductRead {
    fn conversation(&self) -> String {
        match self {
            Self::Held(pending) => pending.request.scope.stream().as_str().to_owned(),
            Self::Grant(pending) => pending.conversation.to_string(),
        }
    }
}

type ProductReply<Request> = (Request, Result<Fetched, ReadFailure>);

enum WorkerReply {
    ConnectionFailed(ReadFailure),
    Read(Box<ProductReply<ProductRead>>),
}

pub(in crate::retained) struct ProductBackfill<'scope> {
    stop: Arc<ReadStop>,
    worker: ScopedJoinHandle<'scope, ()>,
    request: Option<SyncSender<ProductRead>>,
    reply: Receiver<WorkerReply>,
    pending: Option<String>,
}

impl<'scope> ProductBackfill<'scope> {
    pub(in crate::retained) fn start<'env: 'scope>(
        workers: &'scope thread::Scope<'scope, 'env>,
        cache: &RetainedCache,
        access: ReaderAccess<'env>,
    ) -> Result<Self, ReadFailure> {
        let (request, incoming) = mpsc::sync_channel(1);
        let (outgoing, reply) = mpsc::sync_channel(1);
        let clock = cache.clock.clone();
        let stop = ReadStop::new();
        let connection_stop = stop.clone();
        let worker = thread::Builder::new()
            .name("nessa-retained-product-backfill".to_owned())
            .spawn_scoped(workers, move || {
                let ending = Arc::new(Stopping::new(
                    connection_stop,
                    clock.clone(),
                    clock.elapsed_ms().saturating_add(HANDSHAKE_MS),
                ));
                let offline = Arc::new(AtomicBool::new(false));
                let session = match connect_reader(&access, &clock, &ending, &offline) {
                    Ok(session) => session,
                    Err(error) => {
                        let _ = outgoing.try_send(WorkerReply::ConnectionFailed(error));
                        return;
                    }
                };
                ending.relax();
                let connection = GatewayConnection::new(session);
                for pending in incoming {
                    let fetched = fetch(&connection, access.access_epoch, &pending);
                    if outgoing
                        .try_send(WorkerReply::Read(Box::new((pending, fetched))))
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .map_err(|_| ReadFailure::Unreachable)?;
        Ok(Self {
            stop,
            worker,
            request: Some(request),
            reply,
            pending: None,
        })
    }

    pub(in crate::retained) fn stop(&mut self) -> Option<String> {
        self.stop.stop();
        self.request.take();
        self.pending.take()
    }

    pub(in crate::retained) fn stopped(&self) -> bool {
        self.stop.is_stopped()
    }

    pub(in crate::retained) fn finished(&self) -> bool {
        self.worker.is_finished()
    }

    pub(in crate::retained) fn idle(&self) -> bool {
        self.pending.is_none() && !self.stopped()
    }

    pub(in crate::retained) fn request(&mut self, pending: PendingPage) -> Result<(), ReadFailure> {
        self.send(ProductRead::Held(pending))
    }

    pub(in crate::retained) fn request_grant(
        &mut self,
        pending: GrantCopy,
    ) -> Result<(), ReadFailure> {
        self.send(ProductRead::Grant(pending))
    }

    fn send(&mut self, pending: ProductRead) -> Result<(), ReadFailure> {
        let stream = pending.conversation();
        self.request
            .as_ref()
            .ok_or(ReadFailure::Stopped)?
            .try_send(pending)
            .map_err(|_| ReadFailure::Unreachable)?;
        self.pending = Some(stream);
        Ok(())
    }

    pub(in crate::retained) fn receive(
        &mut self,
        cache: &mut RetainedCache,
        follow_stop: &ReadStop,
        selected: Option<&str>,
    ) -> Result<Option<(String, CopyStop)>, ReadFailure> {
        let (pending, outcome) = match self.receive_result()? {
            Some((ProductRead::Held(pending), outcome)) => (pending, outcome),
            Some((ProductRead::Grant(_), _)) => {
                self.pending = None;
                return Ok(None);
            }
            None => return Ok(None),
        };
        let handled = (|| {
            let stream = pending.request.scope.stream().as_str();
            if Some(stream) == selected {
                return Ok(None);
            }
            finish_held_page(cache, &pending, outcome, follow_stop)
                .map(|result| result.map(|copied| (stream.to_owned(), copied)))
        })();
        if handled.is_ok() {
            self.pending = None;
        }
        handled
    }

    pub(in crate::retained) fn receive_grant(
        &mut self,
    ) -> Result<Option<ProductReply<GrantCopy>>, ReadFailure> {
        let reply = self.receive_result()?;
        if reply.is_some() {
            self.pending = None;
        }
        match reply {
            Some((ProductRead::Grant(request), outcome)) => Ok(Some((request, outcome))),
            _ => Ok(None),
        }
    }

    fn receive_result(&mut self) -> Result<Option<ProductReply<ProductRead>>, ReadFailure> {
        if self.stopped() {
            return Ok(None);
        }
        match self.reply.try_recv() {
            Ok(WorkerReply::ConnectionFailed(error)) => Err(error),
            Ok(WorkerReply::Read(reply)) => Ok(Some(*reply)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(ReadFailure::Unreachable),
        }
    }
}

impl Drop for ProductBackfill<'_> {
    fn drop(&mut self) {
        drop(self.stop());
    }
}

const FOCUSED_RECOVERY_PAGES: usize = 4;

pub(in crate::retained) fn recover_focused(
    cache: &mut RetainedCache,
    connection: &GatewayConnection,
    epoch: u64,
    focus: &GrantLiveSelection,
    ending: &Stopping,
) -> Result<(), ReadFailure> {
    for _ in 0..FOCUSED_RECOVERY_PAGES {
        if ending.cancelled() {
            return Err(ReadFailure::Stopped);
        }
        if focus.lifetime.is_stopped() {
            break;
        }
        let Some(pending) = cache.prepare_grant_page(&focus.scope)? else {
            break;
        };
        let fetched = fetch_held(connection, epoch, &pending);
        if matches!(
            &fetched,
            Err(FetchFailure::Gateway(GatewayError::Record(_)))
        ) && connection.is_connected()
        {
            break;
        }
        let fetched = fetched.map_err(FetchFailure::read_failure);
        let _read =
            (!Arc::ptr_eq(&ending.stop, &focus.lifetime)).then(|| ending.stop.publication_lock());
        if ending.cancelled() {
            return Err(ReadFailure::Stopped);
        }
        if focus.lifetime.is_stopped() {
            break;
        }
        match finish_held_page(cache, &pending, fetched, &focus.lifetime) {
            Ok(Some(CopyStop::More)) => {}
            Ok(_) => break,
            Err(ReadFailure::Stopped) if !ending.stop.is_stopped() => break,
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn finish_held_page(
    cache: &mut RetainedCache,
    pending: &PendingPage,
    outcome: Result<Fetched, ReadFailure>,
    stop: &ReadStop,
) -> Result<Option<CopyStop>, ReadFailure> {
    let fetched = match outcome {
        Ok(Fetched::Withdrawn) if cache.grant_page_is_current(pending)? => {
            return Ok(Some(CopyStop::Gone));
        }
        Err(error) if cache.grant_page_is_current(pending)? => return Err(error),
        Ok(Fetched::Withdrawn) | Err(_) => {
            return Ok(cache
                .has_live_grant(&pending.request.scope)?
                .then_some(CopyStop::More));
        }
        Ok(fetched) => fetched,
    };
    let head = match &fetched {
        Fetched::Page(page) => page.request.target,
        Fetched::AtHead { head, .. } => *head,
        Fetched::Withdrawn => unreachable!(),
    };
    let position = match cache.publish_grant_plan(pending, stop, |expected| match fetched {
        Fetched::Page(page) => {
            let target = page.request.target;
            let request = pending.request.for_target(target);
            let plan = validate_page(expected, &request, page, pending.limits)
                .map_err(SyncError::Validation)?;
            Ok((target, Some(plan)))
        }
        Fetched::AtHead { head, .. } => Ok((head, None)),
        Fetched::Withdrawn => unreachable!(),
    }) {
        Ok(position) => position,
        Err(ReadFailure::Refused) => return Ok(None),
        Err(error) => return Err(error),
    };
    cache.progressed |= position.is_some();
    let copied = if position.unwrap_or(pending.request.after) < head {
        CopyStop::More
    } else {
        CopyStop::Held
    };
    Ok(Some(copied))
}

enum FetchFailure {
    Gateway(GatewayError),
    Read(ReadFailure),
}

impl FetchFailure {
    fn read_failure(self) -> ReadFailure {
        match self {
            Self::Gateway(error) => failure(error),
            Self::Read(error) => error,
        }
    }
}

fn fetch(
    connection: &GatewayConnection,
    epoch: u64,
    pending: &ProductRead,
) -> Result<Fetched, ReadFailure> {
    match pending {
        ProductRead::Held(pending) => fetch_held(connection, epoch, pending),
        ProductRead::Grant(pending) => fetch_records(
            connection,
            epoch,
            pending.receiver.clone(),
            pending.conversation.clone(),
            pending
                .saved
                .as_ref()
                .map(|saved| (&saved.scope, saved.downloaded)),
            pending.limits,
        ),
    }
    .map_err(FetchFailure::read_failure)
}

fn fetch_held(
    connection: &GatewayConnection,
    epoch: u64,
    pending: &PendingPage,
) -> Result<Fetched, FetchFailure> {
    let scope = &pending.request.scope;
    let conversation = ConversationId::new(scope.stream().as_str())
        .map_err(|_| FetchFailure::Read(ReadFailure::Protocol))?;
    fetch_records(
        connection,
        epoch,
        scope.receiver().clone(),
        conversation,
        Some((scope, pending.request.after)),
        pending.limits,
    )
}

fn fetch_records(
    connection: &GatewayConnection,
    epoch: u64,
    receiver: Id,
    conversation: ConversationId,
    saved: Option<(&Scope, u64)>,
    limits: Limits,
) -> Result<Fetched, FetchFailure> {
    let mut source = connection.records(receiver, epoch, conversation);
    let discovery = connection
        .run(|| source.discover())
        .map_err(FetchFailure::Gateway)?;
    let (scope, head) = match (discovery.result, discovery.outcome.failure) {
        (_, Some(GatewayError::Record(RecordReadErrorCode::WrongOwner))) => {
            return Ok(Fetched::Withdrawn)
        }
        (_, Some(error)) | (Some(Err(error)), None) => return Err(FetchFailure::Gateway(error)),
        (Some(Ok(result)), None) => result,
        (None, None) => return Err(FetchFailure::Read(ReadFailure::Protocol)),
    };
    let after = match saved {
        Some((expected, after)) if scope == *expected && head >= after => after,
        Some(_) => return Err(FetchFailure::Read(ReadFailure::ResetRequired)),
        None => 0,
    };
    if head == after {
        return Ok(Fetched::AtHead { scope, head });
    }
    let request = OpenPageRequest {
        scope,
        after,
        max_records: limits.max_records(),
        max_payload_bytes: limits.max_payload_bytes(),
        max_record_bytes: limits.max_record_bytes(),
    }
    .for_target(head);
    let attempt = connection
        .run(|| source.page(&request))
        .map_err(FetchFailure::Gateway)?;
    match (attempt.result, attempt.outcome.failure) {
        (_, Some(error)) => Err(FetchFailure::Gateway(error)),
        (Some(Ok(page)), None) if page.request == request => Ok(Fetched::Page(page)),
        _ => Err(FetchFailure::Read(ReadFailure::Protocol)),
    }
}

#[cfg(test)]
#[path = "../../../tests/retained/grant_backfill.rs"]
mod tests;
