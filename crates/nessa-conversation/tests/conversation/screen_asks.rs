use super::*;
use nessa_workspace_windows::{CardBody, MarkKind};

fn screen(connection: u64) -> SubmittedScreen {
    SubmittedScreen {
        app: "Mail".into(),
        reach: ScreenReach::All,
        shown: None,
        missed: Vec::new(),
        connection,
    }
}

fn turn(execution: &str) -> ScreenTurn {
    in_chat("00000000-0000-4000-8000-000000000001", execution)
}

fn in_chat(chat: &str, execution: &str) -> ScreenTurn {
    ScreenTurn {
        conversation: ConversationId::new(chat).unwrap(),
        execution: execution.into(),
    }
}

fn asked(told: ScreenTold) -> (u64, String) {
    match told {
        ScreenTold::Asked { id, execution, .. } => (id, execution),
        ended => panic!("{ended:?}"),
    }
}

#[tokio::test]
async fn spec_onscreen_008_only_the_connection_that_sent_the_turn_is_asked_and_may_answer() {
    let asks = Arc::new(ScreenAsks::default());
    let (panel, mut told) = asks.open(1);
    let (other, mut other_told) = asks.open(2);
    assert!(asks.offer(&turn("turn"), screen(1)));
    assert!(
        !asks.offer(&turn("turn"), screen(2)),
        "a turn keeps its connection"
    );
    let answered = asks.ask(&turn("turn"), ScreenAction::Read).unwrap();
    let (id, execution) = asked(told.try_recv().unwrap());
    assert_eq!(execution, "turn");
    assert!(other_told.try_recv().is_err());
    assert!(!other.answer(id, ScreenAnswer::Unsure { found: None }));
    assert!(panel.answer(id, ScreenAnswer::Unsure { found: None }));
    assert!(!panel.answer(id, ScreenAnswer::Unsure { found: None }));
    assert_eq!(answered.await, Ok(ScreenAnswer::Unsure { found: None }));
}

#[tokio::test]
async fn spec_onscreen_008_a_turn_is_forgotten_when_it_or_its_connection_ends() {
    let asks = Arc::new(ScreenAsks::default());
    assert!(!asks.offer(&turn("turn"), screen(1)), "nobody is connected");
    let (panel, mut told) = asks.open(1);
    assert!(asks.offer(&turn("one"), screen(1)) && asks.offer(&turn("two"), screen(1)));
    let waiting = asks.ask(&turn("one"), ScreenAction::Read).unwrap();
    asks.over(&turn("one"));
    assert!(waiting.await.is_err());
    asked(told.try_recv().unwrap());
    let execution = "one".to_owned();
    assert_eq!(
        told.try_recv(),
        Ok(ScreenTold::Ended {
            execution,
            end: ScreenEnd::Finished
        })
    );
    assert!(matches!(
        asks.ask(&turn("one"), ScreenAction::Read),
        Err(NotAsked::Gone)
    ));

    let waiting = asks.ask(&turn("two"), ScreenAction::Read).unwrap();
    drop(panel);
    assert!(waiting.await.is_err());
    assert_eq!(asks.offered(&turn("two")), None);
    let _again = asks.open(1);
    assert!(matches!(
        asks.ask(&turn("two"), ScreenAction::Read),
        Err(NotAsked::Gone)
    ));
}

#[test]
fn spec_onscreen_008_a_message_that_was_not_sent_offers_nothing() {
    let asks = Arc::new(ScreenAsks::default());
    let _panel = asks.open(1);
    drop(OfferedScreen::new(asks.clone(), turn("refused"), screen(1)));
    assert_eq!(asks.offered(&turn("refused")), None);
    OfferedScreen::new(asks.clone(), turn("sent"), screen(1)).sent();
    drop(OfferedScreen::new(asks.clone(), turn("sent"), screen(1)));
    assert_eq!(asks.offered(&turn("sent")), Some(screen(1)));
}

#[test]
fn a_panel_holds_a_few_requests_and_its_newest_turns() {
    let asks = Arc::new(ScreenAsks::default());
    let (_panel, _told) = asks.open(1);
    for at in 0..=MAX_SCREEN_TURNS {
        assert!(asks.offer(&turn(&at.to_string()), screen(1)));
    }
    assert_eq!(asks.offered(&turn("0")), None);
    let waiting: Vec<_> = (0..MAX_SCREEN_ASKS)
        .map(|_| asks.ask(&turn("1"), ScreenAction::Read).unwrap())
        .collect();
    assert!(matches!(
        asks.ask(&turn("1"), ScreenAction::Read),
        Err(NotAsked::Busy)
    ));
    drop(waiting);
    assert!(asks.ask(&turn("1"), ScreenAction::Read).is_ok());
}

