use super::tests::{completed_snapshot, projection, scheduled};
use crate::one_turn;
use crate::projection::{bound_view, earlier_turns, Projection, MAX_VIEW_BYTES};
use crate::tool_uis::NoMcpToolUis;
#[allow(unused_imports)]
use crate::{IntoView, ViewOf};
use nessa_agent_domain::agent_execution::executions::{ExecutionId, InvocationStage, MessageChunk};
use nessa_agent_domain::agent_execution::prompts::{
    AnsweredAsk, MessageSender, PromptText, UserMessage,
};
use nessa_agent_ports::agent_execution::executions::{ExecutionEvent, ExecutionUpdate};
use nessa_agent_ports::agent_execution::sessions::SessionSnapshot;
use nessa_session_view::view::{
    ConversationBound, ConversationEarlier, ConversationMessage, ConversationPartPosition,
    ConversationPoint, ConversationView,
};
use std::sync::Arc;

fn chat(replies: &[String]) -> SessionSnapshot {
    let mut snapshot = completed_snapshot("turn-0", Vec::new());
    let template = snapshot.invocations[0].clone();
    snapshot.invocations.clear();
    for (index, reply) in replies.iter().enumerate() {
        let id = ExecutionId::new(format!("turn-{index}")).unwrap();
        let mut record = template.clone();
        record.request.execution_id = id.clone();
        record.request.user_message =
            UserMessage::text_only(PromptText::new(format!("asked {index}")).unwrap());
        record.events = vec![ExecutionEvent::new(
            id,
            ExecutionUpdate::Message(MessageChunk::text(reply.clone())),
        )];
        snapshot.invocations.push(record);
    }
    snapshot
}

fn view_of(snapshot: &SessionSnapshot) -> ConversationView {
    bound_view(
        Projection::new(
            "conversation".into(),
            projection().read().capabilities,
            Some(snapshot),
        )
        .read(),
    )
}

fn before(message: &ConversationMessage) -> ConversationPoint {
    ConversationPoint {
        execution_id: message.execution_id.clone(),
        at: message.starts_at,
    }
}

fn page(
    snapshot: &SessionSnapshot,
    before: &ConversationPoint,
    after: Option<&ConversationPoint>,
) -> ConversationEarlier {
    earlier_turns(
        "conversation",
        snapshot,
        Arc::new(NoMcpToolUis),
        &ConversationBound::Point(before.clone()),
        after.cloned().map(ConversationBound::Point).as_ref(),
        &Default::default(),
    )
    .unwrap()
}

fn read_back(snapshot: &SessionSnapshot) -> Vec<(String, String, String)> {
    let view = view_of(snapshot);
    let mut held: Vec<ConversationMessage> = view.messages.clone();
    let mut earlier = view.earlier;
    let mut pages = 0;
    while earlier {
        pages += 1;
        assert!(pages < 1_000, "reading back never reached the start");
        let page = page(snapshot, &before(&held[0]), None);
        assert!(!page.truncated);
        assert!(serde_json::to_vec(&page).unwrap().len() <= MAX_VIEW_BYTES);
        earlier = page.more;
        let mut joined = page.messages;
        for message in held {
            match joined.last_mut() {
                Some(last) if last.execution_id == message.execution_id => {
                    let at = message
                        .starts_at
                        .expect("a piece after the seam starts partway");
                    let mut parts = message.parts.into_iter();
                    if at.byte > 0 {
                        let first = parts.next().unwrap();
                        last.parts.last_mut().unwrap().text.push_str(&first.text);
                    }
                    last.parts.extend(parts);
                }
                _ => {
                    assert!(
                        joined.is_empty() || message.starts_at.is_none(),
                        "a piece starting partway follows the rest of its turn"
                    );
                    joined.push(message);
                }
            }
        }
        held = joined;
    }
    assert!(held[0].starts_at.is_none());
    held.into_iter()
        .map(|message| {
            let reply = message
                .parts
                .iter()
                .map(|part| part.text.as_str())
                .collect();
            (message.execution_id, message.user_text, reply)
        })
        .collect()
}

