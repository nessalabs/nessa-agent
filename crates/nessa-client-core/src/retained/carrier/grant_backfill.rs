//! Bounded Product transcript fetches for the retained grant writer.
use super::super::{
    connect_reader, failure, Arc, AtomicBool, ConversationId, CopyStop, GatewayConnection,
    GatewayError, Id, ReadFailure, ReadStop, ReaderAccess, RetainedCache, Stopping, HANDSHAKE_MS,
};
use super::grant_live::PendingPage;
use nessa_protocol::product_contract::generated::RecordReadErrorCode;
use nessa_sync::replication::{
    application::{RecordSource, SyncError},
    domain::{validate_page, Page},
};
use std::{
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    thread::{self, ScopedJoinHandle},
};

enum Fetched {
    Page(Page),
    AtHead(u64),
    Withdrawn,
}

enum WorkerReply {
    ConnectionFailed(ReadFailure),
    Read(Box<(PendingPage, Result<Fetched, ReadFailure>)>),
}

pub(in crate::retained) struct ProductBackfill<'scope> {
    stop: Arc<ReadStop>,
    worker: ScopedJoinHandle<'scope, ()>,
    request: Option<SyncSender<PendingPage>>,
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
        let stream = pending.request.scope.stream().as_str().to_owned();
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
        if self.stopped() {
            return Ok(None);
        }
        let (pending, outcome) = match self.reply.try_recv() {
            Ok(WorkerReply::ConnectionFailed(error)) => return Err(error),
            Ok(WorkerReply::Read(reply)) => *reply,
            Err(TryRecvError::Empty) => return Ok(None),
            Err(TryRecvError::Disconnected) => return Err(ReadFailure::Unreachable),
        };
        let handled = (|| {
            let stream = pending.request.scope.stream().as_str();
            if Some(stream) == selected {
                return Ok(None);
            }
            let fetched = match outcome {
                Ok(Fetched::Withdrawn) if cache.grant_page_is_current(&pending)? => {
                    return Ok(Some((stream.to_owned(), CopyStop::Gone)));
                }
                Err(error) if cache.grant_page_is_current(&pending)? => return Err(error),
                Ok(Fetched::Withdrawn) | Err(_) => {
                    return Ok(cache
                        .has_live_grant(&pending.request.scope)?
                        .then(|| (stream.to_owned(), CopyStop::More)));
                }
                Ok(fetched) => fetched,
            };
            let head = match &fetched {
                Fetched::Page(page) => page.request.target,
                Fetched::AtHead(head) => *head,
                Fetched::Withdrawn => unreachable!(),
            };
            let position =
                match cache.publish_grant_plan(&pending, follow_stop, |expected| match fetched {
                    Fetched::Page(page) => {
                        let target = page.request.target;
                        let request = pending.request.for_target(target);
                        let plan = validate_page(expected, &request, page, pending.limits)
                            .map_err(SyncError::Validation)?;
                        Ok((target, Some(plan)))
                    }
                    Fetched::AtHead(head) => Ok((head, None)),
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
            Ok(Some((stream.to_owned(), copied)))
        })();
        if handled.is_ok() {
            self.pending = None;
        }
        handled
    }
}

impl Drop for ProductBackfill<'_> {
    fn drop(&mut self) {
        drop(self.stop());
    }
}

fn fetch(
    connection: &GatewayConnection,
    epoch: u64,
    pending: &PendingPage,
) -> Result<Fetched, ReadFailure> {
    let expected = &pending.request.scope;
    let conversation =
        ConversationId::new(expected.stream().as_str()).map_err(|_| ReadFailure::Protocol)?;
    let receiver = Id::new(expected.receiver().as_str()).map_err(|_| ReadFailure::Protocol)?;
    let mut source = connection.records(receiver, epoch, conversation);
    let discovery = connection.run(|| source.discover()).map_err(failure)?;
    let (scope, head) = match (discovery.result, discovery.outcome.failure) {
        (_, Some(GatewayError::Record(RecordReadErrorCode::WrongOwner))) => {
            return Ok(Fetched::Withdrawn)
        }
        (_, Some(error)) | (Some(Err(error)), None) => return Err(failure(error)),
        (Some(Ok(result)), None) => result,
        (None, None) => return Err(ReadFailure::Protocol),
    };
    if scope != *expected || head < pending.request.after {
        return Err(ReadFailure::ResetRequired);
    }
    if head == pending.request.after {
        return Ok(Fetched::AtHead(head));
    }
    let request = pending.request.for_target(head);
    let attempt = connection.run(|| source.page(&request)).map_err(failure)?;
    match (attempt.result, attempt.outcome.failure) {
        (_, Some(error)) => Err(failure(error)),
        (Some(Ok(page)), None) if page.request == request => Ok(Fetched::Page(page)),
        _ => Err(ReadFailure::Protocol),
    }
}

#[cfg(test)]
#[path = "../../../tests/retained/grant_backfill.rs"]
mod tests;
