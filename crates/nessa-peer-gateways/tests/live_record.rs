use super::*;
use nessa_sync::replication::domain::Id;

fn selection(peer: DeviceKey, conversation: &str) -> PeerLiveRecordSelection {
    let id = |value: &str| Id::new(value).unwrap();
    PeerLiveRecordSelection {
        peer,
        scope: Scope::new(
            id("receiver"),
            id("origin"),
            id(conversation),
            id("stream-incarnation"),
            id("schema"),
            id("epoch"),
        ),
    }
}

#[test]
fn last_view_drop_fences_a_held_poller_snapshot() {
    let peer = DeviceKey::new([8; 32]);
    let slot = LiveRecordSlot::new(true);
    let requested = selection(peer, "chat-a");
    let first = slot.hold(requested.clone()).unwrap();
    let second = slot.hold(requested.clone()).unwrap();
    let snapshot = slot.selected(peer).unwrap();
    assert!(slot.hold(selection(peer, "chat-b")).is_none());

    drop(first);
    assert!(!snapshot.lifetime.is_stopped());
    drop(second);
    assert!(snapshot.lifetime.is_stopped());
    assert!(slot.selected(peer).is_none());

    let reopened = slot.hold(requested).unwrap();
    let next = slot.selected(peer).unwrap();
    assert!(!Arc::ptr_eq(&snapshot.lifetime, &next.lifetime));
    drop(snapshot);
    assert!(!next.lifetime.is_stopped());
    drop(reopened);
    assert!(next.lifetime.is_stopped());
}