#[tokio::test]
async fn spec_onscreen_008_a_turn_of_the_same_name_in_another_chat_reaches_nothing() {
    let asks = Arc::new(ScreenAsks::default());
    let (_panel, mut told) = asks.open(1);
    assert!(asks.offer(&turn("same"), screen(1)));
    let other = in_chat("00000000-0000-4000-8000-000000000002", "same");
    assert_eq!(asks.offered(&other), None);
    let refused = asks.ask(&other, ScreenAction::Read);
    assert!(matches!(refused, Err(NotAsked::Gone)));
    asks.over(&other);
    asks.let_go(&other.conversation);
    assert!(asks.offered(&turn("same")).is_some());
    assert!(told.try_recv().is_err());
    asks.let_go(&turn("same").conversation);
    assert_eq!(asks.offered(&turn("same")), None);
}

#[tokio::test]
async fn spec_onscreen_008_a_panel_that_stopped_listening_still_hears_that_a_turn_ended() {
    let asks = Arc::new(ScreenAsks::default());
    let (_panel, mut told) = asks.open(1);
    let mut held = Vec::new();
    for at in 0..=TOLD_ROOM {
        let name = at.to_string();
        if !asks.offer(&turn(&name), screen(1)) {
            break;
        }
        held.push(name.clone());
        if at + 2 < TOLD_ROOM {
            asks.over(&turn(&name));
        }
    }
    assert_eq!(
        held.len(),
        TOLD_ROOM,
        "a turn with no room to end is refused"
    );
    let last = held.last().unwrap();
    let refused = asks.ask(&turn(last), ScreenAction::Read);
    assert!(matches!(refused, Err(NotAsked::Busy)));
    asks.over(&turn(&held[TOLD_ROOM - 2]));
    asks.over(&turn(last));
    for execution in held {
        assert_eq!(
            told.recv().await,
            Some(ScreenTold::Ended {
                execution,
                end: ScreenEnd::Finished
            })
        );
    }
    assert!(asks.offer(&turn("next"), screen(1)));
}

#[test]
fn spec_onscreen_012_a_turn_ends_with_the_question_it_asked() {
    let asks = Arc::new(ScreenAsks::default());
    let (_panel, mut told) = asks.open(1);
    assert!(asks.offer(&turn("one"), screen(1)) && asks.offer(&turn("two"), screen(1)));
    asks.asked_person(&turn("one"), "first");
    asks.asked_person(&turn("one"), "second");
    asks.asked_person(&turn("gone"), "third");
    assert!(asks.offer(&turn("taken"), screen(1)));
    asks.asked_person(&turn("taken"), "fourth");
    let asked = ScreenEnd::Asked("second".into());
    for (execution, end) in [
        ("one", asked),
        ("two", ScreenEnd::Finished),
        ("taken", ScreenEnd::Taken),
    ] {
        if execution == "taken" {
            asks.let_go(&turn(execution).conversation);
        }
        asks.over(&turn(execution));
        let ended = ScreenTold::Ended {
            execution: execution.into(),
            end,
        };
        assert_eq!(told.try_recv(), Ok(ended));
    }
}

