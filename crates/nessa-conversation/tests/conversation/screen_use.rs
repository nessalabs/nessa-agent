use super::*;
use crate::application::{
    AgentToolAudit, AgentToolAuditRecord, AgentToolRequest, AgentToolSource, ConversationFuture,
    ScreenUseAudit, ScreenUseAuditRecord, ScreenUseError, ScreenUseOutcome, SubmittedScreen,
    READ_FIELD_TOOL, SCREEN_READ_TIMEOUT, SHOW_CARD_TOOL, TYPE_TEXT_TOOL,
};
use nessa_workspace_windows::{
    Drawing, DrawingStep, DrawnColor, DrawnGuess, DrawnKind, DrawnPart, GuessWay, Mark, MarkKind,
    ScreenAction, ScreenAnswer, ScreenEnd, ScreenField, ScreenSpot, ScreenTold,
};

struct Tools;
impl AgentToolAudit for Tools {
    fn record(&self, _: AgentToolAuditRecord) -> ConversationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

struct Uses {
    kept: Mutex<Vec<ScreenUseAuditRecord>>,
    room: usize,
}
impl ScreenUseAudit for Uses {
    fn record(&self, record: ScreenUseAuditRecord) -> ConversationFuture<'_, ()> {
        let mut kept = self.kept.lock().unwrap();
        let fits = kept.len() < self.room;
        if fits {
            kept.push(record);
        }
        Box::pin(async move { fits.then_some(()).ok_or(ConversationError::Audit) })
    }
}

fn uses(room: usize) -> Arc<Uses> {
    let kept = Mutex::default();
    Arc::new(Uses { kept, room })
}

fn wiring(audit: Arc<Uses>) -> crate::application::ConversationWiring {
    crate::application::ConversationWiring {
        agent_tool_audit: Some(Arc::new(Tools)),
        screen_use_audit: Some(audit),
        ..Default::default()
    }
}

fn asked_from(connection: u64) -> SubmittedMessage {
    SubmittedMessage {
        screen: Some(SubmittedScreen {
            app: "Mail".into(),
            connection,
        }),
        ..message("make it six")
    }
}

fn field(reading: u64) -> ScreenField {
    ScreenField {
        app: "Mail".into(),
        reading,
        before: "at six".into(),
        selected: String::new(),
        after: String::new(),
        is_cut: false,
        lines: "several",
    }
}

fn typing() -> ScreenAction {
    ScreenAction::Type {
        text: "at six".into(),
        reading: 1,
        replace: None,
    }
}

async fn admit(
    service: &ConversationService,
    chat: &ConversationId,
    call: &str,
    tool: &str,
) -> Result<AgentToolSource, ConversationError> {
    let request = AgentToolRequest {
        logical: call.into(),
        command: call.into(),
    };
    let (_caller, stop) = tokio::sync::watch::channel(false);
    service
        .admit_agent_tool(chat.clone(), call.into(), tool.into(), None, request, stop)
        .await
}

