use std::future::{poll_fn, Future};
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use axum::extract::ws::{CloseFrame, Message};
use axum::Error;
use futures_util::stream::SplitSink;
use futures_util::{Sink, SinkExt, Stream};
use nessa_product_values::ProductLane;
use nessa_protocol::product::generated::{
    PairingWaiting, PermissionReviewWaiting, ProductMethod, RuleChanged, SessionTermination,
    WorkspaceCommand, MAX_RECORD_RESPONSE_BYTES,
};
use nessa_protocol::product_contract::generated::SessionCloseReason;
use nessa_protocol::protocol::{OutgoingMessage, MAX_PAYLOAD_BYTES};
use nessa_timer::clock::{timeout, timeout_at, Elapsed, Instant};
use tokio::sync::mpsc::Receiver;
use tokio::sync::{oneshot, OwnedSemaphorePermit};

use super::app_mounts::AppMountGuard;
use super::failure;
use super::forwarding::number_review_notice;
use crate::conversation::application::RecordReadLease;
use crate::product::event_sequence::EventSequence;
use crate::product::passive_read::deadlines::RECORD_SEND_TIMEOUT;
use crate::product::refusals::nothing_done;
use crate::product::state::note_limit;
use crate::product::subscription::{SubscriptionDeliveries, SubscriptionFrame};
use crate::timer::clock;

#[derive(Clone, Copy)]
pub(super) enum ResponseClass {
    Control,
    Ordinary,
    Record,
    /// An MCP App's call (#348): a destructive one waits minutes on the
    /// person's review, so app calls have a lane of their own, and held calls
    /// never take the place of the read and the answer that would end them.
    App,
}

impl ResponseClass {
    /// The socket's own lane for a method, from the manifest's admission
    /// lane: controls and record reads have socket lanes of their own, as do
    /// app calls; every other lane shares the ordinary one. A method the
    /// manifest does not declare is ordinary.
    pub(super) fn for_method(method: &str) -> Self {
        Self::for_lane(
            ProductMethod::parse(method)
                .map(ProductMethod::lane)
                .unwrap_or(ProductLane::Requests),
        )
    }

    pub(super) fn for_lane(lane: ProductLane) -> Self {
        match lane {
            ProductLane::Controls => Self::Control,
            ProductLane::RecordReads => Self::Record,
            ProductLane::AppCalls => Self::App,
            ProductLane::Requests
            | ProductLane::Deletions
            | ProductLane::UploadBegins
            | ProductLane::ArtifactReads
            | ProductLane::ChangeReads => Self::Ordinary,
        }
    }
}

pub(super) struct QueuedResponse {
    pub(super) message: WireResponse,
    pub(super) _slot: Arc<OwnedSemaphorePermit>,
    // Record replies transfer this to QueuedRecordResponse, whose writer
    // releases delivery ownership before sending (R64).
    // The read adapter must not return it until its non-entered source thread
    // has finished and joined the SDK worker, including after caller timeout.
    pub(super) _record_work: Option<RecordReadLease>,
    // Held until this response is taken to send, with the slot: a mount's
    // cap lasts exactly as long as the lane place it reserved.
    pub(super) _mount: Option<AppMountGuard>,
}

pub(super) enum WireResponse {
    Board(Box<crate::product::provider_board::Ticket>),
    Ordinary(Box<OutgoingMessage>),
    Record {
        text: String,
    },
    /// A waiting-review snapshot. Its sequence number is taken when the
    /// writer sends it, so it follows the same order as a subscription frame.
    ReviewWaiting {
        payload: PermissionReviewWaiting,
        generation: u64,
    },
    PairingWaiting {
        payload: Box<PairingWaiting>,
        generation: u64,
    },
    /// A change asked of this connection's window, numbered the same way.
    /// Boxed, so a queued response stays as small as its record fields.
    WindowCommand {
        payload: Box<WorkspaceCommand>,
    },
    Pushed {
        name: &'static str,
        payload: Box<serde_json::Value>,
    },
    RuleChanged {
        payload: Box<RuleChanged>,
    },
}

