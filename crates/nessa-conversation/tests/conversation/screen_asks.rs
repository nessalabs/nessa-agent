use super::*;

fn screen(connection: u64) -> SubmittedScreen {
    SubmittedScreen {
        app: "Mail".into(),
        field: true,
        connection,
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
    assert!(asks.offer("turn", screen(1)));
    assert!(
        !asks.offer("turn", screen(2)),
        "a turn keeps its connection"
    );
    let answered = asks.ask("turn", ScreenAction::Read).unwrap();
    let (id, execution) = asked(told.try_recv().unwrap());
    assert_eq!(execution, "turn");
    assert!(other_told.try_recv().is_err());
    assert!(!other.answer(id, ScreenAnswer::Unsure));
    assert!(panel.answer(id, ScreenAnswer::Unsure));
    assert!(!panel.answer(id, ScreenAnswer::Unsure));
    assert_eq!(answered.await, Ok(ScreenAnswer::Unsure));
}

#[tokio::test]
async fn spec_onscreen_008_a_turn_is_forgotten_when_it_or_its_connection_ends() {
    let asks = Arc::new(ScreenAsks::default());
    assert!(!asks.offer("turn", screen(1)), "nobody is connected");
    let (panel, mut told) = asks.open(1);
    assert!(asks.offer("one", screen(1)) && asks.offer("two", screen(1)));
    let waiting = asks.ask("one", ScreenAction::Read).unwrap();
    asks.over("one");
    assert!(waiting.await.is_err());
    asked(told.try_recv().unwrap());
    let execution = "one".to_owned();
    assert_eq!(told.try_recv(), Ok(ScreenTold::Ended { execution }));
    assert!(matches!(
        asks.ask("one", ScreenAction::Read),
        Err(NotAsked::Gone)
    ));

    let waiting = asks.ask("two", ScreenAction::Read).unwrap();
    drop(panel);
    assert!(waiting.await.is_err());
    assert_eq!(asks.offered("two"), None);
    let _again = asks.open(1);
    assert!(matches!(
        asks.ask("two", ScreenAction::Read),
        Err(NotAsked::Gone)
    ));
}

#[test]
fn spec_onscreen_008_a_message_that_was_not_sent_offers_nothing() {
    let asks = Arc::new(ScreenAsks::default());
    let _panel = asks.open(1);
    drop(OfferedScreen::new(asks.clone(), "refused", screen(1)));
    assert_eq!(asks.offered("refused"), None);
    OfferedScreen::new(asks.clone(), "sent", screen(1)).sent();
    drop(OfferedScreen::new(asks.clone(), "sent", screen(1)));
    assert_eq!(asks.offered("sent"), Some(screen(1)));
}

#[test]
fn a_panel_holds_a_few_requests_and_its_newest_turns() {
    let asks = Arc::new(ScreenAsks::default());
    let (_panel, _told) = asks.open(1);
    for turn in 0..=MAX_SCREEN_TURNS {
        assert!(asks.offer(&turn.to_string(), screen(1)));
    }
    assert_eq!(asks.offered("0"), None);
    let waiting: Vec<_> = (0..MAX_SCREEN_ASKS)
        .map(|_| asks.ask("1", ScreenAction::Read).unwrap())
        .collect();
    assert!(matches!(
        asks.ask("1", ScreenAction::Read),
        Err(NotAsked::Busy)
    ));
    drop(waiting);
    assert!(matches!(asks.ask("1", ScreenAction::Read), Ok(_)));
}