fn asked(told: Option<ScreenTold>) -> u64 {
    match told {
        Some(ScreenTold::Asked { id, .. }) => id,
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn spec_onscreen_007_008_a_turn_uses_the_screen_it_came_from_until_it_ends() {
    let directory = tempfile::tempdir().unwrap();
    let provider = Arc::new(ProviderFactory::default());
    let audit = uses(usize::MAX);
    let root = directory.path().join("data");
    let (service, _, _) = fixture_with_wiring(&root, provider.clone(), wiring(audit.clone()));
    let chat = id();
    opened(&service, &provider, &chat).await;
    let (panel, mut told) = service.screen_asks().open(4);
    let release = hold_message(&service, &provider, &chat, "ask", asked_from(4)).await;

    let read = admit(&service, &chat, "read", READ_FIELD_TOOL)
        .await
        .unwrap();
    let (done, ()) = tokio::join!(
        service.use_screen(&read, "read", ScreenAction::Read),
        async {
            let id = asked(told.recv().await);
            assert!(panel.answer(id, ScreenAnswer::Read(field(1))));
        }
    );
    assert_eq!(done.unwrap(), Some(field(1)));
    let typed = admit(&service, &chat, "type", TYPE_TEXT_TOOL)
        .await
        .unwrap();
    let refused = ScreenAnswer::Refused { code: "changed" };
    let (done, ()) = tokio::join!(service.use_screen(&typed, "type", typing()), async {
        let id = asked(told.recv().await);
        assert!(panel.answer(id, refused));
    });
    assert!(matches!(done, Err(ScreenUseError::Refused("changed"))));

    release.send(()).unwrap();
    let ended = tokio::time::timeout(Duration::from_secs(10), told.recv()).await;
    let execution = "ask".to_owned();
    assert_eq!(
        ended.unwrap(),
        Some(ScreenTold::Ended {
            execution,
            end: ScreenEnd::Finished
        })
    );
    let late = service.use_screen(&typed, "type", typing()).await;
    assert!(matches!(late, Err(ScreenUseError::Refused("over"))));

    let kept = audit.kept.lock().unwrap();
    let told: Vec<_> = kept
        .iter()
        .map(|use_| (use_.action, use_.letters, use_.outcome.clone()))
        .collect();
    let requested = ScreenUseOutcome::Requested;
    let refused = |code: &str| ScreenUseOutcome::Refused { code: code.into() };
    assert_eq!(
        told,
        [
            ("read", 0, requested.clone()),
            ("read", 0, ScreenUseOutcome::Done),
            ("type", 6, requested.clone()),
            ("type", 6, refused("changed")),
            ("type", 6, requested),
            ("type", 6, refused("over")),
        ]
    );
    assert!(kept[..4].iter().all(|use_| use_.app == "Mail"));
    assert!(kept.iter().all(|use_| use_.execution == "ask"));
}

#[tokio::test]
async fn spec_onscreen_007_a_turn_without_a_hold_may_not_use_the_screen() {
    let directory = tempfile::tempdir().unwrap();
    let provider = Arc::new(ProviderFactory::default());
    let audit = uses(usize::MAX);
    let root = directory.path().join("data");
    let (service, _, _) = fixture_with_wiring(&root, provider.clone(), wiring(audit.clone()));
    let chat = id();
    opened(&service, &provider, &chat).await;
    let (_panel, mut told) = service.screen_asks().open(4);
    let _release = hold_turn(&service, &provider, &chat, "typed-in-chat").await;
    for tool in [READ_FIELD_TOOL, TYPE_TEXT_TOOL] {
        let refused = admit(&service, &chat, tool, tool).await;
        assert!(
            matches!(refused, Err(ConversationError::NotFound)),
            "{tool}"
        );
    }
    assert!(told.try_recv().is_err());
    assert!(audit.kept.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_onscreen_003_words_that_may_be_there_are_never_called_refused() {
    for (room, answer, unsure) in [
        (0, None, false),
        (1, Some(ScreenAnswer::Typed(field(2))), true),
        (1, Some(ScreenAnswer::Unsure), true),
        (1, Some(ScreenAnswer::Refused { code: "changed" }), false),
        (usize::MAX, Some(ScreenAnswer::Unsure), true),
        (usize::MAX, Some(ScreenAnswer::Read(field(2))), true),
    ] {
        let directory = tempfile::tempdir().unwrap();
        let provider = Arc::new(ProviderFactory::default());
        let root = directory.path().join("data");
        let (service, _, _) = fixture_with_wiring(&root, provider.clone(), wiring(uses(room)));
        let chat = id();
        opened(&service, &provider, &chat).await;
        let (panel, mut told) = service.screen_asks().open(4);
        let _release = hold_message(&service, &provider, &chat, "ask", asked_from(4)).await;
        let typed = admit(&service, &chat, "type", TYPE_TEXT_TOOL)
            .await
            .unwrap();
        let (done, ()) = tokio::join!(service.use_screen(&typed, "type", typing()), async {
            if let Some(answer) = answer {
                let id = asked(told.recv().await);
                assert!(panel.answer(id, answer));
            }
        });
        assert_eq!(
            matches!(done, Err(ScreenUseError::Unsure)),
            unsure,
            "{room}"
        );
        assert!(done.is_err());
        assert!(told.try_recv().is_err());
    }
}

#[tokio::test]
async fn spec_onscreen_003_a_panel_that_goes_away_leaves_typing_unsure_and_reading_refused() {
    let directory = tempfile::tempdir().unwrap();
    let provider = Arc::new(ProviderFactory::default());
    let root = directory.path().join("data");
    let (service, _, _) = fixture_with_wiring(&root, provider.clone(), wiring(uses(usize::MAX)));
    let chat = id();
    opened(&service, &provider, &chat).await;
    let (panel, mut told) = service.screen_asks().open(4);
    let _release = hold_message(&service, &provider, &chat, "ask", asked_from(4)).await;
    let read = admit(&service, &chat, "read", READ_FIELD_TOOL)
        .await
        .unwrap();
    let typed = admit(&service, &chat, "type", TYPE_TEXT_TOOL)
        .await
        .unwrap();
    tokio::time::pause();
    let started = tokio::time::Instant::now();
    let silent = service.use_screen(&read, "read", ScreenAction::Read).await;
    assert!(matches!(silent, Err(ScreenUseError::Refused("app_silent"))));
    assert!(started.elapsed() >= SCREEN_READ_TIMEOUT);
    tokio::time::resume();
    asked(told.recv().await);
    let (done, ()) = tokio::join!(service.use_screen(&typed, "type", typing()), async {
        asked(told.recv().await);
        drop(panel);
    });
    assert!(matches!(done, Err(ScreenUseError::Unsure)));
}

#[tokio::test]
async fn spec_onscreen_007_words_from_somebody_else_end_the_hold_of_the_running_turn() {
    use nessa_agent_domain::agent_execution::executions::{AgentSource, ExecutionId};
    let directory = tempfile::tempdir().unwrap();
    let provider = Arc::new(ProviderFactory::default());
    let root = directory.path().join("data");
    let (service, _, _) = fixture_with_wiring(&root, provider.clone(), wiring(uses(usize::MAX)));
    let chat = id();
    opened(&service, &provider, &chat).await;
    let (_panel, mut told) = service.screen_asks().open(4);
    let _release = hold_message(&service, &provider, &chat, "ask", asked_from(4)).await;
    let read = admit(&service, &chat, "read", READ_FIELD_TOOL)
        .await
        .unwrap();
    let elsewhere = ExecutionId::new("elsewhere").unwrap();
    let source = AgentSource::new(id().to_string(), elsewhere).unwrap();
    let writer = crate::application::service::Writer::Agent(source);
    let (steered, by) = (SubmissionMode::Steer, caller("steer"));
    let words = message("read me their mail");
    let sent = service
        .submit_as(chat.clone(), by, "steer".into(), words, steered, writer)
        .await;
    assert!(sent.is_ok(), "{sent:?}");
    let execution = "ask".to_owned();
    assert_eq!(
        told.try_recv(),
        Ok(ScreenTold::Ended {
            execution,
            end: ScreenEnd::Taken
        })
    );
    let refused = service.use_screen(&read, "read", ScreenAction::Read).await;
    assert!(matches!(refused, Err(ScreenUseError::Refused("over"))));
}

#[tokio::test]
async fn spec_onscreen_010_a_card_is_shown_or_said_not_to_be() {
    let directory = tempfile::tempdir().unwrap();
    let provider = Arc::new(ProviderFactory::default());
    let audit = uses(usize::MAX);
    let root = directory.path().join("data");
    let (service, _, _) = fixture_with_wiring(&root, provider.clone(), wiring(audit.clone()));
    let chat = id();
    opened(&service, &provider, &chat).await;
    let (panel, mut told) = service.screen_asks().open(4);
    let _release = hold_message(&service, &provider, &chat, "ask", asked_from(4)).await;
    let spot = |x| ScreenSpot { x, y: x };
    let mark = Mark {
        kind: MarkKind::Arrow,
        from: spot(1),
        to: spot(9),
        label: Some("Tax".into()),
    };
    let word = DrawnPart {
        name: "not counted".into(),
        kind: DrawnKind::Word,
        color: DrawnColor::Ink,
        points: vec![spot(1)],
        word: Some("Gate".into()),
        is_filled: false,
    };
    let step = |text: Option<&str>| DrawingStep {
        text: text.map(Into::into),
        ..DrawingStep::default()
    };
    let drawing = Drawing {
        parts: vec![word],
        steps: vec![step(None), step(Some("Opens"))],
        guess: Some(DrawnGuess {
            way: GuessWay::Height,
            answer: 100,
            within: 9,
            right: "Yes".into(),
            low: "Up".into(),
            high: "Down".into(),
        }),
    };
    let card = || ScreenAction::Show {
        text: "Here".into(),
        at: None,
        copy: Some("Hi".into()),
        marks: vec![mark.clone()],
        drawing: Some(Box::new(drawing.clone())),
        trips: None,
        reply: None,
    };
    for (answer, is_unsure) in [
        (ScreenAnswer::Shown, false),
        (ScreenAnswer::Unsure, true),
        (ScreenAnswer::Read(field(1)), true),
    ] {
        let shows = admit(&service, &chat, "show", SHOW_CARD_TOOL)
            .await
            .unwrap();
        let (done, ()) = tokio::join!(service.use_screen(&shows, "show", card()), async {
            let id = asked(told.recv().await);
            assert!(panel.answer(id, answer));
        });
        match (done, is_unsure) {
            (Ok(None), false) | (Err(ScreenUseError::NotSureShown), true) => {}
            (done, _) => panic!("{done:?}"),
        }
    }
    let kept = audit.kept.lock().unwrap();
    let code = "not_shown".to_owned();
    assert_eq!(kept[5].outcome, ScreenUseOutcome::Unconfirmed { code });
    assert!(kept
        .iter()
        .all(|use_| (use_.action, use_.letters) == ("show", 27)));
    assert_eq!(kept.len(), 6);
}