impl WireResponse {
    pub(super) fn ordinary(message: OutgoingMessage) -> Self {
        Self::Ordinary(Box::new(message))
    }
    pub(super) fn record(text: String) -> Self {
        Self::Record { text }
    }
    pub(super) fn message(&self) -> Option<&OutgoingMessage> {
        match self {
            Self::Ordinary(message) => Some(message),
            _ => None,
        }
    }
}

// The lane owns its lifetime, including ordinary wire refusals of passive reads.
pub(super) struct QueuedRecordResponse {
    pub(super) message: WireResponse,
    pub(super) _slot: Option<Arc<OwnedSemaphorePermit>>,
    pub(super) _record_work: Option<RecordReadLease>,
    pub(super) _mount: Option<AppMountGuard>,
    pub(super) deadline: Instant,
}

impl QueuedRecordResponse {
    pub(super) fn new(response: QueuedResponse) -> Self {
        Self::owned(
            response.message,
            Some(response._slot),
            response._record_work,
            response._mount,
        )
    }

    // A refused admission owns delivery only, never a fabricated read permit.
    pub(super) fn refusal(message: OutgoingMessage) -> Self {
        Self::owned(WireResponse::ordinary(message), None, None, None)
    }

    pub(super) fn owned(
        message: WireResponse,
        slot: Option<Arc<OwnedSemaphorePermit>>,
        record_work: Option<RecordReadLease>,
        mount: Option<AppMountGuard>,
    ) -> Self {
        Self {
            message,
            _slot: slot,
            _record_work: record_work,
            _mount: mount,
            deadline: clock::now() + RECORD_SEND_TIMEOUT,
        }
    }
}

pub(super) enum ControlOutput {
    Response(Box<QueuedResponse>),
}

pub(super) enum WriterResponse {
    Record(Box<QueuedRecordResponse>),
    Queued(Box<QueuedResponse>),
    Refusal(Box<OutgoingMessage>),
    Subscription(Box<SubscriptionFrame>),
}

// One argument per lane the writer chooses between.
#[allow(clippy::too_many_arguments)]
pub(super) async fn write_authenticated<S>(
    mut sink: SplitSink<S, Message>,
    mut controls: Receiver<ControlOutput>,
    // The terminal close has its own one-value slot so a full control lane
    // cannot crowd it out. It is written after the controls already queued.
    close: oneshot::Receiver<SessionCloseReason>,
    mut refusals: Receiver<OutgoingMessage>,
    mut ordinary: Receiver<QueuedResponse>,
    mut records: Receiver<QueuedRecordResponse>,
    write_timeout: Duration,
    sequence: Arc<EventSequence>,
    subscriptions: Arc<SubscriptionDeliveries>,
) where
    S: Stream<Item = Result<Message, Error>> + Sink<Message> + Unpin,
{
    // Moving the record out of its lane observes its original deadline, not a
    // physical-send priority change. The retained-position bound is documented in
    // docs/design/authorized-record-reads.md, R62.
    let mut pending_record: Option<QueuedRecordResponse> = None;
    let mut close = Some(close);
    loop {
        let deadline = retained_delivery_deadline(&pending_record, &subscriptions);
        let next = tokio::select! {
            biased;
            () = wait_for_record_deadline(deadline), if deadline.is_some() => {
                note_elapsed_delivery(&pending_record, &subscriptions);
                break;
            },
            Some(response) = records.recv(), if pending_record.is_none() => {
                pending_record = Some(response);
                continue;
            },
            Some(control) = controls.recv() => match control {
                ControlOutput::Response(response) => Some(Ok(WriterResponse::Queued(response))),
            },
            reason = async { close.as_mut().expect("close selected while present").await }, if close.is_some() => {
                close = None;
                match reason {
                    Ok(reason) => Some(Err(reason)),
                    // The owner ended without a reason: drain what is queued.
                    Err(_) => continue,
                }
            },
            Some(response) = refusals.recv() => Some(Ok(WriterResponse::Refusal(Box::new(response)))),
            Some(response) = ordinary.recv() => Some(Ok(WriterResponse::Queued(Box::new(response)))),
            () = std::future::ready(()), if pending_record.is_some() =>
                Some(Ok(WriterResponse::Record(Box::new(pending_record.take().expect("pending record selected"))))),
            // Last: a subscription frame is a replacement that waits its turn;
            // the oldest offer goes first, so no subscription starves another.
            Some(frame) = async { subscriptions.take() }, if !subscriptions.is_closed() =>
                Some(Ok(WriterResponse::Subscription(Box::new(frame)))),
            () = subscriptions.changed(), if !subscriptions.is_closed() => continue,
            else => None,
        };
        let writing = async {
            match next {
                Some(Ok(WriterResponse::Record(response))) => {
                    send_record_queued(write_timeout, &mut sink, *response)
                        .await
                        .is_ok()
                }
                Some(Ok(WriterResponse::Queued(response))) => {
                    let QueuedResponse {
                        message,
                        _slot,
                        _record_work,
                        _mount,
                    } = *response;
                    let Some(message) = number_review_notice(message, &sequence) else {
                        return true;
                    };
                    send_queued(write_timeout, &mut sink, message).await.is_ok()
                }
                Some(Ok(WriterResponse::Subscription(frame))) => {
                    frame.write(&mut sink, write_timeout, &subscriptions).await
                }
                Some(Ok(WriterResponse::Refusal(message))) => {
                    send(write_timeout, &mut sink, *message).await.is_ok()
                }
                Some(Err(reason)) => {
                    close_session(write_timeout, &mut sink, reason).await;
                    false
                }
                None => false,
            }
        };
        tokio::pin!(writing);
        loop {
            let deadline = retained_delivery_deadline(&pending_record, &subscriptions);
            tokio::select! {
                biased;
                // Abandon this sink; a second frame must not follow a cancelled
                // physical write. Also observe a record arriving during it.
                () = wait_for_record_deadline(deadline), if deadline.is_some() => {
                    note_elapsed_delivery(&pending_record, &subscriptions);
                    return;
                },
                Some(response) = records.recv(), if pending_record.is_none() =>
                    pending_record = Some(response),
                () = subscriptions.changed(), if !subscriptions.is_closed() => {},
                succeeded = &mut writing => {
                    if !succeeded { return; }
                    break;
                },
            }
        }
    }
}

