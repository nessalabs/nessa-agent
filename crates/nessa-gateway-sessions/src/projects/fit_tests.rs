use nessa_contract_sessions::shapes::ChannelPlace;
use nessa_product_values::shapes::{ApprovalMode, WorkOwner};
use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame, MAX_PAYLOAD_BYTES};

use super::*;

fn a_project(id: &str, folder: usize) -> Channel {
    Channel {
        channel_id: id.to_owned(),
        name: "Notes".to_owned(),
        folder: format!("/{}", "f".repeat(folder)),
        folder_made: false,
        agent: None,
        model: None,
        approval_mode: ApprovalMode::Ask,
        notes: String::new(),
        coordinator_conversation_id: None,
        coordinator_on: false,
        created_at_ms: 0,
        place: ChannelPlace {
            version: 0,
            home_box: None,
            twins: Vec::new(),
        },
        owner: WorkOwner {
            kind: "person".to_owned(),
            id: "person".to_owned(),
        },
        twin_of: None,
    }
}

fn id(index: u16) -> String {
    let mut bytes = [0; 10];
    bytes[0] = (index & 0x1f) as u8;
    bytes[1] = ((index >> 5) & 0x1f) as u8;
    ChannelId::from_random(bytes).as_str().to_owned()
}

#[test]
fn spec_sessarea_060_a_long_list_is_paged_and_each_project_is_told_once() {
    let ids: Vec<String> = std::iter::once(ChannelId::DEFAULT.to_owned())
        .chain((0..1000).map(id))
        .collect();
    let mut seen: Vec<String> = Vec::new();
    let mut pages = 0;
    loop {
        let rest = ids[seen.len()..].iter().map(|id| a_project(id, 4000));
        let page = page("request", rest.collect()).unwrap();
        let answer = ResponseFrame::success("request", &page).unwrap();
        let answer = OutgoingMessage::Response(answer);
        let length = answer.to_wire_text().unwrap().len();
        assert!(length <= MAX_PAYLOAD_BYTES as usize);
        assert_eq!(page.complete, page.cursor.is_none());
        assert!(!page.channels.is_empty());
        seen.extend(page.channels.into_iter().map(|row| row.channel_id));
        pages += 1;
        match page.cursor {
            Some(cursor) => assert_eq!(Some(&cursor), seen.last()),
            None => break,
        }
    }
    assert!(pages > 1);
    assert_eq!(seen, ids);
    let nothing = page("request", Vec::new()).unwrap();
    assert!(nothing.complete && nothing.channels.is_empty());
}
