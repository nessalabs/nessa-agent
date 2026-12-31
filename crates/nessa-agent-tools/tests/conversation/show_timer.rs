use super::*;
use nessa_conversation::application::TimerPressError;
use nessa_session_view::agent_view::{ClockState, ConversationAgentView, ViewClock};
use nessa_session_view::view::{ConversationBound, ConversationPoint};
use nessa_view_timers::domain::Control;

const MINUTE: u64 = 60_000;

fn tea() -> Value {
    json!({"label": "Tea", "seconds": 1200})
}

async fn called(tools: &mut Tools, arguments: Value, is_error: bool) -> Value {
    called_as("set_timer", tools, arguments, is_error).await
}

async fn called_as(name: &str, tools: &mut Tools, arguments: Value, is_error: bool) -> Value {
    let answer = tools.call(name, arguments).await;
    assert_eq!(answer["isError"], is_error, "{answer}");
    answer["structuredContent"].clone()
}

async fn look(fixture: &Published) -> (String, ConversationAgentView) {
    let source = fixture.source.clone();
    let view = fixture.service.read(source, caller("look")).await.unwrap();
    let mut shown = view.messages.iter().flat_map(|message| &message.views);
    let first = shown.next().cloned().unwrap();
    (view.revision, first)
}

async fn clock(fixture: &Published) -> ViewClock {
    look(fixture).await.1.clock.expect("the timer has a clock")
}

async fn press(
    fixture: &Published,
    who: &str,
    request: &str,
    control: Control,
    seen: u32,
) -> Result<(), TimerPressError> {
    let mut by = caller(request);
    by.principal_id = PrincipalId::new(who).unwrap();
    let (chat, view) = (fixture.source.clone(), look(fixture).await.1.view_id);
    let service = &fixture.service;
    service
        .press_view_timer(chat, by, view, control, seen)
        .await
}

async fn until(fixture: &Published, what: &str, holds: impl Fn(&ViewClock) -> bool) -> ViewClock {
    let waits = async {
        loop {
            let clock = clock(fixture).await;
            if holds(&clock) {
                break clock;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    };
    let found = tokio::time::timeout(TURN_HOLD_HANG, waits).await;
    found.unwrap_or_else(|_| panic!("the timer never {what}"))
}

#[tokio::test]
async fn spec_chatview_006_only_a_person_in_the_chat_controls_the_timer_they_saw() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    called(&mut tools, tea(), false).await;
    let (before, _) = look(&fixture).await;
    let running = clock(&fixture).await;
    assert_eq!((running.state, running.revision), (ClockState::Running, 1));
    assert_eq!(running.ends_at_ms, Some(20 * MINUTE));

    fixture.timer_clock.at(5 * MINUTE);
    let stranger = press(&fixture, "stranger", "s", Control::Cancel, 1).await;
    assert!(
        matches!(stranger, Err(TimerPressError::Chat(_))),
        "{stranger:?}"
    );
    assert_eq!(clock(&fixture).await, running);

    press(&fixture, "person", "p", Control::Pause, 1)
        .await
        .unwrap();
    press(&fixture, "person", "p", Control::Pause, 1)
        .await
        .unwrap();
    let paused = clock(&fixture).await;
    assert_eq!((paused.state, paused.revision), (ClockState::Paused, 2));
    assert_eq!(paused.left_ms, Some(15 * MINUTE));
    assert_ne!(look(&fixture).await.0, before, "the chat is read again");
    assert!(matches!(
        press(&fixture, "person", "late", Control::Cancel, 1).await,
        Err(TimerPressError::Changed)
    ));
    assert!(matches!(
        press(&fixture, "person", "p", Control::Resume, 2).await,
        Err(TimerPressError::RequestReused)
    ));
    let _ = release.send(());
}

#[tokio::test]
async fn spec_chatview_006_the_record_names_who_pressed_in_a_shared_chat() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    called(&mut tools, tea(), false).await;
    let view = look(&fixture).await.1.view_id;
    let mut sam = caller("pause");
    sam.person = Some(PrincipalId::new("sam").unwrap());
    let press = |by, control, seen| {
        let (chat, view) = (fixture.source.clone(), view.clone());
        fixture
            .service
            .press_view_timer(chat, by, view, control, seen)
    };
    press(sam, Control::Pause, 1).await.unwrap();
    let owner = press(caller("pause"), Control::Pause, 1).await;
    assert!(
        matches!(owner, Err(TimerPressError::Changed)),
        "Sam's press is not the owner's: {owner:?}"
    );
    let _ = release.send(());
}

#[tokio::test]
async fn spec_chatview_006_the_next_message_ends_undo() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    called(&mut tools, tea(), false).await;
    press(&fixture, "person", "c", Control::Cancel, 1)
        .await
        .unwrap();
    assert!(clock(&fixture).await.open_until_ms.is_some());
    let next = fixture.service.submit(
        fixture.source.clone(),
        caller("next"),
        "next".into(),
        message("thanks"),
        SubmissionMode::Queue,
    );
    next.await.unwrap();
    let closed = |clock: &ViewClock| clock.open_until_ms.is_none();
    let cancelled = until(&fixture, "closes", closed).await;
    assert_eq!(cancelled.state, ClockState::Cancelled);
    let seen = cancelled.revision;
    let undo = press(&fixture, "person", "undo", Control::Undo, seen).await;
    assert!(matches!(undo, Err(TimerPressError::Changed)), "{undo:?}");
    let named = press(&fixture, "person", "next", Control::Undo, seen).await;
    assert!(
        matches!(named, Err(TimerPressError::RequestReused)),
        "the record names the person and the message: {named:?}"
    );
    let _ = release.send(());
}

