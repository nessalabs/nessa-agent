use super::delivery::{Deadline, Deliveries, Outgoing};
use crate::product::state::note_limit;
use async_trait::async_trait;
use nessa_contract_desk::shapes::{FollowRefusal, FollowsChanged, FollowsEnded};
use nessa_gateway_follows::{Ended, Outlet, Refusal, Told, Writer, Written};
use nessa_product_values::limits::{FOLLOW_WRITE_MS, MAX_PAYLOAD_BYTES};
use nessa_protocol::protocol::{EventFrame, OutgoingMessage};
use nessa_timer::clock::{self, Instant};
use serde_json::Value;
use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, OnceLock,
    },
    time::Duration,
};

pub(super) const WRITE_TIMEOUT: Duration = Duration::from_millis(FOLLOW_WRITE_MS);

pub(super) struct SocketWriter {
    deliveries: Arc<Deliveries>,
    outlets: AtomicU64,
}

impl SocketWriter {
    pub fn new(deliveries: Arc<Deliveries>) -> Self {
        Self {
            deliveries,
            outlets: AtomicU64::new(0),
        }
    }
}

impl Writer for SocketWriter {
    type Outlet = SocketOutlet;

    fn outlet(&self, follow_id: &str) -> Option<SocketOutlet> {
        let slot = format!("follow-{}", self.outlets.fetch_add(1, Ordering::Relaxed));
        self.deliveries.reserve(&slot).then(|| SocketOutlet {
            deliveries: self.deliveries.clone(),
            follow_id: follow_id.to_owned(),
            slot: Some(slot),
        })
    }
}

pub(super) struct SocketOutlet {
    deliveries: Arc<Deliveries>,
    follow_id: String,
    slot: Option<String>,
}

#[async_trait]
impl Outlet for SocketOutlet {
    async fn write(&mut self, told: Told, by: Instant) -> Written {
        let Some(slot) = &self.slot else {
            return Written::No;
        };
        let Some(payload) = changed(told).filter(fits) else {
            return Written::TooLarge;
        };
        let event = Outgoing::Event {
            name: nessa_contract_desk::events::FOLLOWS_CHANGED,
            payload,
        };
        let written = self.deliveries.offer(slot, event, Deadline::None);
        match clock::timeout_at(by, written).await {
            Ok(Ok(())) => Written::Yes,
            Ok(Err(_)) => Written::No,
            Err(_) => {
                note_limit("socket.follow_write_deadline");
                self.deliveries.withdraw(slot);
                Written::No
            }
        }
    }

    fn end(mut self, ended: Ended) {
        let Some(slot) = self.slot.take() else {
            return;
        };
        let (again, refusal) = match ended {
            Ended::Again(why) => (true, why),
            Ended::Refused(why) => (false, Some(why)),
        };
        let payload = FollowsEnded {
            follow_id: std::mem::take(&mut self.follow_id),
            again,
            refusal: refusal.map(|Refusal { code, details }| FollowRefusal {
                code: code.to_owned(),
                details,
            }),
        };
        let event = Outgoing::Event {
            name: nessa_contract_desk::events::FOLLOWS_ENDED,
            payload: serde_json::to_value(payload).expect("an ending is JSON"),
        };
        let by = clock::now() + WRITE_TIMEOUT;
        drop(self.deliveries.offer(&slot, event, Deadline::Last(by)));
    }
}

impl Drop for SocketOutlet {
    fn drop(&mut self) {
        if let Some(slot) = self.slot.take() {
            self.deliveries.retire(&slot);
        }
    }
}

fn changed(told: Told) -> Option<Value> {
    let change = told.change.map(|change| serde_json::from_str(&change));
    serde_json::to_value(FollowsChanged {
        follow_id: told.follow_id,
        place: told.place.map(|place| place.as_str().to_owned()),
        whole: told.whole.then_some(true),
        more: told.more.then_some(true),
        change: change.transpose().ok()?,
    })
    .ok()
}

fn envelope_bytes() -> usize {
    static BYTES: OnceLock<usize> = OnceLock::new();
    *BYTES.get_or_init(|| {
        let frame = EventFrame::push(
            nessa_contract_desk::events::FOLLOWS_CHANGED,
            &Value::Null,
            u64::MAX,
            u64::MAX,
        )
        .expect("a JSON value serializes");
        let text = OutgoingMessage::Event(frame).to_wire_text();
        text.expect("an event frame serializes").len() - "null".len()
    })
}

pub(super) fn fits(payload: &Value) -> bool {
    serde_json::to_string(payload)
        .map(|text| text.len() + envelope_bytes() <= MAX_PAYLOAD_BYTES as usize)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_largest_payload_that_fits_is_within_the_writers_frame_bound() {
        let room = MAX_PAYLOAD_BYTES as usize - envelope_bytes() - "\"\"".len();
        let largest = Value::from("x".repeat(room));
        assert!(fits(&largest));
        assert!(!fits(&Value::from("x".repeat(room + 1))));
        let name = nessa_contract_desk::events::FOLLOWS_CHANGED;
        let frame = EventFrame::push(name, &largest, u64::MAX, u64::MAX).unwrap();
        let text = OutgoingMessage::Event(frame).to_wire_text().unwrap();
        assert!(text.len() <= MAX_PAYLOAD_BYTES as usize);
    }
}
