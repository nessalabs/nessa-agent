use super::delivery::SubscriptionDeliveries;
use crate::conversation::application::{ConversationError, ConversationService};
use crate::product::{
    passive_read::deadlines::{PASSIVE_READ_TIMEOUT, RECORD_SEND_TIMEOUT},
    read_access,
    socket::admit_now,
    state::ProductRouteState,
};
use nessa_agent_ports::agent_execution::sessions::{
    ChangeWatchState, CommittedChangeWatch, StorageError,
};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::product::generated::{
    product_event, product_method, MAX_PAYLOAD_BYTES, SUBSCRIPTION_DELIVERY_TIMEOUT_MS,
};
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_protocol::protocol::{EventFrame, OutgoingMessage};
use nessa_session_view::domain::ConversationId;
use nessa_timer::clock::Instant;
use serde_json::Value;
use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};
use tokio::sync::OwnedSemaphorePermit;

pub(super) const DELIVERY_TIMEOUT: Duration =
    Duration::from_millis(SUBSCRIPTION_DELIVERY_TIMEOUT_MS);

fn envelope_bytes() -> usize {
    static BYTES: OnceLock<usize> = OnceLock::new();
    *BYTES.get_or_init(|| {
        let frame = EventFrame::push(
            product_event::FOLLOWS_CHANGED,
            &Value::Null,
            u64::MAX,
            u64::MAX,
        )
        .expect("a JSON value serializes");
        let text = OutgoingMessage::Event(frame).to_wire_text();
        text.expect("an event frame serializes").len() - "null".len()
    })
}

const TRANSIENT_RETRIES: u32 = 6;
const TRANSIENT_BACKOFF: Duration = Duration::from_millis(50);
const TRANSIENT_BACKOFF_CAP: Duration = Duration::from_millis(1000);

#[derive(Clone, PartialEq, Eq)]
pub(in crate::product) struct Target {
    pub conversation: ConversationId,
    pub after: Option<String>,
    pub replay: bool,
    pub kinds: Vec<String>,
}

pub(super) enum Wake {
    Changed,
    Closed,
}

pub(super) fn watch(
    state: &ProductRouteState,
    target: &Target,
) -> Result<CommittedChangeWatch, &'static str> {
    let watches = state.reads.record_watches.as_ref();
    watches
        .and_then(|watches| watches.watch(&target.conversation).ok())
        .ok_or(ConversationErrorCode::TemporarilyUnavailable.as_str())
}

pub(super) async fn changed(records: &mut CommittedChangeWatch) -> Wake {
    match records.changed().await {
        ChangeWatchState::Dirty => Wake::Changed,
        ChangeWatchState::Closed => Wake::Closed,
    }
}

pub(super) async fn authorize_batch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    target: &Target,
) -> Result<AuthenticatedSession, &'static str> {
    let method = product_method::CONVERSATION_SUBSCRIBE_EVENTS;
    let current = admit_now(state, session, method).await?;
    read_access::admit_conversation(state, &current, &target.conversation).await?;
    Ok(current)
}

pub(in crate::product) fn retry_after(error: &ConversationError, attempt: u32) -> Option<Duration> {
    let transient = matches!(
        error,
        ConversationError::Storage(StorageError::ReadCapacity | StorageError::Busy)
    );
    backoff(transient, attempt)
}

pub(super) fn backoff(transient: bool, attempt: u32) -> Option<Duration> {
    if !transient || attempt >= TRANSIENT_RETRIES {
        return None;
    }
    Some((TRANSIENT_BACKOFF * 2u32.saturating_pow(attempt)).min(TRANSIENT_BACKOFF_CAP))
}

pub(super) struct Run {
    pub state: ProductRouteState,
    pub service: Option<Arc<ConversationService>>,
    pub session: AuthenticatedSession,
    pub id: String,
    pub request: String,
    pub target: Target,
    pub deliveries: Arc<SubscriptionDeliveries>,
    pub slot: Arc<OwnedSemaphorePermit>,
    pub received_at: Instant,
}

impl Run {
    pub fn read_by(&self) -> Instant {
        self.received_at + PASSIVE_READ_TIMEOUT
    }

    pub fn reply_by(&self) -> Instant {
        self.received_at + RECORD_SEND_TIMEOUT
    }
}

pub(in crate::product) fn fits(payload: &Value) -> bool {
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
        let name = product_event::FOLLOWS_CHANGED;
        let frame = EventFrame::push(name, &largest, u64::MAX, u64::MAX).unwrap();
        let text = OutgoingMessage::Event(frame).to_wire_text().unwrap();
        assert!(text.len() <= MAX_PAYLOAD_BYTES as usize);
    }

    #[test]
    fn a_read_without_a_storage_slot_is_tried_again_then_refused() {
        let busy = ConversationError::Storage(StorageError::Busy);
        let full = ConversationError::Storage(StorageError::ReadCapacity);
        assert_eq!(retry_after(&busy, 0), Some(TRANSIENT_BACKOFF));
        assert_eq!(retry_after(&full, 1), Some(TRANSIENT_BACKOFF * 2));
        assert_eq!(
            retry_after(&busy, TRANSIENT_RETRIES - 1),
            Some(TRANSIENT_BACKOFF_CAP)
        );
        assert_eq!(retry_after(&busy, TRANSIENT_RETRIES), None);
        assert_eq!(retry_after(&ConversationError::Unavailable, 0), None);
    }
}
