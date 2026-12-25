//! Wakes a reader of a conversation's view for live facts such as an agent
//! opening, an approval-mode change, or an MCP App's pending reviews. It also
//! wakes the reader when a retained conversation's transcript advances in the
//! peer cache. The SDK's record watch covers locally committed records.
//!
//! A change is a counter bump on a `tokio::sync::watch` value, so publishing
//! never waits for a reader and many changes before a read collapse into one.
//! A reader subscribes **before** it reads: a change during or after the read
//! then leaves its receiver changed, and nothing is missed
//! (`a_change_after_subscribing_is_seen_and_changes_collapse`).

use nessa_conversation_core::ConversationId;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};
use tokio::sync::watch;

#[derive(Default)]
struct Signals {
    shown: watch::Sender<u64>,
    awaited: watch::Sender<u64>,
}

impl Signals {
    fn wake(&self) {
        for sender in [&self.shown, &self.awaited] {
            sender.send_modify(|generation| *generation = generation.wrapping_add(1));
        }
    }

    fn heard(&self) -> bool {
        self.shown.receiver_count() + self.awaited.receiver_count() > 0
    }
}

#[derive(Default)]
pub struct LiveChanges {
    signals: Mutex<HashMap<ConversationId, Signals>>,
}

impl LiveChanges {
    pub fn subscribe(&self, id: &ConversationId) -> watch::Receiver<u64> {
        self.listen(id, |signals| &signals.shown)
    }

    pub fn subscribe_unseen(&self, id: &ConversationId) -> watch::Receiver<u64> {
        self.listen(id, |signals| &signals.awaited)
    }

    fn listen(
        &self,
        id: &ConversationId,
        on: impl Fn(&Signals) -> &watch::Sender<u64>,
    ) -> watch::Receiver<u64> {
        let mut signals = self.signals.lock().unwrap_or_else(PoisonError::into_inner);
        signals.retain(|_, one| one.heard());
        on(signals.entry(id.clone()).or_default()).subscribe()
    }

    /// Something live about `id` changed. Never waits.
    pub fn publish(&self, id: &ConversationId) {
        let signals = self.signals.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(one) = signals.get(id) {
            one.wake();
        }
    }

    /// Something live about every followed conversation changed. A gateway
    /// preference is one of those facts: each open transcript re-reads it.
    pub fn publish_followed(&self) {
        let signals = self.signals.lock().unwrap_or_else(PoisonError::into_inner);
        signals.values().for_each(Signals::wake);
    }

    /// Whether anybody follows `id`'s view now: a window or phone showing
    /// it. The parking sweep keeps such a conversation's agent running.
    pub fn followed(&self, id: &ConversationId) -> bool {
        self.signals
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(id)
            .is_some_and(|one| one.shown.receiver_count() > 0)
    }

    /// A publisher bound to one conversation, for an owner that knows only
    /// its own conversation's changes (an MCP App's reviews).
    pub fn publisher(self: &Arc<Self>, id: &ConversationId) -> LiveChangePublisher {
        let changes = self.clone();
        let id = id.clone();
        Arc::new(move || changes.publish(&id))
    }

    #[cfg(test)]
    fn entries(&self) -> usize {
        self.signals
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }
}

/// Says one conversation's live facts changed.
pub type LiveChangePublisher = Arc<dyn Fn() + Send + Sync>;

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u8) -> ConversationId {
        ConversationId::new(&format!("00000000-0000-4000-8000-0000000000{n:02}")).unwrap()
    }

    #[tokio::test]
    async fn a_change_after_subscribing_is_seen_and_changes_collapse() {
        let changes = LiveChanges::default();
        let mut receiver = changes.subscribe(&id(1));
        assert!(!receiver.has_changed().unwrap());
        changes.publish(&id(2));
        assert!(
            !receiver.has_changed().unwrap(),
            "another conversation's change"
        );
        changes.publish(&id(1));
        changes.publish(&id(1));
        receiver.changed().await.unwrap();
        assert!(!receiver.has_changed().unwrap(), "two changes are one wake");
    }

    #[test]
    fn an_entry_goes_with_its_last_receiver() {
        let changes = LiveChanges::default();
        let first = changes.subscribe(&id(1));
        drop(changes.subscribe(&id(2)));
        assert_eq!(changes.entries(), 2);
        let _third = changes.subscribe(&id(3));
        assert_eq!(changes.entries(), 2, "the second's entry went");
        drop(first);
        changes.publish(&id(1));
        let _again = changes.subscribe(&id(3));
        assert_eq!(changes.entries(), 1);
    }

    #[test]
    fn publishing_followed_conversations_wakes_each_of_them() {
        let changes = LiveChanges::default();
        let first = changes.subscribe(&id(1));
        let second = changes.subscribe(&id(2));
        changes.publish_followed();
        assert!(first.has_changed().unwrap());
        assert!(second.has_changed().unwrap());
    }

    #[test]
    fn a_conversation_is_followed_while_a_receiver_lives() {
        let changes = LiveChanges::default();
        assert!(!changes.followed(&id(1)));
        let first = changes.subscribe(&id(1));
        let second = changes.subscribe(&id(1));
        assert!(changes.followed(&id(1)));
        assert!(!changes.followed(&id(2)));
        drop(first);
        assert!(changes.followed(&id(1)), "one follower is left");
        drop(second);
        assert!(!changes.followed(&id(1)));
    }
}