fn whole(replies: &[String]) -> Vec<(String, String, String)> {
    replies
        .iter()
        .enumerate()
        .map(|(index, reply)| {
            (
                format!("turn-{index}"),
                format!("asked {index}"),
                reply.clone(),
            )
        })
        .collect()
}

#[test]
fn a_long_chat_reads_back_to_its_first_turn() {
    let replies: Vec<String> = (0..60).map(|index| format!("reply {index}")).collect();
    let snapshot = chat(&replies);
    let view = view_of(&snapshot);
    assert!(view.earlier);
    assert!(!view.truncated);
    assert_eq!(view.messages[0].execution_id, "turn-36");
    assert_eq!(read_back(&snapshot), whole(&replies));
}

#[test]
fn a_turn_longer_than_a_frame_reads_back_whole() {
    let long: String = (0..30_000).map(|at| format!("w{at:05} ")).collect();
    let replies = vec!["first".to_owned(), long, "after".repeat(3)];
    let snapshot = chat(&replies);
    let mut snapshot_last = snapshot.clone();
    snapshot_last.invocations.truncate(2);
    let view = view_of(&snapshot_last);
    assert!(view.earlier && !view.truncated);
    assert_eq!(view.messages.len(), 1);
    assert!(view.messages[0].starts_at.is_some());
    assert!(view.messages[0].user_text.is_empty());
    assert_eq!(read_back(&snapshot_last), whole(&replies[..2]));
    assert_eq!(read_back(&snapshot), whole(&replies));
}

#[test]
fn escaped_text_reads_back_whole() {
    let long = "\"\\\n\u{1}é".repeat(20_000);
    let replies = vec![long];
    assert_eq!(read_back(&chat(&replies)), whole(&replies));
}

#[test]
fn a_gap_is_read_between_two_points() {
    let replies: Vec<String> = (0..40).map(|index| format!("reply {index}")).collect();
    let snapshot = chat(&replies);
    let gap = page(
        &snapshot,
        &ConversationPoint {
            execution_id: "turn-30".into(),
            at: None,
        },
        Some(&ConversationPoint {
            execution_id: "turn-20".into(),
            at: None,
        }),
    );
    let ids: Vec<_> = gap
        .messages
        .iter()
        .map(|message| message.execution_id.as_str())
        .collect();
    assert_eq!(
        ids,
        (20..30)
            .map(|index| format!("turn-{index}"))
            .collect::<Vec<_>>()
    );
    assert!(!gap.more);
    let long: String = "z".repeat(1_000);
    let snapshot = chat(&[long.clone(), "next".into()]);
    let from = ConversationPartPosition { part: 0, byte: 400 };
    let gap = page(
        &snapshot,
        &ConversationPoint {
            execution_id: "turn-1".into(),
            at: None,
        },
        Some(&ConversationPoint {
            execution_id: "turn-0".into(),
            at: Some(from),
        }),
    );
    assert_eq!(gap.messages.len(), 1);
    assert_eq!(gap.messages[0].starts_at, Some(from));
    assert!(gap.messages[0].user_text.is_empty());
    assert_eq!(gap.messages[0].parts[0].text, long[400..]);
}

#[test]
fn spec_dset_012_a_message_without_its_beginning_does_not_say_what_it_answered() {
    let long: String = (0..30_000).map(|at| format!("w{at:05} ")).collect();
    let mut snapshot = chat(&[long]);
    let asked = AnsweredAsk::new(&"a".repeat(32), "Which?", ["asked 0", "No"], Some(0));
    let message = &mut snapshot.invocations[0].request.user_message;
    *message = message.clone().answering(asked.ok());
    let cut = view_of(&snapshot);
    assert!(cut.messages[0].starts_at.is_some());
    assert!(cut.messages[0].answered.is_none());
    let end = ConversationPoint {
        execution_id: "turn-0".into(),
        at: Some(ConversationPartPosition { part: 0, byte: 700 }),
    };
    let from = Some(ConversationPartPosition { part: 0, byte: 400 });
    let gap = page(
        &snapshot,
        &end,
        Some(&ConversationPoint {
            at: from,
            ..end.clone()
        }),
    );
    assert!(gap.messages[0].answered.is_none());
    let whole = page(&snapshot, &end, None);
    assert!(whole.messages[0].answered.is_some());
}

