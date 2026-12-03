//! An observe page is bounded in rows and its frame in bytes. These check the
//! page's state machine (`observe_room`) and walk it exhaustively over small
//! catalogues, with the real frame encoding, against the properties the
//! desktop's walk relies on:
//!
//! - every frame sent fits [`MAX_PAYLOAD_BYTES`];
//! - a walk that finishes returned every row once, in creation order;
//! - a walk that cannot hold a row stops unfinished with no cursor, so the
//!   desktop drops nothing it left out;
//! - each page is asked at most its first room's number of times, even when
//!   rows change size between asks.
//!
//! States: `Asking(room)`, then `Sent`, `Retry(fewer)` or `Unfinished`. The
//! room is owned by the one request; nothing outside it reads or keeps it.
use super::{clone_observe_cursor, observe_room, rows_within_frame, success, ObserveRoom};
use nessa_protocol::product::generated::{
    ConversationObserveCursor, ConversationObserveResult, ConversationSummary,
};
use nessa_protocol::protocol::MAX_PAYLOAD_BYTES;

const BUDGET: usize = MAX_PAYLOAD_BYTES as usize;

#[test]
fn every_row_fitting_sends_the_page() {
    assert_eq!(observe_room(256, 10, 10), ObserveRoom::Send);
    assert_eq!(observe_room(1, 0, 0), ObserveRoom::Send);
}

#[test]
fn rows_past_the_frame_ask_again_with_room_for_those_that_fit() {
    assert_eq!(observe_room(256, 256, 180), ObserveRoom::Retry(180));
    assert_eq!(observe_room(256, 200, 180), ObserveRoom::Retry(180));
}

#[test]
fn the_room_always_falls_and_never_reaches_zero() {
    // Rows that grew since the last ask: the fit can be no smaller room.
    assert_eq!(observe_room(5, 3, 7), ObserveRoom::Send);
    assert_eq!(observe_room(5, 5, 5), ObserveRoom::Send);
    assert_eq!(observe_room(5, 6, 5), ObserveRoom::Retry(4));
    assert_eq!(observe_room(5, 5, 0), ObserveRoom::Retry(1));
}

#[test]
fn one_row_that_does_not_fit_leaves_the_page_unfinished() {
    assert_eq!(observe_room(1, 1, 0), ObserveRoom::Unfinished);
}

fn row(index: usize, bytes: usize) -> ConversationSummary {
    serde_json::from_value(serde_json::json!({
        "conversationId": format!("00000000-0000-4000-8000-{index:012}"),
        "title": null,
        "preview": "t".repeat(bytes),
        "createdAtMs": index,
        "updatedAtMs": index,
        "running": false,
        "archived": false,
    }))
    .unwrap()
}

/// What one page of the walk ended as.
enum Page {
    Sent {
        rows: Vec<String>,
        next: Option<usize>,
    },
    Unfinished,
}

/// One observe request, as the gateway runs it: ask with room, measure the
/// real frame, and ask again or send. `size(ask, index)` is a row's title
/// length on that ask, so rows may change between asks.
fn page(
    start: usize,
    total: usize,
    first_room: usize,
    size: &dyn Fn(usize, usize) -> usize,
) -> (Page, usize) {
    let mut room = first_room;
    for ask in 0..=first_room {
        let end = (start + room).min(total);
        let rows = || -> Vec<_> {
            (start..end)
                .map(|index| row(index, size(ask, index)))
                .collect()
        };
        let next = (end < total).then_some(end);
        let result = ConversationObserveResult {
            conversations: rows(),
            complete: next.is_none(),
            cursor: next.map(|end| ConversationObserveCursor {
                incarnation: "i".to_owned(),
                boundary: "1".to_owned(),
                creation: end.to_string(),
                id: "00000000-0000-4000-8000-000000000000".to_owned(),
                owner: None,
            }),
        };
        let empty = ConversationObserveResult {
            conversations: Vec::new(),
            complete: false,
            cursor: result.cursor.as_ref().map(clone_observe_cursor),
        };
        let fitting = rows_within_frame("r", &empty, &result.conversations);
        match observe_room(room, result.conversations.len(), fitting) {
            ObserveRoom::Send => {
                let text = success("r", &result).to_wire_text().unwrap();
                assert!(text.len() <= BUDGET, "a sent frame is {} bytes", text.len());
                let ids = result
                    .conversations
                    .into_iter()
                    .map(|row| row.conversation_id)
                    .collect();
                return (Page::Sent { rows: ids, next }, ask + 1);
            }
            ObserveRoom::Retry(fewer) => {
                assert!(fewer >= 1 && fewer < room);
                room = fewer;
            }
            ObserveRoom::Unfinished => return (Page::Unfinished, ask + 1),
        }
    }
    panic!("a page was asked more than its first room");
}

/// Walk the whole catalogue from no cursor, as the desktop does.
fn walk(total: usize, first_room: usize, size: &dyn Fn(usize, usize) -> usize) {
    let mut start = 0;
    let mut seen = Vec::new();
    let mut pages = 0;
    loop {
        pages += 1;
        assert!(pages <= total + 1, "the walk does not advance");
        let (page, asks) = page(start, total, first_room, size);
        assert!(asks <= first_room, "{asks} asks for room {first_room}");
        match page {
            Page::Sent { rows, next } => {
                seen.extend(rows);
                match next {
                    Some(next) => {
                        assert!(next > start, "a sent page with a cursor advances");
                        start = next;
                    }
                    None => break,
                }
            }
            Page::Unfinished => {
                // Only a row no frame can hold stops a walk.
                assert!((0..=first_room).any(|ask| size(ask, start) >= BUDGET / 2));
                return;
            }
        }
    }
    let expected: Vec<_> = (0..total)
        .map(|index| row(index, 0).conversation_id)
        .collect();
    assert_eq!(
        seen, expected,
        "a finished walk is every row once, in order"
    );
}

#[test]
fn every_small_catalogue_walks_to_the_end_in_frames_that_fit() {
    // A small row, one of which a third of a frame holds, and one no frame
    // holds. Every catalogue of up to five rows, every first room up to four.
    let sizes = [40, BUDGET / 3, BUDGET + 1];
    for total in 0..=5 {
        for code in 0..sizes.len().pow(total as u32) {
            let picks: Vec<usize> = (0..total)
                .map(|index| sizes[code / sizes.len().pow(index as u32) % sizes.len()])
                .collect();
            for first_room in 1..=4 {
                walk(total, first_room, &|_, index| picks[index]);
            }
        }
    }
}

#[test]
fn rows_that_change_size_between_asks_still_end_the_asking() {
    // Each ask sees every row grow or shrink, so a fit measured on one ask is
    // wrong on the next. The room still falls on every ask.
    for total in 1..=6 {
        for first_room in 1..=5 {
            walk(total, first_room, &|ask, index| {
                if (ask + index) % 2 == 0 {
                    BUDGET / 3
                } else {
                    BUDGET / 5
                }
            });
        }
    }
}
