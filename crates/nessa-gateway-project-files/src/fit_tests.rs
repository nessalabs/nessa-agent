use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame, MAX_PAYLOAD_BYTES};
use serde::Serialize;

use super::*;

fn fits<T: Serialize>(answer: &T) -> bool {
    let frame = ResponseFrame::success(&"f".repeat(128), answer).unwrap();
    let text = OutgoingMessage::Response(frame).to_wire_text().unwrap();
    text.len() <= MAX_PAYLOAD_BYTES as usize
}

fn listed(path: String, kind: EntryKind) -> ListedEntry {
    ListedEntry {
        path,
        kind,
        size: None,
        change: Some(EntryChange::Modified),
    }
}

#[test]
fn spec_sessarea_101_a_folder_too_long_for_one_answer_goes_on() {
    let wide = "é".repeat(120);
    for name in ["", wide.as_str()] {
        let all: Vec<_> = (0..1_500)
            .map(|index| match index {
                0..700 => listed(format!("{index:04}{name}"), EntryKind::Folder),
                _ => listed(format!("{index:04}{name}"), EntryKind::File),
            })
            .collect();
        let mut rest = all.clone();
        let mut told = Vec::new();
        loop {
            let page = page(rest.clone()).unwrap();
            assert!(fits(&page));
            assert!((1..=MOST_ON_A_PAGE).contains(&page.items.len()));
            told.extend(page.items.iter().map(|row| row.path.clone()));
            let Some(next) = page.next else { break };
            let at = rest.iter().position(|row| row.cursor() == next).unwrap();
            rest.drain(..=at);
        }
        let paths: Vec<_> = all.into_iter().map(|row| row.path).collect();
        assert_eq!(told, paths);
    }
    assert_eq!(page(Vec::new()).unwrap().next, None);
}

#[test]
fn spec_sessarea_102_a_search_too_long_for_one_answer_says_there_is_more() {
    let hit = |index: usize| SearchHit {
        path: format!("{index}{}", "p".repeat(800)),
        line: Some(1),
        text: Some("\u{1}".repeat(240)),
    };
    let items = (0..200).map(hit).collect();
    let told = found(Found { items, more: false });
    assert!(fits(&told) && told.truncated && !told.items.is_empty());
    let items = vec![hit(0)];
    let told = found(Found { items, more: false });
    assert!(!told.truncated);
}

#[test]
fn spec_sessarea_105_branches_too_long_for_one_answer_say_there_are_more() {
    let names: Vec<_> = (0..200)
        .map(|index| format!("{index}{}", "b".repeat(900)))
        .collect();
    let told = branches(Branches {
        current: names.first().cloned(),
        names,
        more: false,
    });
    assert!(fits(&told) && told.truncated);
    assert_eq!(told.current.as_ref(), told.items.first());
}