#[test]
fn a_page_of_small_turns_stops_at_its_turn_limit() {
    let replies: Vec<String> = (0..400).map(|_| String::new()).collect();
    let snapshot = chat(&replies);
    let first = page(
        &snapshot,
        &ConversationPoint {
            execution_id: "turn-399".into(),
            at: None,
        },
        None,
    );
    assert_eq!(first.messages.len(), 128);
    assert!(first.more);
    assert_eq!(read_back(&snapshot), whole(&replies));
}

#[test]
fn a_point_the_history_does_not_hold_reads_nothing() {
    let snapshot = chat(&["hello".into(), "there".into()]);
    let read = |before: ConversationPoint, after: Option<ConversationPoint>| {
        earlier_turns(
            "conversation",
            &snapshot,
            Arc::new(NoMcpToolUis),
            &ConversationBound::Point(before),
            after.map(ConversationBound::Point).as_ref(),
            &Default::default(),
        )
    };
    let at = |execution_id: &str, part, byte| ConversationPoint {
        execution_id: execution_id.into(),
        at: Some(ConversationPartPosition { part, byte }),
    };
    assert!(read(at("missing", 0, 0), None).is_none());
    assert!(read(at("turn-1", 2, 0), None).is_none());
    assert!(
        read(at("turn-1", 0, 5), None).is_none(),
        "past the text's end"
    );
    assert!(read(at("turn-0", 0, 0), Some(at("turn-1", 0, 0))).is_none());
    assert!(read(at("turn-1", 0, 2), None).is_some());
}

#[test]
fn a_forks_copied_turns_come_with_the_page_that_reaches_the_start() {
    use nessa_agent_domain::agent_execution::prompts::{CarriedHistory, CarriedTurn};
    use nessa_agent_domain::agent_execution::sessions::SessionId;
    use nessa_agent_ports::agent_execution::permissions::ActionContext;
    use nessa_agent_ports::agent_execution::sessions::{HandoffId, HandoffKind, HandoffRecord};
    let origin = nessa_agent_domain::agent_execution::executions::AgentSource::new(
        "8b547a4b-6974-49a4-b878-d13a9c031f16",
        ExecutionId::new("source-turn").unwrap(),
    )
    .unwrap();
    let replies: Vec<String> = (0..30).map(|index| format!("reply {index}")).collect();
    let mut snapshot = chat(&replies);
    let actor = ActionContext::new("person", "desktop", "fork").unwrap();
    snapshot.handoffs.push(HandoffRecord {
        id: HandoffId::of_request(&actor),
        kind: HandoffKind::Fork {
            side: false,
            root: SessionId::new("source").unwrap(),
            source: SessionId::new("source").unwrap(),
            history: CarriedHistory::new(
                vec![
                    CarriedTurn::new(Some("plot May"), Some("done"), Some(origin.clone())).unwrap(),
                ],
                0,
            )
            .unwrap(),
        },
        actor,
        at_ms: 1_700_000_000_000,
        after_execution: None,
    });
    let view = view_of(&snapshot);
    assert!(view.earlier);
    assert!(view.handoffs.iter().all(|handoff| handoff.turns.is_empty()));
    assert!(view
        .handoffs
        .iter()
        .all(|handoff| handoff.omitted_turns == 0));
    let first = page(&snapshot, &before(&view.messages[0]), None);
    assert!(!first.more);
    assert_eq!(first.messages[0].execution_id, "turn-0");
    assert_eq!(first.handoffs.len(), 1);
    assert_eq!(first.handoffs[0].turns.len(), 1);
    assert_eq!(
        first.handoffs[0].turns[0].agent,
        Some((&origin).into_view())
    );
    let HandoffKind::Fork { side, .. } = &mut snapshot.handoffs[0].kind else {
        unreachable!()
    };
    *side = true;
    let view = view_of(&snapshot);
    assert!(view.handoffs.is_empty());
    assert_eq!(view.side_of.as_deref(), Some("source"));
    let first = page(&snapshot, &before(&view.messages[0]), None);
    assert!(!first.more);
    assert!(first.handoffs.is_empty());
}