pub(super) fn retained_delivery_deadline(
    record: &Option<QueuedRecordResponse>,
    subscriptions: &SubscriptionDeliveries,
) -> Option<Instant> {
    [queued_record_deadline(record), subscriptions.deadline()]
        .into_iter()
        .flatten()
        .min()
}

pub(super) fn queued_record_deadline(response: &Option<QueuedRecordResponse>) -> Option<Instant> {
    response.as_ref().map(|response| response.deadline)
}

pub(super) async fn wait_for_record_deadline(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => clock::sleep_until(deadline).await,
        None => std::future::pending().await,
    }
}

// Tokio polls the inner future before its timer. Gate each continuation before
// it can admit source work or emit a frame, then reject completion at expiry.
pub(in crate::product) async fn within_deadline<F: Future>(
    deadline: Instant,
    work: F,
) -> Option<F::Output> {
    tokio::pin!(work);
    let guarded = poll_fn(|context| {
        if clock::now() >= deadline {
            Poll::Ready(None)
        } else {
            work.as_mut().poll(context).map(Some)
        }
    });
    timeout_at(deadline, guarded)
        .await
        .ok()
        .flatten()
        .filter(|_| clock::now() < deadline)
}

pub(super) fn missed_record_deadline<T>(value: Option<T>) -> Option<T> {
    if value.is_none() {
        note_limit("socket.record_delivery_deadline");
    }
    value
}

pub(super) fn note_elapsed_delivery(
    record: &Option<QueuedRecordResponse>,
    subscriptions: &SubscriptionDeliveries,
) {
    let now = clock::now();
    if queued_record_deadline(record).is_some_and(|deadline| now >= deadline) {
        note_limit("socket.record_delivery_deadline");
    }
    subscriptions.note_elapsed(now);
}

pub(super) fn rejected_lane<T>(
    limit: &'static str,
    result: Result<(), tokio::sync::mpsc::error::TrySendError<T>>,
) -> bool {
    match result {
        Ok(()) => false,
        Err(tokio::sync::mpsc::error::TrySendError::Full(_)) => {
            note_limit(limit);
            true
        }
        Err(tokio::sync::mpsc::error::TrySendError::Closed(_)) => true,
    }
}