#[test]
fn spec_onscreen_034_the_agent_is_told_what_this_turn_may_use_and_nothing_once_it_is_over() {
    let asks = Arc::new(ScreenAsks::default());
    let _panel = asks.open(1);
    let offers = ChatScreenOffers {
        asks: asks.clone(),
        conversation: turn("held").conversation,
    };
    let told = |execution: &str| {
        let offer = offers.offer(&ExecutionId::new(execution).unwrap());
        offer.map(|offer| offer.text().to_owned())
    };
    assert!(asks.offer(&turn("held"), screen(1)));
    let point = SubmittedScreen {
        reach: ScreenReach::Point,
        ..screen(1)
    };
    assert!(asks.offer(&turn("panel"), point));
    let all = SCREEN_OFFERED_ALL.to_owned();
    let only_points = SCREEN_OFFERED_POINT.to_owned();
    assert_eq!(told("held").as_deref(), Some(all.as_str()));
    assert_eq!(told("panel").as_deref(), Some(only_points.as_str()));
    assert_eq!(told("elsewhere"), None);
    let mark = Mark {
        kind: MarkKind::Box,
        from: ScreenSpot { x: 780, y: 110 },
        to: ScreenSpot { x: 860, y: 170 },
        label: Some("Send".into()),
    };
    let shown = ScreenShown {
        text: "This one sends it.".into(),
        body: None,
        at: Some(ScreenSpot { x: 820, y: 140 }),
        marks: vec![mark.clone()],
        step: None,
        guess: None,
    };
    let with = |shown| SubmittedScreen {
        shown: Some(shown),
        ..screen(1)
    };
    let offered = |execution: &str, shown| {
        assert!(asks.offer(&turn(execution), with(shown)));
        told(execution).unwrap()
    };
    let text = offered("marked", shown.clone());
    let card = text.strip_prefix(&format!("{all} {SCREEN_SHOWN}"));
    let card: serde_json::Value = serde_json::from_str(card.unwrap()).unwrap();
    let (from, to) = (json!({"x": 780, "y": 110}), json!({"x": 860, "y": 170}));
    let boxed = json!({"kind": "box", "from": from, "to": to, "label": "Send"});
    let at = json!({"x": 820, "y": 140});
    let whole = json!({"text": "This one sends it.", "at": at, "marks": [boxed]});
    assert_eq!(card, whole);
    let stepped = ScreenShown {
        body: Some(CardBody::Drawing),
        at: None,
        marks: Vec::new(),
        step: Some(2),
        guess: Some(620),
        ..shown.clone()
    };
    let text = offered("drawn", stepped);
    let (_, card) = text.split_once(SCREEN_SHOWN).unwrap();
    let card: serde_json::Value = serde_json::from_str(card).unwrap();
    let text = "This one sends it.";
    let whole = json!({"text": text, "body": "drawing", "step": 2, "guess": 620});
    assert_eq!(card, whole);
    let longest = Mark {
        label: Some("\u{1f600}".repeat(24)),
        kind: MarkKind::Underline,
        from: ScreenSpot { x: 1000, y: 1000 },
        to: ScreenSpot { x: 1000, y: 1000 },
    };
    let fullest = |letter: &str| ScreenShown {
        text: letter.repeat(280),
        body: Some(CardBody::Question),
        marks: vec![longest.clone(); 5],
        step: Some(8),
        guess: Some(1600),
        ..shown.clone()
    };
    let text = offered("full", fullest("\u{1f600}"));
    assert!(
        text.contains(SCREEN_SHOWN),
        "all that fits the protocol is told"
    );
    let text = offered("unseen letters", fullest("\u{1}"));
    let (_, card) = text.split_once(SCREEN_SHOWN).unwrap();
    let card: serde_json::Value = serde_json::from_str(card).unwrap();
    assert_eq!(card["text"], " ".repeat(280));
    let text = offered("too long", fullest("four"));
    assert!(text.contains(SCREEN_SHOWN));
    let text = offered("far too long", fullest(&"long".repeat(4)));
    assert_eq!(text, all);
    let missed: Vec<String> = ["line pink 1,1", "dance"].map(Into::into).into();
    let unread = SubmittedScreen {
        missed: missed.clone(),
        ..with(shown)
    };
    assert!(asks.offer(&turn("unread"), unread));
    let text = told("unread").unwrap();
    let (before, told_missed) = text.split_once(SCREEN_MISSED).unwrap();
    assert!(before.contains(SCREEN_SHOWN));
    assert_eq!(
        serde_json::from_str::<Vec<String>>(told_missed).unwrap(),
        missed
    );
    asks.over(&turn("panel"));
    assert_eq!(told("panel"), None);
}

#[test]
fn spec_onscreen_033_a_turn_looks_once_at_a_time() {
    let asks = Arc::new(ScreenAsks::default());
    let _panel = asks.open(1);
    assert!(asks.offer(&turn("one"), screen(1)) && asks.offer(&turn("two"), screen(1)));
    let looking = asks.look(&turn("one")).unwrap();
    assert_eq!(asks.look(&turn("one")).err(), Some(NotAsked::Busy));
    assert!(asks.look(&turn("two")).is_ok());
    drop(looking);
    assert!(asks.look(&turn("one")).is_ok());
    asks.over(&turn("one"));
    assert_eq!(asks.look(&turn("one")).err(), Some(NotAsked::Gone));
}

#[test]
fn spec_onscreen_032_a_panel_hears_that_its_offer_was_not_taken() {
    let asks = Arc::new(ScreenAsks::default());
    let (_panel, mut told) = asks.open(1);
    for connection in [1, 2] {
        let offered = OfferedScreen::by(false, asks.clone(), turn("theirs"), screen(connection));
        assert!(offered.is_none());
    }
    let execution = "theirs".to_owned();
    let end = ScreenEnd::Taken;
    assert_eq!(told.try_recv(), Ok(ScreenTold::Ended { execution, end }));
    assert!(told.try_recv().is_err());
    assert_eq!(asks.offered(&turn("theirs")), None);
}
