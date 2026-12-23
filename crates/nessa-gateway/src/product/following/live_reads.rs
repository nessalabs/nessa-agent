use super::connection::{ConnectionFollows, NoRoom};
use crate::conversation::application::WindowFocus;
use crate::product::{
    conversation::trace_refused_command,
    event_sequence::EventSequence,
    refusals::nothing_done,
    socket::admit_now,
    state::ProductRouteState,
    subscription::{ConnectionSubscriptions, SubscriptionDeliveries},
};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_follows::GatewayName;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_timer::clock::Instant;
use std::sync::Arc;
use tokio::sync::OwnedSemaphorePermit;

pub(in crate::product) struct LiveReads {
    follows: ConnectionFollows,
    subscriptions: ConnectionSubscriptions,
}

impl LiveReads {
    pub fn new(
        name: Arc<GatewayName>,
        sequence: Arc<EventSequence>,
        focus: Option<WindowFocus>,
    ) -> Self {
        let subscriptions = ConnectionSubscriptions::new(sequence, focus);
        Self {
            follows: ConnectionFollows::new(name, subscriptions.deliveries.clone()),
            subscriptions,
        }
    }

    pub fn deliveries(&self) -> Arc<SubscriptionDeliveries> {
        self.subscriptions.deliveries.clone()
    }

    pub fn follows(method: &str) -> bool {
        ConnectionFollows::method(method)
    }

    pub fn follow(
        &mut self,
        state: &ProductRouteState,
        session: &AuthenticatedSession,
        frame: &RequestFrame,
    ) -> Result<(), NoRoom> {
        self.follows.answer(state, session, frame)
    }

    pub fn subscribes(method: &str) -> bool {
        ConnectionSubscriptions::method(method)
    }

    pub async fn subscribe(
        &mut self,
        state: &ProductRouteState,
        session: &AuthenticatedSession,
        frame: RequestFrame,
        slot: &Arc<OwnedSemaphorePermit>,
        received_at: Instant,
    ) -> Option<OutgoingMessage> {
        let method = frame.method.clone();
        let refused = if ConnectionSubscriptions::stops(&method) {
            admit_now(state, session, &method)
                .await
                .err()
                .map(|code| nothing_done(&frame.id, code))
        } else {
            None
        };
        let reply = refused.or_else(|| {
            self.subscriptions
                .begin(state, session, frame, slot.clone(), received_at)
        })?;
        trace_refused_command(&method, &reply);
        Some(reply)
    }
}