/// Queue a refusal, or park it in `waiting` when the lane is full rather than
/// closing the socket: a client that asks for more than its slots is told so,
/// frame by frame. While one waits the socket reads no further frame, and
/// still polls its writer, expiry, shutdown and finished requests; the loop
/// sends it once the writer takes the one ahead
/// (`a_waiting_refusal_does_not_stop_the_socket_closing`). Answers whether
/// the socket must close: the writer is gone, or, never on a path the loop
/// takes, a second refusal found the place taken.
pub(super) fn refuse_or_wait(
    lane: &tokio::sync::mpsc::Sender<OutgoingMessage>,
    waiting: &mut Option<OutgoingMessage>,
    refusal: OutgoingMessage,
) -> bool {
    match lane.try_send(refusal) {
        Ok(()) => false,
        Err(tokio::sync::mpsc::error::TrySendError::Full(refusal)) => {
            note_limit("socket.refusal_lane");
            waiting.replace(refusal).is_some()
        }
        Err(tokio::sync::mpsc::error::TrySendError::Closed(_)) => true,
    }
}

pub(super) async fn send_error<S: Sink<Message> + Unpin>(
    write_timeout: Duration,
    socket: &mut S,
    request_id: &str,
    code: &str,
) -> Result<(), ()> {
    let refusal = match code {
        "authentication_required" => nothing_done(request_id, code),
        _ => failure(request_id, code),
    };
    send(write_timeout, socket, refusal).await
}

pub(in crate::product) async fn send<S: Sink<Message> + Unpin>(
    write_timeout: Duration,
    socket: &mut S,
    message: OutgoingMessage,
) -> Result<(), ()> {
    let text = ordinary_text(message)?;
    write_budget(timeout(write_timeout, send_text(socket, text)).await)?
}

/// An elapsed write is `socket.write_timeout`. A finished send keeps its result.
/// `a_stalled_write_names_the_write_timeout`, `a_stalled_close_names_the_write_timeout`.
pub(super) fn write_budget<T>(result: Result<T, Elapsed>) -> Result<T, ()> {
    result.map_err(|_| {
        note_limit("socket.write_timeout");
    })
}

/// An ordinary message's wire text, refused past the ordinary encoded ceiling.
pub(super) fn ordinary_text(message: OutgoingMessage) -> Result<String, ()> {
    let text = message.to_wire_text().map_err(|_| ())?;
    if text.len() > MAX_PAYLOAD_BYTES as usize {
        note_limit("product.max_payload_bytes");
        return Err(());
    }
    Ok(text)
}

pub(super) async fn send_queued<S: Sink<Message> + Unpin>(
    write_timeout: Duration,
    socket: &mut S,
    message: WireResponse,
) -> Result<(), ()> {
    match message {
        WireResponse::Board(ticket) => {
            let (message, _guards) = ticket.deliver().await;
            send(write_timeout, socket, message).await
        }
        WireResponse::Ordinary(message) => send(write_timeout, socket, *message).await,
        WireResponse::Record { text } => {
            if text.len() > MAX_RECORD_RESPONSE_BYTES {
                note_limit("product.max_record_response_bytes");
                return Err(());
            }
            socket
                .send(Message::Text(text.into()))
                .await
                .map_err(|_| ())
        }
        // Numbered before it reaches here. A snapshot that was not is not a
        // record and is not sent on this path.
        WireResponse::ReviewWaiting { .. }
        | WireResponse::PairingWaiting { .. }
        | WireResponse::WindowCommand { .. }
        | WireResponse::Pushed { .. }
        | WireResponse::RuleChanged { .. } => Err(()),
    }
}

