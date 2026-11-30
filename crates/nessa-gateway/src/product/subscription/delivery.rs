//! Each subscription's one frame on its way to the connection's single writer.
//!
//! A subscription offers one frame at a time and waits for the writer to
//! write it (`offer`, then the returned receiver). The writer takes the
//! oldest offer (`take`), so one busy subscription cannot starve another, and
//! says when it is written (`SubscriptionFrame::written`). An offer the writer
//! has not taken can be withdrawn (`withdraw`, row S10) or retired with its
//! subscription (`retire`, row S16): a frame the writer took first is written
//! first (`the_oldest_offer_is_taken_first_and_one_at_a_time_per_subscription`);
//! none is taken after (`a_retired_subscription_offers_nothing_more`).
//!
//! The subscribe reply and a terminal frame carry a deadline the writer
//! keeps: missing it closes the socket. A view frame's deadline is its
//! subscription's to keep, by withdrawing it.

use super::super::event_sequence::EventSequence;
use nessa_protocol::product::generated::{
    MAX_CONNECTION_CONVERSATION_SUBSCRIPTIONS, MAX_CONNECTION_LIST_SUBSCRIPTIONS,
};
use nessa_protocol::protocol::{EventFrame, OutgoingMessage};
use serde_json::Value;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use tokio::{
    sync::{oneshot, Notify, OwnedSemaphorePermit},
    time::Instant,
};

/// The deadline the writer keeps for a frame, and whether it is the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::product) enum Deadline {
    /// A view or list frame: its subscription withdraws it if it is late.
    None,
    /// The subscribe reply: written by then or the socket closes, so a
    /// client is never left without the identity of a live subscription
    /// (row S31). The subscription goes on.
    Reply(Instant),
    /// The subscription's last frame (a refusal or its end): written by
    /// then or the socket closes. Its place ends once it is written.
    Last(Instant),
}

impl Deadline {
    pub(in crate::product) fn at(self) -> Option<Instant> {
        match self {
            Self::None => None,
            Self::Reply(at) | Self::Last(at) => Some(at),
        }
    }

    pub(in crate::product) fn last(self) -> bool {
        matches!(self, Self::Last(_))
    }
}

/// What a subscription sends: its reply, or one of its events.
pub(in crate::product) enum Outgoing {
    Reply(OutgoingMessage),
    Event { name: &'static str, payload: Value },
}

struct Offered {
    outgoing: Outgoing,
    order: u64,
    deadline: Deadline,
    written: oneshot::Sender<()>,
    // The subscribe request's socket slot, held until its reply is written.
    slot: Option<Arc<OwnedSemaphorePermit>>,
    // A request's answer, owed until the writer takes it.
    owed: Option<Owed>,
}

/// One admitted request that a subscription's task answers, owed exactly one
/// answer. Whatever ends it unanswered (its subscription retired or ended,
/// its task gone, its answer withdrawn before the writer took it) drops it,
/// and a dropped `Owed` answers with its refusal through a place of its own.
/// The writer taking the answer pays it. So no admitted request is left
/// without an answer while the socket stays open.
pub(in crate::product) struct Owed {
    deliveries: Weak<SubscriptionDeliveries>,
    unanswered: Option<OutgoingMessage>,
    reply_by: Instant,
    slot: Option<Arc<OwnedSemaphorePermit>>,
}

impl Owed {
    /// `unanswered` is sent, by `reply_by`, if nothing else answers.
    pub fn new(
        deliveries: &Arc<SubscriptionDeliveries>,
        unanswered: OutgoingMessage,
        reply_by: Instant,
        slot: Arc<OwnedSemaphorePermit>,
    ) -> Self {
        Self {
            deliveries: Arc::downgrade(deliveries),
            unanswered: Some(unanswered),
            reply_by,
            slot: Some(slot),
        }
    }

    pub fn reply_by(&self) -> Instant {
        self.reply_by
    }