#[test]
fn a_fork_with_no_turn_after_it_counts_what_it_leaves_out() {
    use crate::projection::bound_view_within;
    use nessa_session_view::view::{
        ConversationCarriedTurn, ConversationHandoff, ConversationHandoffKind,
    };
    let mut view = view_of(&chat(&[]));
    assert!(view.messages.is_empty());
    view.handoffs.push(ConversationHandoff {
        handoff_id: "fork".into(),
        kind: ConversationHandoffKind::Fork,
        at_ms: 0,
        after_execution_id: None,
        from: None,
        to: None,
        turns: (0..3)
            .map(|_| ConversationCarriedTurn {
                plugin: None,
                agent: None,
                said: Some("s".repeat(1_000)),
                reply: Some("r".repeat(1_000)),
            })
            .collect(),
        omitted_turns: 1,
    });
    let view = bound_view_within(view, 2_000, true);
    assert!(!view.earlier);
    assert!(view.handoffs[0].turns.is_empty());
    assert_eq!(view.handoffs[0].omitted_turns, 4);
}

#[test]
fn a_queued_turn_that_gives_way_is_not_earlier() {
    use crate::projection::bound_view_within;
    use nessa_session_view::view::{ConversationPending, ConversationPendingMode};
    let replies: Vec<String> = (0..3).map(|index| format!("reply {index}")).collect();
    let mut view = view_of(&chat(&replies));
    assert!(!view.earlier);
    view.pending.push(ConversationPending {
        execution_id: "turn-0".into(),
        text: "asked 0".into(),
        attachments: Vec::new(),
        files: Vec::new(),
        uploads: Vec::new(),
        app: None,
        agent: None,
        plugin: None,
        mode: ConversationPendingMode::Queued,
    });
    let size = serde_json::to_vec(&view).unwrap().len();
    let view = bound_view_within(view, size - 1, true);
    assert_ne!(view.messages[0].execution_id, "turn-0");
    assert!(view.truncated);
}

#[test]
fn spec_turn_021_the_longest_message_is_shown_whole() {
    use nessa_product_values::limits::{MAX_MCP_MESSAGE_BYTES, MAX_MESSAGE_JSON_BYTES};
    let plain = "x".repeat(MAX_MCP_MESSAGE_BYTES);
    let quotes = MAX_MESSAGE_JSON_BYTES - 2 - MAX_MCP_MESSAGE_BYTES;
    let escaped = "\"".repeat(quotes) + &"x".repeat(MAX_MCP_MESSAGE_BYTES - quotes);
    assert_eq!(
        serde_json::to_string(&escaped).unwrap().len(),
        MAX_MESSAGE_JSON_BYTES
    );
    for said in [plain, escaped] {
        let mut snapshot = chat(&["first".to_owned(), "reply ".repeat(20_000)]);
        snapshot.invocations[1].request.user_message =
            UserMessage::text_only(PromptText::new(said.clone()).unwrap());
        assert!(!view_of(&snapshot).truncated);
        let mut expected = whole(&["first".to_owned(), "reply ".repeat(20_000)]);
        expected[1].1 = said;
        assert_eq!(read_back(&snapshot), expected);
    }
}