pub(super) async fn send_record_queued<S: Sink<Message> + Unpin>(
    write_timeout: Duration,
    socket: &mut S,
    response: QueuedRecordResponse,
) -> Result<(), ()> {
    let QueuedRecordResponse {
        message,
        _slot: slot,
        _record_work: record_work,
        _mount: mount,
        deadline,
    } = response;
    // The response's slot and read lease are given back as soon as its frame
    // is encoded and checked, before any call that can write a byte: a
    // WebSocket can write inside `start_send` (a pong due after the peer's
    // ping), so no flush order is relied on. After physical source completion,
    // a client waiting for the answer finds capacity free for its next read
    // (row R64). An encoding refusal gives delivery ownership back at once.
    let text = match message {
        WireResponse::Ordinary(message) => {
            let text = ordinary_text(*message)?;
            drop((slot, record_work, mount));
            return match within_deadline(deadline, timeout(write_timeout, send_text(socket, text)))
                .await
            {
                None => {
                    note_limit("socket.record_delivery_deadline");
                    Err(())
                }
                Some(timed) => write_budget(timed)?.map_err(|_| ()),
            };
        }
        WireResponse::Record { text } => text,
        // The record lane carries the five passive methods' answers only:
        // review snapshots go on the ordinary lane, so this arm is never
        // reached. It is still delivered as `send_queued` would, under this
        // response's deadline, rather than dropped.
        message @ (WireResponse::Board(_)
        | WireResponse::ReviewWaiting { .. }
        | WireResponse::PairingWaiting { .. }
        | WireResponse::WindowCommand { .. }
        | WireResponse::Pushed { .. }
        | WireResponse::RuleChanged { .. }) => {
            drop((slot, record_work, mount));
            return missed_record_deadline(
                within_deadline(deadline, send_queued(write_timeout, socket, message)).await,
            )
            .ok_or(())?;
        }
    };
    if text.len() > MAX_RECORD_RESPONSE_BYTES {
        note_limit("product.max_record_response_bytes");
        return Err(());
    }
    drop((slot, record_work, mount));
    missed_record_deadline(within_deadline(deadline, send_text(socket, text)).await).ok_or(())?
}

/// Send one text frame and flush it.
pub(super) async fn send_text<S: Sink<Message> + Unpin>(
    socket: &mut S,
    text: String,
) -> Result<(), ()> {
    socket
        .send(Message::Text(text.into()))
        .await
        .map_err(|_| ())
}

pub(in crate::product) async fn close_session<S: Sink<Message> + Unpin>(
    write_timeout: Duration,
    socket: &mut S,
    reason: SessionCloseReason,
) {
    let close = Message::Close(Some(CloseFrame {
        code: reason.web_socket_code(),
        reason: serde_json::to_string(&SessionTermination {
            code: reason,
            retryable: reason.retryable(),
            retry_after_ms: None,
        })
        .expect("fixed termination serializes")
        .into(),
    }));
    let _ = write_budget(timeout(write_timeout, socket.send(close)).await);
}

/// Give a waiting-review snapshot the next event number. Any other message
/// is unchanged. `None` when the numbering is spent: the socket keeps going,
/// and a later change of the set is sent with a number if one remains.
fn number_review_notice(
    message: WireResponse,
    sequence: &EventSequence,
) -> Option<WireResponse> {
    if let WireResponse::Pushed { name, payload } = &message {
        let seq = sequence.next()?;
        let frame = EventFrame::push(name, payload.as_ref(), seq, 0).ok()?;
        return Some(WireResponse::ordinary(OutgoingMessage::Event(frame)));
    }
    if let WireResponse::WindowCommand { payload } = &message {
        let seq = sequence.next()?;
        let frame = EventFrame::push(
            product_event::WORKSPACE_COMMAND,
            payload,
            seq,
            payload.command_id,
        )
        .ok()?;
        return Some(WireResponse::ordinary(OutgoingMessage::Event(frame)));
    }
    if let WireResponse::PairingWaiting {
        payload,
        generation,
    } = &message
    {
        let seq = sequence.next()?;
        let frame =
            EventFrame::push(product_event::PAIRING_WAITING, payload, seq, *generation).ok()?;
        return Some(WireResponse::ordinary(OutgoingMessage::Event(frame)));
    }
    if let WireResponse::RuleChanged { payload } = &message {
        let seq = sequence.next()?;
        let frame = EventFrame::push(product_event::RULE_CHANGED, payload, seq, 0).ok()?;
        return Some(WireResponse::ordinary(OutgoingMessage::Event(frame)));
    }
    let WireResponse::ReviewWaiting {
        payload,
        generation,
    } = message
    else {
        return Some(message);
    };
    let seq = sequence.next()?;
    let frame = EventFrame::push(
        product_event::PERMISSION_REVIEW_WAITING,
        &payload,
        seq,
        generation,
    )
    .ok()?;
    Some(WireResponse::ordinary(OutgoingMessage::Event(frame)))
}