    /// The writer took its answer: nothing more is owed.
    fn paid(mut self) -> Option<Arc<OwnedSemaphorePermit>> {
        self.unanswered = None;
        self.slot.take()
    }
}

impl Drop for Owed {
    fn drop(&mut self) {
        let Some(unanswered) = self.unanswered.take() else {
            return;
        };
        if let Some(deliveries) = self.deliveries.upgrade() {
            deliveries.answer(unanswered, self.reply_by, self.slot.take());
        }
    }
}

struct Slot {
    id: String,
    offered: Option<Offered>,
    // The deadline of the frame the writer is writing, if it keeps one.
    in_flight: Option<Option<Instant>>,
}

struct State {
    slots: Vec<Slot>,
    order: u64,
    closed: bool,
}

pub(in crate::product) struct SubscriptionDeliveries {
    state: Mutex<State>,
    ready: Notify,
    sequence: Arc<EventSequence>,
}

/// One frame the writer took. Its request slot goes with it.
pub(in crate::product) struct SubscriptionFrame {
    pub id: String,
    pub message: OutgoingMessage,
    pub deadline: Deadline,
    pub written: Written,
}

/// Told once the frame is written; dropped unwritten, its subscription learns
/// that it never will be.
pub(in crate::product) struct Written {
    sender: oneshot::Sender<()>,
    _slot: Option<Arc<OwnedSemaphorePermit>>,
}

impl Written {
    /// The writer wrote it: its subscription may read again.
    pub fn told(self) {
        let _ = self.sender.send(());
    }
}

impl SubscriptionDeliveries {
    /// Events continue `sequence`, the socket's one event numbering.
    pub fn new(sequence: Arc<EventSequence>) -> Self {
        Self {
            state: Mutex::new(State {
                slots: Vec::with_capacity(
                    MAX_CONNECTION_CONVERSATION_SUBSCRIPTIONS + MAX_CONNECTION_LIST_SUBSCRIPTIONS,
                ),
                order: 0,
                closed: false,
            }),
            ready: Notify::new(),
            sequence,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A place for subscription `id`. False once the connection closed.
    pub fn reserve(&self, id: &str) -> bool {
        let mut state = self.lock();
        if state.closed {
            return false;
        }
        state.slots.push(Slot {
            id: id.to_owned(),
            offered: None,
            in_flight: None,
        });
        true
    }

    /// Offer `id`'s next frame. The receiver resolves once the writer wrote
    /// it, and fails if it never will be: withdrawn, retired, or the socket
    /// gone. A subscription offers one frame at a time.
    pub fn offer(
        &self,
        id: &str,
        outgoing: Outgoing,
        deadline: Deadline,
        slot: Option<Arc<OwnedSemaphorePermit>>,
    ) -> oneshot::Receiver<()> {
        self.offered(id, outgoing, deadline, slot, None)
    }

    /// Offer `id`'s answer to the request `owed` stands for. Never written,
    /// `owed` answers it instead.
    pub fn offer_owed(
        &self,
        id: &str,
        outgoing: Outgoing,
        deadline: Deadline,
        owed: Owed,
    ) -> oneshot::Receiver<()> {
        self.offered(id, outgoing, deadline, None, Some(owed))
    }

    fn offered(
        &self,
        id: &str,
        outgoing: Outgoing,
        deadline: Deadline,
        slot: Option<Arc<OwnedSemaphorePermit>>,
        owed: Option<Owed>,
    ) -> oneshot::Receiver<()> {
        let (written, receiver) = oneshot::channel();
        let offered = Offered {
            outgoing,
            order: 0,
            deadline,
            written,
            slot,
            owed,
        };
        let mut state = self.lock();
        let order = state.order.wrapping_add(1);
        state.order = order;
        // An `Owed` answers through this lock when dropped, so whatever
        // this replaces, or an offer with no place, is dropped after it.
        let unplaced = match state.slots.iter_mut().find(|place| place.id == id) {
            Some(place) => place.offered.replace(Offered { order, ..offered }),
            None => Some(offered),
        };
        drop(state);
        drop(unplaced);
        self.ready.notify_one();
        receiver
    }

    /// An owed request's own answer, in a place of its own that ends once it
    /// is written. Nothing once the connection closed.
    fn answer(
        &self,
        message: OutgoingMessage,
        reply_by: Instant,
        slot: Option<Arc<OwnedSemaphorePermit>>,
    ) {
        let (written, _) = oneshot::channel();
        let mut state = self.lock();
        if state.closed {
            return;
        }
        let order = state.order.wrapping_add(1);
        state.order = order;
        state.slots.push(Slot {
            // Subscription ids are decimal, so this place's id is never one.
            id: format!("owed-{order}"),
            offered: Some(Offered {
                outgoing: Outgoing::Reply(message),
                order,
                deadline: Deadline::Last(reply_by),
                written,
                slot,
                owed: None,
            }),
            in_flight: None,
        });
        drop(state);
        self.ready.notify_one();
    }

    /// Take back `id`'s offer if the writer has not taken it. True when it
    /// was taken back: it will never be written.
    pub fn withdraw(&self, id: &str) -> bool {
        let mut state = self.lock();
        let withdrawn = state
            .slots
            .iter_mut()
            .find(|place| place.id == id)
            .and_then(|place| place.offered.take());
        drop(state);
        withdrawn.is_some()
    }

    /// The oldest offer, for the writer to write now.
    pub fn take(&self) -> Option<SubscriptionFrame> {
        let mut state = self.lock();
        let position = state
            .slots
            .iter()
            .enumerate()
            .filter(|(_, place)| place.in_flight.is_none())
            .filter_map(|(position, place)| Some((position, place.offered.as_ref()?.order)))
            .min_by_key(|(_, order)| *order)
            .map(|(position, _)| position)?;
        let message = match &state.slots[position]
            .offered
            .as_ref()
            .expect("selected offer")
            .outgoing
        {
            Outgoing::Reply(_) => None,
            Outgoing::Event { name, payload } => Some(
                EventFrame::push(name, payload, self.sequence.next()?, 0)
                    .expect("a JSON value serializes"),
            ),
        };
        let place = &mut state.slots[position];
        let offered = place.offered.take().expect("selected offer");
        place.in_flight = Some(offered.deadline.at());
        let message = match (message, offered.outgoing) {
            (Some(event), _) => OutgoingMessage::Event(event),
            (None, Outgoing::Reply(reply)) => reply,
            (None, Outgoing::Event { .. }) => unreachable!("an event was framed above"),
        };
        Some(SubscriptionFrame {
            id: place.id.clone(),
            message,
            deadline: offered.deadline,
            written: Written {
                sender: offered.written,
                _slot: offered.slot.or_else(|| offered.owed.and_then(Owed::paid)),
            },
        })
    }

    /// The writer finished `id`'s frame. The last one ends its place.
    pub fn sent(&self, id: &str, last: bool) {
        let mut state = self.lock();
        let mut ended = Vec::new();
        if last {
            if let Some(position) = state.slots.iter().position(|place| place.id == id) {
                ended.push(state.slots.remove(position));
            }
        } else if let Some(place) = state.slots.iter_mut().find(|place| place.id == id) {
            place.in_flight = None;
        }
        drop(state);
        drop(ended);
        self.ready.notify_one();
    }

    /// End `id` here: its offer, if not taken, is never written.
    pub fn retire(&self, id: &str) {
        let mut state = self.lock();
        let mut retired = Vec::new();
        if let Some(position) = state.slots.iter().position(|place| place.id == id) {
            retired.push(state.slots.remove(position));
        }
        drop(state);
        drop(retired);
        self.ready.notify_one();
    }

    /// The earliest deadline the writer keeps, offered or being written.
    pub fn deadline(&self) -> Option<Instant> {
        self.lock()
            .slots
            .iter()
            .flat_map(|place| {
                [
                    place
                        .offered
                        .as_ref()
                        .and_then(|offered| offered.deadline.at()),
                    place.in_flight.flatten(),
                ]
            })
            .flatten()
            .min()
    }

    /// Whether `id` still has a place: not yet ended, or its last frame not
    /// yet written.
    pub fn has(&self, id: &str) -> bool {
        self.lock().slots.iter().any(|place| place.id == id)
    }

    pub fn is_closed(&self) -> bool {
        self.lock().closed
    }

    /// The single writer consumes stored permits before checking `take`.
    pub async fn changed(&self) {
        self.ready.notified().await;
    }

    /// The connection is gone: nothing more is offered or written.
    pub fn close(&self) {
        let mut state = self.lock();
        state.closed = true;
        let slots = std::mem::take(&mut state.slots);
        drop(state);
        drop(slots);
        self.ready.notify_one();
    }

    #[cfg(test)]
    pub fn places(&self) -> usize {
        self.lock().slots.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_protocol::protocol::ResponseFrame;

    fn deliveries() -> SubscriptionDeliveries {
        SubscriptionDeliveries::new(Arc::new(EventSequence::default()))
    }

    fn event(n: u64) -> Outgoing {
        Outgoing::Event {
            name: "conversation.view",
            payload: Value::from(n),
        }
    }

    #[test]
    fn the_oldest_offer_is_taken_first_and_one_at_a_time_per_subscription() {
        let deliveries = deliveries();
        assert!(deliveries.reserve("1"));
        assert!(deliveries.reserve("2"));
        let _first = deliveries.offer("2", event(1), Deadline::None, None);
        let _second = deliveries.offer("1", event(2), Deadline::None, None);
        let taken = deliveries.take().unwrap();
        assert_eq!(taken.id, "2");
        let OutgoingMessage::Event(frame) = &taken.message else {
            panic!("an event")
        };
        assert_eq!(frame.payload, Value::from(1));
        let next = deliveries.take().unwrap();
        assert_eq!(next.id, "1");
        let _third = deliveries.offer("2", event(3), Deadline::None, None);
        assert!(
            deliveries.take().is_none(),
            "2 has a frame being written already"
        );
        deliveries.sent("2", false);
        assert_eq!(deliveries.take().unwrap().id, "2");
    }

    #[tokio::test]
    async fn a_withdrawn_offer_is_never_written_and_a_taken_one_cannot_be_withdrawn() {
        let deliveries = deliveries();
        assert!(deliveries.reserve("1"));
        let withdrawn = deliveries.offer("1", event(1), Deadline::None, None);
        assert!(deliveries.withdraw("1"));
        assert!(withdrawn.await.is_err(), "never written");
        assert!(deliveries.take().is_none());
        let written = deliveries.offer("1", event(2), Deadline::None, None);
        let frame = deliveries.take().unwrap();
        assert!(!deliveries.withdraw("1"));
        frame.written.told();
        assert!(written.await.is_ok());
    }

    #[test]
    fn a_retired_subscription_offers_nothing_more() {
        let deliveries = deliveries();
        assert!(deliveries.reserve("1"));
        let _offer = deliveries.offer("1", event(1), Deadline::None, None);
        deliveries.retire("1");
        assert!(deliveries.take().is_none());
        assert_eq!(deliveries.places(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn the_reply_and_the_last_frame_carry_a_deadline_through_their_write() {
        let deliveries = deliveries();
        assert!(deliveries.reserve("1"));
        let _view = deliveries.offer("1", event(1), Deadline::None, None);
        assert_eq!(deliveries.deadline(), None);
        let frame = deliveries.take().unwrap();
        deliveries.sent(&frame.id, false);
        let deadline = Instant::now() + std::time::Duration::from_secs(1);
        let reply = OutgoingMessage::Response(ResponseFrame::failure("r", "x", "x"));
        // The subscribe reply keeps its deadline and leaves the place open.
        let answer = OutgoingMessage::Response(ResponseFrame::failure("s", "x", "x"));
        let _reply = deliveries.offer(
            "1",
            Outgoing::Reply(answer),
            Deadline::Reply(deadline),
            None,
        );
        assert_eq!(deliveries.deadline(), Some(deadline));
        let replied = deliveries.take().unwrap();
        assert_eq!(replied.deadline, Deadline::Reply(deadline));
        assert_eq!(deliveries.deadline(), Some(deadline), "while it is written");
        deliveries.sent(&replied.id, replied.deadline.last());
        assert_eq!(deliveries.deadline(), None);
        assert_eq!(deliveries.places(), 1);
        let _end = deliveries.offer("1", Outgoing::Reply(reply), Deadline::Last(deadline), None);
        assert_eq!(deliveries.deadline(), Some(deadline));
        let terminal = deliveries.take().unwrap();
        assert_eq!(terminal.deadline, Deadline::Last(deadline));
        assert_eq!(deliveries.deadline(), Some(deadline), "while it is written");
        deliveries.sent(&terminal.id, terminal.deadline.last());
        assert_eq!(deliveries.deadline(), None);
        assert_eq!(deliveries.places(), 0);
    }

    async fn owed(deliveries: &Arc<SubscriptionDeliveries>, request: &str) -> Owed {
        let permit = Arc::new(tokio::sync::Semaphore::new(1))
            .acquire_owned()
            .await
            .unwrap();
        Owed::new(
            deliveries,
            OutgoingMessage::Response(ResponseFrame::failure(request, "unknown", "unknown")),
            Instant::now() + std::time::Duration::from_secs(1),
            Arc::new(permit),
        )
    }

    fn answered(frame: &SubscriptionFrame) -> &str {
        let OutgoingMessage::Response(response) = &frame.message else {
            panic!("a response")
        };
        &response.id
    }

    #[tokio::test]
    async fn an_owed_answer_its_subscription_ended_before_the_writer_took_answers_itself() {
        let deliveries = Arc::new(deliveries());
        assert!(deliveries.reserve("1"));
        let reply = OutgoingMessage::Response(ResponseFrame::failure("page", "x", "x"));
        let owed_reply = owed(&deliveries, "page").await;
        let _offer = deliveries.offer_owed(
            "1",
            Outgoing::Reply(reply),
            Deadline::Reply(owed_reply.reply_by()),
            owed_reply,
        );
        deliveries.retire("1");
        let frame = deliveries.take().expect("the owed answer");
        assert_eq!(answered(&frame), "page");
        assert!(frame.deadline.last(), "its place ends once written");
        deliveries.sent(&frame.id, frame.deadline.last());
        assert!(deliveries.take().is_none());
        assert_eq!(deliveries.places(), 0);
        // One held by a task that went, or never offered, answers too.
        drop(owed(&deliveries, "held").await);
        assert_eq!(answered(&deliveries.take().unwrap()), "held");
        // An offer with no place answers through its own.
        let gone = owed(&deliveries, "late").await;
        let _late = deliveries.offer_owed(
            "9",
            Outgoing::Reply(OutgoingMessage::Response(ResponseFrame::failure(
                "late", "x", "x",
            ))),
            Deadline::None,
            gone,
        );
        assert_eq!(answered(&deliveries.take().unwrap()), "late");
    }

    #[tokio::test]
    async fn an_owed_answer_the_writer_took_is_paid_and_a_closed_socket_owes_nothing() {
        let deliveries = Arc::new(deliveries());
        assert!(deliveries.reserve("1"));
        let reply = OutgoingMessage::Response(ResponseFrame::failure("page", "x", "x"));
        let owed_reply = owed(&deliveries, "page").await;
        let _offer = deliveries.offer_owed("1", Outgoing::Reply(reply), Deadline::None, owed_reply);
        let frame = deliveries.take().unwrap();
        deliveries.retire("1");
        drop(frame);
        assert!(deliveries.take().is_none(), "answered once");
        let held = owed(&deliveries, "held").await;
        deliveries.close();
        drop(held);
        assert!(deliveries.take().is_none());
    }

    #[test]
    fn events_continue_the_shared_socket_sequence() {
        let sequence = Arc::new(EventSequence::default());
        let deliveries = SubscriptionDeliveries::new(sequence.clone());
        assert!(deliveries.reserve("1"));
        let before = sequence.next().unwrap();
        let _offer = deliveries.offer("1", event(1), Deadline::None, None);
        let OutgoingMessage::Event(frame) = deliveries.take().unwrap().message else {
            panic!("an event")
        };
        assert_eq!(frame.seq, before + 1);
    }
}
