use super::*;

#[tokio::test]
async fn idle_slot_with_future_look_is_skipped_by_tick() {
    let now = clock::now();
    let slot = Slot::default();
    assert!(!slot.needs_tick(now));

    slot.look_from(now + Duration::from_secs(30), false);
    assert!(!slot.needs_tick(now));
    assert!(slot.needs_tick(now + Duration::from_secs(30)));

    let _held = slot.session.lock().await;
    assert!(slot.needs_tick(now));
}
