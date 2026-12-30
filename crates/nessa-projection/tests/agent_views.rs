use super::tests::{completed_snapshot, projection, scheduled};
use crate::projection::{bound_view, earlier_turns, Projection, MAX_VIEW_BYTES};
use crate::tool_uis::NoMcpToolUis;
use nessa_agent_domain::agent_execution::executions::{ExecutionId, InvocationStage};
use nessa_agent_domain::agent_execution::prompts::{
    PromptText, UserMessage, ViewId, ViewPress, ViewVersion,
};
use nessa_agent_domain::agent_execution::sessions::{ViewBody, ViewRecord};
use nessa_agent_ports::agent_execution::sessions::{queued_turn, SessionSnapshot};
use nessa_session_view::agent_view::{ConversationAgentView, ViewState};
use nessa_session_view::view::{ConversationBound, ConversationPoint, ConversationView};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Turn {
    Over,
    Waiting,
}

fn view_id() -> ViewId {
    ViewId::from_bytes([7; 16])
}

fn shown(turn: &str, revision: u32, text: &str) -> ViewRecord {
    ViewRecord {
        view: view_id(),
        turn: ExecutionId::new(turn).unwrap(),
        changed_by: ExecutionId::new(turn).unwrap(),
        revision,
        body: ViewBody::new(
            serde_json::json!({
                "kind": "message",
                "message": {"to": "Mia", "text": text},
                "actions": [{"id": "send", "label": "Send", "answer": "Send it."}],
                "fallback": "A message to Mia is ready.",
            })
            .to_string(),
        )
        .unwrap(),
        ended: false,
    }
}

fn chat(turns: &[(&str, Turn)]) -> SessionSnapshot {
    let mut snapshot = completed_snapshot("turn", Vec::new());
    snapshot.invocations = turns
        .iter()
        .map(|(id, turn)| {
            let mut record = scheduled(id, InvocationStage::Cancelled, None);
            if *turn == Turn::Waiting {
                record.scheduling.truncate(1);
            }
            record
        })
        .collect();
    snapshot.queue_history = queued_turn::queue_history(&snapshot.invocations);
    snapshot
}

fn press(snapshot: &mut SessionSnapshot, turn: usize, version: &str) {
    let press = ViewPress::new(view_id(), ViewVersion::read(version).unwrap(), "send").unwrap();
    snapshot.invocations[turn].request.user_message =
        UserMessage::text_only(PromptText::new("Send it.").unwrap()).pressing(Some(press));
}

fn view_of(snapshot: &SessionSnapshot, live: &[&str]) -> ConversationView {
    bound_view(
        Projection::from_snapshot(
            "conversation".into(),
            projection().read().capabilities,
            Some(snapshot),
            live.iter().map(|turn| (*turn).to_owned()).collect(),
            None,
        )
        .read(),
    )
}

fn only(view: &ConversationView) -> &ConversationAgentView {
    &view.messages[0].views[0]
}

#[test]
fn a_view_stays_with_the_turn_that_showed_it_as_it_is_now() {
    let mut snapshot = chat(&[("turn-0", Turn::Over), ("turn-1", Turn::Over)]);
    snapshot.views.push(ViewRecord {
        changed_by: ExecutionId::new("turn-1").unwrap(),
        ..shown("turn-0", 2, "Later")
    });
    let view = view_of(&snapshot, &[]);
    assert!(view.messages[1].views.is_empty());
    let wire = serde_json::to_value(only(&view)).unwrap();
    assert_eq!(
        wire,
        serde_json::json!({
            "viewId": view_id().to_string(),
            "version": "2.0",
            "state": "open",
            "kind": "message",
            "message": {"to": "Mia", "text": "Later"},
            "actions": [{"id": "send", "label": "Send", "answer": "Send it."}],
            "fallback": "A message to Mia is ready.",
        })
    );
}

