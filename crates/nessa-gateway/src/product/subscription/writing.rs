use super::delivery::{SubscriptionDeliveries, SubscriptionFrame};
use crate::product::{
    socket::{send, within_deadline},
    state::note_limit,
};
use axum::extract::ws::Message;
use futures_util::Sink;
use nessa_timer::clock::Instant;
use std::time::Duration;

impl SubscriptionFrame {
    pub async fn write<S>(
        self,
        sink: &mut S,
        write_timeout: Duration,
        deliveries: &SubscriptionDeliveries,
    ) -> bool
    where
        S: Sink<Message> + Unpin,
    {
        let sending = send(write_timeout, sink, self.message);
        let result = match self.deadline.at() {
            Some(deadline) => within_deadline(deadline, sending).await,
            None => Some(sending.await),
        };
        if !matches!(result, Some(Ok(()))) {
            return false;
        }
        deliveries.sent(&self.id, self.deadline.last());
        self.written.told();
        true
    }
}

impl SubscriptionDeliveries {
    pub fn note_elapsed(&self, now: Instant) {
        if self.deadline().is_some_and(|deadline| now >= deadline) {
            note_limit("socket.subscription_delivery_deadline");
        }
    }
}
