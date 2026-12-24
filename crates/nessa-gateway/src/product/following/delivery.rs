use crate::product::event_sequence::EventSequence;
use nessa_product_values::limits::MAX_CONNECTION_FOLLOWS;
use nessa_protocol::protocol::{EventFrame, OutgoingMessage};
use nessa_timer::clock::Instant;
use serde_json::Value;
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::{oneshot, Notify};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::product) enum Deadline {
    None,
    Last(Instant),
}

impl Deadline {
    pub(in crate::product) fn at(self) -> Option<Instant> {
        match self {
            Self::None => None,
            Self::Last(at) => Some(at),
        }
    }

    pub(in crate::product) fn last(self) -> bool {
        matches!(self, Self::Last(_))
    }
}
pub(in crate::product) enum Outgoing {
    Reply(OutgoingMessage),
    Event { name: &'static str, payload: Value },
}

struct Offered {
    outgoing: Outgoing,
    order: u64,
    deadline: Deadline,
    written: oneshot::Sender<()>,
}

const ANSWER: &str = "answer-";

struct Slot {
    id: String,
    offered: Option<Offered>,
    in_flight: Option<Option<Instant>>,
}

struct State {
    slots: Vec<Slot>,
    order: u64,
    closed: bool,
}

pub(in crate::product) struct Deliveries {
    state: Mutex<State>,
    ready: Notify,
    sequence: Arc<EventSequence>,
}
pub(in crate::product) struct FollowFrame {
    pub id: String,
    pub message: OutgoingMessage,
    pub deadline: Deadline,
    pub written: Written,
}
pub(in crate::product) struct Written {
    sender: oneshot::Sender<()>,
}

impl Written {
    pub fn told(self) {
        let _ = self.sender.send(());
    }
}

impl Deliveries {
    pub fn new(sequence: Arc<EventSequence>) -> Self {
        Self {
            state: Mutex::new(State {
                slots: Vec::with_capacity(MAX_CONNECTION_FOLLOWS),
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
    pub fn offer(&self, id: &str, outgoing: Outgoing, deadline: Deadline) -> oneshot::Receiver<()> {
        let (written, receiver) = oneshot::channel();
        let offered = Offered {
            outgoing,
            order: 0,
            deadline,
            written,
        };
        let mut state = self.lock();
        let order = state.order.wrapping_add(1);
        state.order = order;
        let unplaced = match state.slots.iter_mut().find(|place| place.id == id) {
            Some(place) => place.offered.replace(Offered { order, ..offered }),
            None => Some(offered),
        };
        drop(state);
        drop(unplaced);
        self.ready.notify_one();
        receiver
    }

    pub fn answer(&self, message: OutgoingMessage, reply_by: Instant) {
        let (written, _) = oneshot::channel();
        let mut state = self.lock();
        if state.closed {
            return;
        }
        let order = state.order.wrapping_add(1);
        state.order = order;
        state.slots.push(Slot {
            id: format!("{ANSWER}{order}"),
            offered: Some(Offered {
                outgoing: Outgoing::Reply(message),
                order,
                deadline: Deadline::Last(reply_by),
                written,
            }),
            in_flight: None,
        });
        drop(state);
        self.ready.notify_one();
    }

    pub fn answers_waiting(&self) -> usize {
        let state = self.lock();
        let answers = state.slots.iter();
        answers.filter(|slot| slot.id.starts_with(ANSWER)).count()
    }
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
    pub fn take(&self) -> Option<FollowFrame> {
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
        Some(FollowFrame {
            id: place.id.clone(),
            message,
            deadline: offered.deadline,
            written: Written {
                sender: offered.written,
            },
        })
    }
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
    pub fn is_closed(&self) -> bool {
        self.lock().closed
    }
    pub async fn changed(&self) {
        self.ready.notified().await;
    }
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

    fn deliveries() -> Deliveries {
        Deliveries::new(Arc::new(EventSequence::default()))
    }

    fn event(n: u64) -> Outgoing {
        Outgoing::Event {
            name: "follows.changed",
            payload: Value::from(n),
        }
    }

    #[test]
    fn the_oldest_offer_is_taken_first_and_one_at_a_time_per_follow() {
        let deliveries = deliveries();
        assert!(deliveries.reserve("1"));
        assert!(deliveries.reserve("2"));
        let _first = deliveries.offer("2", event(1), Deadline::None);
        let _second = deliveries.offer("1", event(2), Deadline::None);
        let taken = deliveries.take().unwrap();
        assert_eq!(taken.id, "2");
        let OutgoingMessage::Event(frame) = &taken.message else {
            panic!("an event")
        };
        assert_eq!(frame.payload, Value::from(1));
        let next = deliveries.take().unwrap();
        assert_eq!(next.id, "1");
        let _third = deliveries.offer("2", event(3), Deadline::None);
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
        let withdrawn = deliveries.offer("1", event(1), Deadline::None);
        assert!(deliveries.withdraw("1"));
        assert!(withdrawn.await.is_err(), "never written");
        assert!(deliveries.take().is_none());
        let written = deliveries.offer("1", event(2), Deadline::None);
        let frame = deliveries.take().unwrap();
        assert!(!deliveries.withdraw("1"));
        frame.written.told();
        assert!(written.await.is_ok());
    }

    #[test]
    fn a_retired_follow_offers_nothing_more() {
        let deliveries = deliveries();
        assert!(deliveries.reserve("1"));
        let _offer = deliveries.offer("1", event(1), Deadline::None);
        deliveries.retire("1");
        assert!(deliveries.take().is_none());
        assert_eq!(deliveries.places(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn the_last_frame_carries_a_deadline_through_their_write() {
        let deliveries = deliveries();
        assert!(deliveries.reserve("1"));
        let _view = deliveries.offer("1", event(1), Deadline::None);
        assert_eq!(deliveries.deadline(), None);
        let frame = deliveries.take().unwrap();
        deliveries.sent(&frame.id, false);
        let deadline = Instant::now() + std::time::Duration::from_secs(1);
        let reply = OutgoingMessage::Response(ResponseFrame::failure("r", "x", "x"));
        let _end = deliveries.offer("1", Outgoing::Reply(reply), Deadline::Last(deadline));
        assert_eq!(deliveries.deadline(), Some(deadline));
        let terminal = deliveries.take().unwrap();
        assert_eq!(terminal.deadline, Deadline::Last(deadline));
        assert_eq!(deliveries.deadline(), Some(deadline), "while it is written");
        deliveries.sent(&terminal.id, terminal.deadline.last());
        assert_eq!(deliveries.deadline(), None);
        assert_eq!(deliveries.places(), 0);
    }

    #[test]
    fn events_continue_the_shared_socket_sequence() {
        let sequence = Arc::new(EventSequence::default());
        let deliveries = Deliveries::new(sequence.clone());
        assert!(deliveries.reserve("1"));
        let before = sequence.next().unwrap();
        let _offer = deliveries.offer("1", event(1), Deadline::None);
        let OutgoingMessage::Event(frame) = deliveries.take().unwrap().message else {
            panic!("an event")
        };
        assert_eq!(frame.seq, before + 1);
    }
}