#[test]
fn spec_chatview_010_a_saved_view_that_breaks_its_rules_is_not_drawn() {
    let actions = serde_json::json!([{"id": "Send it", "label": "Send", "answer": "Send it."}]);
    let misnamed = serde_json::json!({
        "kind": "message", "message": {"to": "Mia", "text": "Hi"},
        "actions": actions, "fallback": "A message.",
    });
    for body in [
        "not json",
        "[]",
        r#"{"kind":"steps"}"#,
        &misnamed.to_string(),
    ] {
        let mut snapshot = chat(&[("turn-0", Turn::Over)]);
        snapshot.views.push(ViewRecord {
            body: ViewBody::new(body).unwrap(),
            ..shown("turn-0", 2, "Hi")
        });
        let view = view_of(&snapshot, &[]);
        assert!(view.messages[0].views.is_empty(), "{body}");
        assert!(view.changed_views.is_empty(), "{body}");
    }
}

#[test]
fn a_press_answers_the_view_until_its_turn_ends() {
    let mut snapshot = chat(&[("turn-0", Turn::Over), ("turn-1", Turn::Over)]);
    snapshot.views.push(shown("turn-0", 1, "Hi"));
    press(&mut snapshot, 1, "1.0");
    let ended = view_of(&snapshot, &[]);
    assert_eq!(only(&ended).state, ViewState::Open);
    assert_eq!(only(&ended).version, "1.1");
    assert_eq!(only(&ended).pressed, None);
    assert_eq!(ended.messages[1].press.as_ref().unwrap().action, "send");

    let mut snapshot = chat(&[("turn-0", Turn::Over), ("turn-1", Turn::Waiting)]);
    snapshot.views.push(shown("turn-0", 1, "Hi"));
    press(&mut snapshot, 1, "1.0");
    let running = view_of(&snapshot, &["turn-1"]);
    assert_eq!(only(&running).state, ViewState::Answered);
    assert_eq!(only(&running).version, "1.0");
    assert_eq!(only(&running).pressed.as_deref(), Some("send"));

    snapshot.views[0] = shown("turn-0", 2, "Changed");
    let changed = view_of(&snapshot, &["turn-1"]);
    assert_eq!(only(&changed).state, ViewState::Open);
    assert_eq!(only(&changed).version, "2.0");

    snapshot.views[0].ended = true;
    assert_eq!(only(&view_of(&snapshot, &[])).state, ViewState::Ended);
}

#[test]
fn an_earlier_page_carries_its_views() {
    let mut snapshot = chat(&[("turn-0", Turn::Over), ("turn-1", Turn::Over)]);
    snapshot.views.push(shown("turn-0", 1, "Hi"));
    let page = earlier_turns(
        "conversation",
        &snapshot,
        Arc::new(NoMcpToolUis),
        &ConversationBound::Point(ConversationPoint {
            execution_id: "turn-1".into(),
            at: None,
        }),
        None,
        &Default::default(),
    )
    .unwrap();
    assert_eq!(page.messages[0].views[0].version, "1.0");
}

#[test]
fn the_most_a_turn_shows_fits_a_page() {
    let mut snapshot = chat(&[("turn-0", Turn::Over)]);
    for byte in 0..ViewRecord::MAX_PER_TURN {
        snapshot.views.push(ViewRecord {
            view: ViewId::from_bytes([byte as u8; 16]),
            ..shown("turn-0", 1, &"a".repeat(4_000))
        });
    }
    let view = view_of(&snapshot, &[]);
    assert_eq!(view.messages[0].views.len(), ViewRecord::MAX_PER_TURN);
    assert!(!view.truncated);
    assert!(serde_json::to_vec(&view).unwrap().len() <= MAX_VIEW_BYTES);
}