#[test]
fn spec_turn_021_the_fullest_message_fits_a_view_with_all_it_carries() {
    use nessa_agent_domain::agent_execution::prompts::{
        ArtifactAsk, ImageReference, UploadedFileReference,
    };
    use nessa_agent_domain::common::value_objects::{ImageMediaType, MediaType, Sha256Digest};
    use nessa_product_values::{json_bytes, limits::MAX_MESSAGE_JSON_BYTES, message_fits};
    let digest = || Sha256Digest::parse(&format!("sha256:{}", "a".repeat(64))).unwrap();
    let image = ImageReference::new(digest(), ImageMediaType::Jpeg, 1_000_000).unwrap();
    let upload = |at: usize| {
        let kind = MediaType::parse("text/plain").unwrap();
        UploadedFileReference::new(digest(), kind, 6_000_000, format!("{at}.txt")).unwrap()
    };
    let hex = "a".repeat(32);
    let ask = ArtifactAsk::new(&hex, 1, Some(&"\"".repeat(2048)), Some(&hex)).unwrap();
    let saying = |text: &str| {
        UserMessage::new(
            Some(PromptText::new(text).unwrap()),
            vec![image; 10],
            Vec::new(),
            (0..10).map(upload).collect(),
        )
        .unwrap()
        .asking(Some(ask.clone()))
    };
    let around: usize = saying("x").written_texts().map(json_bytes).sum();
    let said = "x".repeat(MAX_MESSAGE_JSON_BYTES - around + 1);
    let message = saying(&said);
    assert!(message_fits(message.written_texts()));
    assert!(!message_fits(saying(&format!("{said}x")).written_texts()));
    let mut snapshot = chat(&[String::new()]);
    snapshot.invocations[0].request.user_message = message;
    let view = view_of(&snapshot);
    assert!(!view.truncated);
    assert_eq!(view.messages[0].user_text, said);
    assert_eq!(view.messages[0].uploads.len(), 10);
}

#[test]
fn spec_turn_021_the_longest_message_waits_whole_and_says_its_row_was_cut() {
    use nessa_product_values::limits::MAX_MCP_MESSAGE_BYTES;
    use nessa_session_view::view::{ConversationPending, ConversationPendingMode};
    let said = "x".repeat(MAX_MCP_MESSAGE_BYTES);
    let mut snapshot = chat(&[String::new()]);
    snapshot.invocations[0].request.user_message =
        UserMessage::text_only(PromptText::new(said.clone()).unwrap());
    let mut view = view_of(&snapshot);
    assert_eq!(view.messages[0].user_text, said);
    view.pending.push(ConversationPending {
        execution_id: "turn-0".into(),
        text: said.clone(),
        attachments: Vec::new(),
        files: Vec::new(),
        uploads: Vec::new(),
        app: None,
        agent: None,
        plugin: None,
        mode: ConversationPendingMode::Queued,
    });
    let view = bound_view(view);
    assert_eq!(view.pending[0].text, said);
    assert!(view.messages.iter().all(|row| row.user_text.is_empty()));
    assert!(view.truncated);
}

#[test]
fn spec_turn_021_a_view_too_small_for_all_that_waits_says_it_is_cut() {
    use nessa_session_view::view::{ConversationPending, ConversationPendingMode};
    let mut view = view_of(&chat(&[String::new()]));
    for id in ["next", "last"] {
        view.pending.push(ConversationPending {
            execution_id: id.into(),
            text: id.repeat(10_000),
            attachments: Vec::new(),
            files: Vec::new(),
            uploads: Vec::new(),
            app: None,
            agent: None,
            plugin: None,
            mode: ConversationPendingMode::Queued,
        });
    }
    let view = bound_view(view);
    assert_eq!(view.pending.len(), 1);
    assert_eq!(view.pending[0].text, "last".repeat(10_000));
    assert!(view.truncated);
}

#[test]
fn a_message_too_long_for_any_page_is_left_out() {
    let mut snapshot = chat(&["first".to_owned(), "reply ".repeat(20_000)]);
    snapshot.invocations[1].request.user_message =
        UserMessage::text_only(PromptText::new("\u{1}".repeat(12_000)).unwrap());
    let view = view_of(&snapshot);
    assert!(view.truncated);
    assert_eq!(view.messages.len(), 1);
    assert!(view.messages[0].user_text.is_empty());
    let mut point = before(&view.messages[0]);
    let mut pages = 0;
    loop {
        pages += 1;
        assert!(pages < 100, "reading back never got past the message");
        let read = page(&snapshot, &point, None);
        let first = read.messages.first().unwrap();
        assert!(first.user_text.is_empty() || first.execution_id == "turn-0");
        if first.execution_id == "turn-0" {
            assert_eq!(first.user_text, "asked 0");
            assert!(!read.more);
            break;
        }
        assert!(read.more);
        point = before(first);
    }
}

