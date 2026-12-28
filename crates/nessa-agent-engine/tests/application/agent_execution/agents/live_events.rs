use super::*;
use crate::agent_execution::executions::ExecutionUpdate;
use nessa_agent_domain::agent_execution::executions::{ExecutionOutcome, MessageChunk};

fn turn(id: &str) -> ExecutionId {
    ExecutionId::new(id).unwrap()
}
fn text(id: &str, words: impl Into<String>) -> ExecutionEvent {
    ExecutionEvent::new(
        turn(id),
        ExecutionUpdate::Message(MessageChunk::text(words)),
    )
}
fn unread(feed: &TurnFeed) -> Vec<Fed> {
    std::iter::from_fn(|| feed.take()).collect()
}

#[test]
fn spec_embed_009_a_feed_holds_only_its_own_turn() {
    let live = LiveEvents::new();
    let mut all = live.subscribe();
    let (first, second) = (live.follow(turn("first")), live.follow(turn("second")));
    let joined = live.follow(turn("first"));
    live.send(text("first", "a"));
    live.send(text("second", "b"));
    assert_eq!(unread(&first), [Fed::Event(Box::new(text("first", "a")))]);
    assert_eq!(unread(&joined), [Fed::Event(Box::new(text("first", "a")))]);
    assert_eq!(unread(&second), [Fed::Event(Box::new(text("second", "b")))]);
    assert_eq!(all.try_recv().unwrap(), text("first", "a"));
    assert_eq!(all.try_recv().unwrap(), text("second", "b"));
}

#[test]
fn spec_embed_009_a_slow_reader_loses_the_oldest_and_is_told_once() {
    let live = LiveEvents::new();
    let feed = live.follow(turn("slow"));
    for at in 0..TurnFeed::MOST_EVENTS + 3 {
        live.send(text("slow", at.to_string()));
    }
    let kept = unread(&feed);
    assert_eq!(kept.len(), TurnFeed::MOST_EVENTS + 1);
    assert_eq!(kept[0], Fed::Gap);
    assert_eq!(kept[1], Fed::Event(Box::new(text("slow", "3"))));
    live.send(text("slow", "later"));
    assert_eq!(unread(&feed), [Fed::Event(Box::new(text("slow", "later")))]);
}

#[test]
fn spec_embed_009_the_limits_are_the_documented_ones() {
    assert_eq!(TurnFeed::MOST_EVENTS, 256);
    assert_eq!(TurnFeed::MOST_BYTES, 32 * 1024 * 1024);
}

#[test]
fn spec_embed_009_large_events_are_counted_and_the_last_is_kept() {
    let live = LiveEvents::new();
    let feed = live.follow(turn("large"));
    let large = "x".repeat(ExecutionEvent::MAX_MESSAGE_CHUNK_BYTES);
    for _ in 0..12 {
        live.send(text("large", large.clone()));
    }
    let end = ExecutionEvent::new(
        turn("large"),
        ExecutionUpdate::Finished(ExecutionOutcome::Completed),
    );
    live.send(end.clone());
    let held = lock(&feed.unread).bytes;
    assert!(held <= TurnFeed::MOST_BYTES, "{held}");
    let kept = unread(&feed);
    assert!(kept.len() < 12);
    assert_eq!(kept.first(), Some(&Fed::Gap));
    assert_eq!(kept.last(), Some(&Fed::Event(Box::new(end))));
    assert_eq!(lock(&feed.unread).bytes, 0);
}

#[test]
fn spec_embed_009_dropped_feeds_are_forgotten() {
    let live = LiveEvents::new();
    drop(live.follow(turn("gone")));
    let kept = live.follow(turn("kept"));
    kept.began_late();
    let feeds = lock(&live.feeds);
    assert!(!feeds.contains_key(&turn("gone")));
    assert!(feeds.contains_key(&turn("kept")));
    assert_eq!(unread(&kept), [Fed::Gap]);
}

#[test]
fn spec_embed_009_an_event_that_was_not_saved_is_told_to_its_turn() {
    let live = LiveEvents::new();
    let (first, second) = (live.follow(turn("first")), live.follow(turn("second")));
    live.send(text("first", "a"));
    live.lost(&turn("first"));
    assert_eq!(
        unread(&first),
        [Fed::Event(Box::new(text("first", "a"))), Fed::Gap]
    );
    assert_eq!(unread(&second), []);
}