#[tokio::test]
async fn spec_chatview_006_a_timer_on_an_earlier_page_stands_as_it_does_now() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    called(&mut tools, tea(), false).await;
    press(&fixture, "person", "p", Control::Pause, 1)
        .await
        .unwrap();
    let _ = release.send(());
    let next = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "next").await;
    let before = ConversationBound::Point(ConversationPoint {
        execution_id: "next".into(),
        at: None,
    });
    let (chat, by) = (fixture.source.clone(), caller("earlier"));
    let page = fixture.service.read_earlier(&chat, &by, &before, None);
    let page = page.await.unwrap();
    let mut views = page.messages.iter().flat_map(|message| &message.views);
    let clock = views.next().unwrap().clock.unwrap();
    assert_eq!((clock.state, clock.revision), (ClockState::Paused, 2));
    let _ = next.send(());
}

#[tokio::test]
async fn spec_chatview_005_a_timer_rings_after_its_turn_and_a_deleted_chat_has_none() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    called(&mut tools, tea(), false).await;
    let _ = release.send(());
    fixture.timer_clock.at(20 * MINUTE);
    let rang = |clock: &ViewClock| clock.state == ClockState::Finished;
    until(&fixture, "rings", rang).await;
    let up = fixture.timers.rings_up().await;
    assert_eq!((up.len(), up[0].label.as_str()), (1, "Tea"));

    let chat = fixture.source.clone();
    let _ = fixture.service.delete(chat, caller("delete")).await;
    let chat = fixture.source.to_string();
    let gone = async {
        while !fixture.timers.of_chat(&chat).await.unwrap().is_empty() {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(TURN_HOLD_HANG, gone).await.unwrap();
}

#[tokio::test]
async fn spec_chatview_014_an_agent_ends_its_timer_and_never_changes_it() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    let shown = called(&mut tools, tea(), false).await;
    let naming = |mut arguments: Value| {
        arguments["viewId"] = shown["viewId"].clone();
        arguments["ifRevision"] = shown["revision"].clone();
        arguments
    };
    let refused = called(&mut tools, naming(tea()), true).await;
    assert_eq!(refused["error"], "invalid_request");
    let message = naming(json!({
        "kind": "message",
        "message": {"to": "Mia", "text": "Tea is ready."},
        "actions": [{"id": "send", "label": "Send", "answer": "Send it."}],
        "fallback": "A message to Mia.",
    }));
    let refused = called_as("show_view", &mut tools, message, true).await;
    assert_eq!(refused["error"], "view_timer_stays");
    assert_eq!(clock(&fixture).await.revision, 1);

    let ended = called_as("show_view", &mut tools, naming(json!({"end": true})), false).await;
    assert_eq!(ended["state"], "ended");
    let cancelled = clock(&fixture).await;
    assert_eq!(cancelled.state, ClockState::Cancelled);
    assert!(cancelled.open_until_ms.is_some(), "the person can undo it");
    assert_eq!(fixture.timer_clock.armed(), [0_u64; 0]);
    let _ = release.send(());
}

#[tokio::test]
async fn spec_chatview_014_a_timer_the_turn_has_no_room_for_never_runs() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    for _ in 0..4 {
        called(&mut tools, tea(), false).await;
    }
    let refused = called(&mut tools, tea(), true).await;
    assert_eq!(refused["error"], "view_limit_reached");
    let kept = fixture.timers.of_chat(&fixture.source.to_string()).await;
    assert_eq!(kept.unwrap().len(), 4);
    assert_eq!(fixture.timer_clock.armed().len(), 4);
    let _ = release.send(());
}

#[tokio::test]
async fn spec_chatview_015_a_timer_the_view_no_longer_lists_sends_its_clock() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    called(&mut tools, tea(), false).await;
    let timer = look(&fixture).await.1.view_id;
    let _ = release.send(());
    for name in ["one", "two", "three", "four"] {
        let long = message(&name.repeat(6_000));
        let chat = fixture.source.clone();
        let sent =
            fixture
                .service
                .submit(chat, caller(name), name.into(), long, SubmissionMode::Queue);
        sent.await.unwrap();
    }
    let read = || {
        let chat = fixture.source.clone();
        async { fixture.service.read(chat, caller("read")).await.unwrap() }
    };
    let passed = async {
        loop {
            let view = read().await;
            if view.earlier && view.messages.iter().all(|turn| turn.views.is_empty()) {
                break view;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    };
    let before = tokio::time::timeout(TURN_HOLD_HANG, passed).await.unwrap();
    let clocks: Vec<_> = before.timer_clocks.iter().map(|it| &it.view_id).collect();
    assert_eq!(clocks, [&timer]);
    let (chat, by) = (fixture.source.clone(), caller("pause"));
    let paused = fixture
        .service
        .press_view_timer(chat, by, timer, Control::Pause, 1);
    paused.await.unwrap();
    let after = read().await;
    assert_ne!(after.revision, before.revision);
    let clock = after.timer_clocks[0].clock;
    assert_eq!((clock.state, clock.revision), (ClockState::Paused, 2));
}