#[test]
fn a_card_on_a_turn_the_view_no_longer_lists_is_carried_once_it_changed() {
    let long = "x".repeat(20_000);
    let mut turns = vec![("turn-0".to_owned(), Turn::Over)];
    turns.extend((1..=5).map(|at| (format!("turn-{at}"), Turn::Over)));
    let named: Vec<_> = turns
        .iter()
        .map(|(id, turn)| (id.as_str(), *turn))
        .collect();
    let mut snapshot = chat(&named);
    for record in &mut snapshot.invocations {
        record.request.user_message =
            UserMessage::text_only(PromptText::new(long.clone()).unwrap());
    }
    snapshot.views.push(shown("turn-0", 1, "Hi"));
    let listed = |view: &ConversationView| view.messages.iter().any(|it| !it.views.is_empty());
    let untouched = view_of(&snapshot, &[]);
    assert!(!listed(&untouched));
    assert!(untouched.changed_views.is_empty());

    let mut timed = snapshot.clone();
    timed.views[0].body = ViewBody::new(
        serde_json::json!({
            "kind": "timer",
            "timer": {"label": "Tea", "seconds": 60},
            "fallback": "A timer is running.",
        })
        .to_string(),
    )
    .unwrap();
    let ticking = view_of(&timed, &[]);
    assert!(!listed(&ticking));
    assert_eq!(ticking.changed_views.len(), 1, "a timer moves on its own");

    press(&mut snapshot, 5, "1.0");
    let pressed = view_of(&snapshot, &[]);
    assert!(!listed(&pressed));
    assert_eq!(pressed.changed_views.len(), 1);
    assert_eq!(pressed.changed_views[0].version, "1.1");

    let mut short = chat(&[("turn-0", Turn::Over), ("turn-1", Turn::Over)]);
    short.views.push(shown("turn-0", 1, "Hi"));
    press(&mut short, 1, "1.0");
    let whole = view_of(&short, &[]);
    assert!(listed(&whole));
    assert!(whole.changed_views.is_empty());
}

#[test]
fn cards_the_view_lists_take_no_room_from_one_it_does_not() {
    let long = "x".repeat(20_000);
    let names: Vec<_> = (0..=6).map(|at| format!("turn-{at}")).collect();
    let mut snapshot = chat(
        &names
            .iter()
            .map(|name| (name.as_str(), Turn::Over))
            .collect::<Vec<_>>(),
    );
    for record in &mut snapshot.invocations {
        record.request.user_message =
            UserMessage::text_only(PromptText::new(long.clone()).unwrap());
    }
    snapshot.views.push(shown("turn-0", 1, "Hi"));
    for byte in 1..=2 {
        snapshot.views.push(ViewRecord {
            view: ViewId::from_bytes([byte; 16]),
            ..shown("turn-6", 2, &"a".repeat(4_000))
        });
    }
    press(&mut snapshot, 5, "1.0");
    let view = view_of(&snapshot, &[]);
    assert_eq!(view.messages.last().unwrap().views.len(), 2);
    let carried: Vec<_> = view.changed_views.iter().map(|it| &it.view_id).collect();
    assert_eq!(carried, [&view_id().to_string()]);
    assert!(serde_json::to_vec(&view).unwrap().len() <= MAX_VIEW_BYTES);
}

#[test]
fn a_card_may_name_a_button_exactly_when_a_press_may() {
    let names = [
        "",
        "send",
        "SEND",
        "a b",
        "a-b_9",
        "é",
        "a.b",
        &"x".repeat(32),
        &"x".repeat(33),
    ];
    for name in names {
        let card = nessa_session_view::agent_view::checked(serde_json::json!({
            "kind": "message",
            "message": {"to": "Mia", "text": "Hi"},
            "actions": [{"id": name, "label": "Send", "answer": "Send it."}],
            "fallback": "A message.",
        }));
        let press = ViewPress::new(view_id(), ViewVersion::read("1.0").unwrap(), name);
        assert_eq!(card.is_ok(), press.is_ok(), "{name}");
    }
}