#[test]
fn every_turn_names_its_place_in_the_history() {
    let replies: Vec<String> = (0..60).map(|index| format!("reply {index}")).collect();
    let snapshot = chat(&replies);
    let view = view_of(&snapshot);
    assert!(view.earlier);
    for message in &view.messages {
        assert_eq!(format!("turn-{}", message.turn), message.execution_id);
    }
    let first = view.messages[0].turn;
    let page = page(&snapshot, &before(&view.messages[0]), None);
    assert!(!page.messages.is_empty());
    for message in &page.messages {
        assert_eq!(format!("turn-{}", message.turn), message.execution_id);
    }
    assert_eq!(page.messages.last().unwrap().turn + 1, first);
}

#[test]
fn turns_are_read_by_their_place() {
    let replies: Vec<String> = (0..60).map(|index| format!("reply {index}")).collect();
    let snapshot = chat(&replies);
    let read = |before: ConversationBound, after: Option<ConversationBound>| {
        earlier_turns(
            "conversation",
            &snapshot,
            Arc::new(NoMcpToolUis),
            &before,
            after.as_ref(),
            &Default::default(),
        )
    };
    let start = read(ConversationBound::Turn(4), None).unwrap();
    let places: Vec<u32> = start.messages.iter().map(|message| message.turn).collect();
    assert_eq!(places, vec![0, 1, 2, 3]);
    assert!(!start.more);
    let middle = read(
        ConversationBound::Turn(30),
        Some(ConversationBound::Turn(27)),
    )
    .unwrap();
    let places: Vec<u32> = middle.messages.iter().map(|message| message.turn).collect();
    assert_eq!(places, vec![27, 28, 29]);
    let nearest = read(ConversationBound::Turn(30), None).unwrap();
    assert_eq!(nearest.messages.last().unwrap().turn, 29);
    assert_eq!(nearest.messages[0].turn, 0);
    assert!(read(ConversationBound::Turn(60), None).is_none());
    assert!(read(ConversationBound::Turn(3), Some(ConversationBound::Turn(5))).is_none());
}

#[test]
fn spec_panelask_020_a_turn_is_read_from_anywhere_in_the_chat_with_what_the_person_last_steered() {
    let mut snapshot = chat(
        &(0..60)
            .map(|turn| format!("reply {turn}"))
            .collect::<Vec<_>>(),
    );
    let ids = |view: &ConversationView| {
        view.messages
            .iter()
            .map(|message| (message.execution_id.clone(), message.steering_offset))
            .collect::<Vec<_>>()
    };
    assert!(view_of(&snapshot)
        .messages
        .iter()
        .all(|m| m.execution_id != "turn-1"));
    let view = one_turn("conversation", &snapshot, "turn-1").unwrap();
    assert_eq!(ids(&view), [("turn-1".to_owned(), None)]);
    assert_eq!(view.messages[0].parts[0].text, "reply 1");
    for offset in 1..40 {
        let steered = format!("steer-{offset}");
        let mut record = scheduled(&steered, InvocationStage::Injected, Some("turn-1"));
        record.target_event_offset = Some(offset);
        if offset == 39 {
            record.request.user_message = record
                .request
                .user_message
                .clone()
                .sent_by(MessageSender::Internal);
        }
        snapshot.invocations.push(record);
    }
    let view = one_turn("conversation", &snapshot, "turn-1").unwrap();
    assert_eq!(
        ids(&view),
        [
            ("turn-1".to_owned(), None),
            ("steer-38".to_owned(), Some(38))
        ]
    );
    assert!(one_turn("conversation", &snapshot, "never").is_none());
}
