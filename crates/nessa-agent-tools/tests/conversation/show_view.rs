use super::*;
use nessa_agent_domain::agent_execution::prompts::{ViewId, ViewPress, ViewVersion};
use nessa_session_view::agent_view::{ConversationAgentView, ViewState};

fn draft(text: &str) -> Value {
    json!({
        "kind": "message",
        "message": {"to": "Mia", "text": text},
        "actions": [
            {"id": "send", "label": "Send", "answer": "Send it."},
            {"id": "shorter", "label": "Shorter", "answer": "Make it shorter."},
        ],
        "fallback": "A message to Mia is ready.",
    })
}

fn naming(mut arguments: Value, view: &Value) -> Value {
    arguments["viewId"] = view["viewId"].clone();
    arguments["ifRevision"] = view["revision"].clone();
    arguments
}

async fn shown(tools: &mut Tools, arguments: Value) -> Value {
    let answer = tools.call("show_view", arguments).await;
    assert_eq!(answer["isError"], false, "{answer}");
    answer["structuredContent"].clone()
}

async fn refused(tools: &mut Tools, arguments: Value) -> Value {
    let answer = tools.call("show_view", arguments).await;
    assert_eq!(answer["isError"], true, "{answer}");
    answer["structuredContent"]["error"].clone()
}

async fn on_screen(fixture: &Published) -> ConversationAgentView {
    let view = fixture
        .service
        .read(fixture.source.clone(), caller("look"))
        .await
        .unwrap();
    view.messages
        .iter()
        .flat_map(|message| message.views.clone())
        .next()
        .unwrap()
}

fn pressing(view: &ConversationAgentView, action: &str, text: &str) -> SubmittedMessage {
    SubmittedMessage {
        text: text.into(),
        press: Some(
            ViewPress::new(
                ViewId::read(&view.view_id).unwrap(),
                ViewVersion::read(&view.version).unwrap(),
                action,
            )
            .unwrap(),
        ),
        ..SubmittedMessage::default()
    }
}

async fn send(
    fixture: &Published,
    execution: &str,
    message: SubmittedMessage,
    mode: SubmissionMode,
) -> Result<String, ConversationError> {
    fixture
        .service
        .submit(
            fixture.source.clone(),
            caller(execution),
            execution.into(),
            message,
            mode,
        )
        .await
        .map(|receipt| receipt.execution_id)
}

#[tokio::test]
async fn a_press_is_taken_once_and_only_for_what_was_on_screen() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    let first = shown(&mut tools, draft("Running late.")).await;
    let seen = on_screen(&fixture).await;
    assert_eq!(
        (seen.version.as_str(), seen.state),
        ("1.0", ViewState::Open)
    );

    let changed = shown(&mut tools, naming(draft("Ten minutes late."), &first)).await;
    assert_eq!(changed["viewId"], first["viewId"]);
    assert_eq!(changed["revision"], 2);
    assert_eq!(
        refused(&mut tools, naming(draft("Old"), &first)).await,
        "view_changed:2"
    );

    let queued = SubmissionMode::Queue;
    let late = send(
        &fixture,
        "late",
        pressing(&seen, "send", "Send it."),
        queued,
    )
    .await;
    assert!(matches!(late, Err(ConversationError::ViewChanged)));

    let seen = on_screen(&fixture).await;
    assert_eq!(seen.version, "2.0");
    for (action, text) in [("send", "Send it to Tom."), ("other", "Send it.")] {
        assert!(matches!(
            send(&fixture, "wrong", pressing(&seen, action, text), queued).await,
            Err(ConversationError::InvalidInput)
        ));
    }
    assert!(matches!(
        send(
            &fixture,
            "steered",
            pressing(&seen, "send", "Send it."),
            SubmissionMode::Steer
        )
        .await,
        Err(ConversationError::InvalidInput)
    ));

    let press = || pressing(&seen, "send", "Send it.");
    assert_eq!(
        send(&fixture, "press", press(), queued).await.unwrap(),
        "press"
    );
    assert_eq!(
        send(&fixture, "press", press(), queued).await.unwrap(),
        "press",
        "the same press again is answered as it was"
    );
    assert!(
        send(
            &fixture,
            "press",
            pressing(&seen, "shorter", "Send it."),
            queued
        )
        .await
        .is_err(),
        "one message never stands for two buttons"
    );
    assert!(matches!(
        send(&fixture, "twice", press(), queued).await,
        Err(ConversationError::ViewChanged)
    ));
    let answered = on_screen(&fixture).await;
    assert_eq!(answered.state, ViewState::Answered);
    assert_eq!(answered.pressed.as_deref(), Some("send"));

    let mut end = naming(json!({}), &changed);
    end["end"] = json!(true);
    assert_eq!(shown(&mut tools, end).await["state"], "ended");
    let ended = on_screen(&fixture).await;
    assert_eq!(ended.state, ViewState::Ended);
    assert!(matches!(
        send(
            &fixture,
            "after",
            pressing(&ended, "send", "Send it."),
            queued
        )
        .await,
        Err(ConversationError::ViewChanged)
    ));
    let _ = release.send(());
}

#[tokio::test]
async fn an_answered_view_opens_again_when_its_turn_ends() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    shown(&mut tools, draft("Running late.")).await;
    let seen = on_screen(&fixture).await;
    let press = pressing(&seen, "shorter", "Make it shorter.");
    send(&fixture, "press", press.clone(), SubmissionMode::Queue)
        .await
        .unwrap();
    let _ = release.send(());
    let open = tokio::time::timeout(TURN_HOLD_HANG, async {
        loop {
            let view = on_screen(&fixture).await;
            if view.state == ViewState::Open {
                break view;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(open.version, "1.1");
    assert!(matches!(
        send(&fixture, "held-up", press, SubmissionMode::Queue).await,
        Err(ConversationError::ViewChanged)
    ));
}

#[tokio::test]
async fn spec_chatview_011_a_view_past_the_turns_four_or_of_another_kind_is_refused() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    let mut steps = draft("Hi");
    steps["kind"] = json!("steps");
    assert_eq!(refused(&mut tools, steps).await, "view_kind");
    let unknown = json!({"viewId": "0".repeat(32), "ifRevision": 1, "end": true});
    assert_eq!(refused(&mut tools, unknown).await, "view_not_found");
    for _ in 0..4 {
        shown(&mut tools, draft("Hi")).await;
    }
    assert_eq!(refused(&mut tools, draft("Hi")).await, "view_limit_reached");
    let _ = release.send(());
}

#[tokio::test]
async fn spec_chatview_020_the_answer_names_the_buttons_the_card_has_now() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    let first = shown(&mut tools, draft("Running late.")).await;
    assert_eq!(first["buttons"], json!(["Send", "Shorter"]));

    let mut one = naming(draft("Ten minutes late."), &first);
    one["actions"].as_array_mut().unwrap().truncate(1);
    let changed = shown(&mut tools, one).await;
    assert_eq!(changed["buttons"], json!(["Send"]));

    let mut end = naming(json!({}), &changed);
    end["end"] = json!(true);
    assert_eq!(shown(&mut tools, end).await.get("buttons"), None);

    let timer = json!({
        "kind": "timer",
        "timer": {"label": "Tea", "seconds": 300},
        "fallback": "A timer for tea.",
    });
    assert_eq!(shown(&mut tools, timer).await.get("buttons"), None);
    let _ = release.send(());
}
