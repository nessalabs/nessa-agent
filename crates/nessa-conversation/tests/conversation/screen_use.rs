use super::*;
use crate::application::{
    AgentToolAudit, AgentToolAuditRecord, AgentToolRequest, AgentToolSource, ConversationFuture,
    ScreenReach, ScreenUseAudit, ScreenUseAuditRecord, ScreenUseError, ScreenUseOutcome,
    ScreenUsed, SubmittedScreen, CLICK_TOOL, LOOK_TOOL, READ_FIELD_TOOL, SCREEN_CLICK_TIMEOUT,
    SCREEN_OFFERED_POINT, SCREEN_READ_TIMEOUT, SHOW_CARD_TOOL, TYPE_TEXT_TOOL,
};
use nessa_workspace_windows::{
    Click, ClickBy, ClickFound, ClickKind, Drawing, DrawingStep, DrawnColor, DrawnGuess, DrawnKind,
    DrawnPart, GuessWay, Mark, MarkKind, ScreenAction, ScreenAnswer, ScreenArea, ScreenEnd,
    ScreenField, ScreenPicture, ScreenSpot, ScreenTold,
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
            reach: ScreenReach::All,
            shown: None,
            missed: Vec::new(),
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
    assert_eq!(done.unwrap(), ScreenUsed::Field(field(1)));
    let typed = admit(&service, &chat, "type", TYPE_TEXT_TOOL)
        .await
        .unwrap();
    let refused = ScreenAnswer::Refused {
        code: "changed",
        found: None,
    };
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
        (1, Some(ScreenAnswer::Unsure { found: None }), true),
        (
            1,
            Some(ScreenAnswer::Refused {
                code: "changed",
                found: None,
            }),
            false,
        ),
        (usize::MAX, Some(ScreenAnswer::Unsure { found: None }), true),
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
        (ScreenAnswer::Unsure { found: None }, true),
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
            (Ok(ScreenUsed::Shown), false) | (Err(ScreenUseError::NotSureShown), true) => {}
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

fn clicking() -> ScreenAction {
    let spot = ScreenSpot { x: 1, y: 2 };
    let reason = "You asked me to send it.".into();
    ScreenAction::Click(Click::new(spot, "Send".into(), reason, ClickKind::Asked).unwrap())
}

fn found(by: Option<ClickBy>) -> ClickFound {
    ClickFound {
        name: "Send now".into(),
        kind: ClickKind::Changes,
        by,
    }
}

#[tokio::test]
async fn spec_onscreen_030_the_record_of_a_click_keeps_its_reason_and_what_was_found() {
    let directory = tempfile::tempdir().unwrap();
    let provider = Arc::new(ProviderFactory::default());
    let audit = uses(usize::MAX);
    let root = directory.path().join("data");
    let (service, _, _) = fixture_with_wiring(&root, provider.clone(), wiring(audit.clone()));
    let chat = id();
    opened(&service, &provider, &chat).await;
    let (panel, mut told) = service.screen_asks().open(4);
    let _release = hold_message(&service, &provider, &chat, "ask", asked_from(4)).await;
    let yes = found(Some(ClickBy::Person));
    let no = found(None);
    let answers = [
        (ScreenAnswer::Clicked(yes.clone()), Some(yes.clone())),
        (
            ScreenAnswer::Refused {
                code: "stopped",
                found: Some(no.clone()),
            },
            Some(no),
        ),
        (
            ScreenAnswer::Unsure {
                found: Some(yes.clone()),
            },
            Some(yes),
        ),
        (ScreenAnswer::Shown, None),
    ];
    let mut done = Vec::new();
    for (answer, _) in &answers {
        let click = admit(&service, &chat, "click", CLICK_TOOL).await.unwrap();
        let (used, ()) = tokio::join!(service.use_screen(&click, "click", clicking()), async {
            let id = asked(told.recv().await);
            assert!(panel.answer(id, answer.clone()));
        });
        done.push(used);
    }
    assert!(matches!(&done[0], Ok(ScreenUsed::Clicked(by)) if by.by == Some(ClickBy::Person)));
    let stopped = matches!(&done[1], Err(ScreenUseError::NotClicked { code: "stopped", found }) if found.name == "Send now");
    assert!(stopped);
    assert!(matches!(&done[2], Err(ScreenUseError::NotSureClicked)));
    assert!(matches!(&done[3], Err(ScreenUseError::NotSureClicked)));
    let kept = audit.kept.lock().unwrap();
    for (at, (_, found)) in answers.iter().enumerate() {
        let [requested, ended] = &kept[2 * at..2 * at + 2] else {
            panic!("two records each");
        };
        assert_eq!(requested.click.as_ref().unwrap().found, None);
        let click = ended.click.as_ref().unwrap();
        assert_eq!(&click.found, found);
        assert_eq!((&*click.name, click.kind), ("Send", ClickKind::Asked));
        assert_eq!(click.reason, "You asked me to send it.");
        assert_eq!((ended.action, ended.letters), ("click", 24));
    }
}

#[tokio::test]
async fn spec_onscreen_030_a_click_may_wait_for_the_person_and_is_then_unsure() {
    let directory = tempfile::tempdir().unwrap();
    let provider = Arc::new(ProviderFactory::default());
    let root = directory.path().join("data");
    let (service, _, _) = fixture_with_wiring(&root, provider.clone(), wiring(uses(usize::MAX)));
    let chat = id();
    opened(&service, &provider, &chat).await;
    let (_panel, _told) = service.screen_asks().open(4);
    let _release = hold_message(&service, &provider, &chat, "ask", asked_from(4)).await;
    let click = admit(&service, &chat, "click", CLICK_TOOL).await.unwrap();
    tokio::time::pause();
    let started = tokio::time::Instant::now();
    let silent = service.use_screen(&click, "click", clicking()).await;
    assert!(matches!(silent, Err(ScreenUseError::NotSureClicked)));
    assert!(started.elapsed() >= SCREEN_CLICK_TIMEOUT);
}

fn from_the_panel() -> SubmittedMessage {
    let mut message = asked_from(4);
    message.screen.as_mut().unwrap().reach = ScreenReach::Point;
    message
}

#[tokio::test]
async fn spec_onscreen_032_034_a_message_from_the_panel_looks_and_shows_but_neither_types_nor_clicks(
) {
    let directory = tempfile::tempdir().unwrap();
    let provider = Arc::new(ProviderFactory::default());
    let audit = uses(usize::MAX);
    let root = directory.path().join("data");
    let (service, _, _) = fixture_with_wiring(&root, provider.clone(), wiring(audit.clone()));
    let chat = id();
    opened(&service, &provider, &chat).await;
    let (_panel, mut told) = service.screen_asks().open(4);
    let _release = hold_message(&service, &provider, &chat, "ask", from_the_panel()).await;
    for tool in [READ_FIELD_TOOL, TYPE_TEXT_TOOL, CLICK_TOOL] {
        let refused = admit(&service, &chat, tool, tool).await;
        assert!(
            matches!(refused, Err(ConversationError::NotFound)),
            "{tool}"
        );
    }
    assert!(told.try_recv().is_err());
    assert!(audit.kept.lock().unwrap().is_empty());
    for tool in [LOOK_TOOL, SHOW_CARD_TOOL] {
        assert!(admit(&service, &chat, tool, tool).await.is_ok(), "{tool}");
    }
    let given = provider.messages.lock().unwrap().last().cloned().unwrap();
    assert_eq!(
        given.offer().map(|offer| offer.text()),
        Some(SCREEN_OFFERED_POINT)
    );
}

#[tokio::test]
async fn spec_onscreen_035_a_picture_is_given_to_the_agent_once_and_then_let_go_of() {
    use crate::application::{input_files::tests::Fixture, AttachmentReleaseCause};
    let audit = uses(usize::MAX);
    let fixture = Fixture::new_with_wiring(wiring(audit.clone())).await;
    let (service, chat) = (&fixture.service, &fixture.id);
    let (panel, mut told) = service.screen_asks().open(4);
    let provider = &fixture.provider;
    let _release = hold_message(service, provider, chat, "ask", from_the_panel()).await;
    let bytes = b"a picture".to_vec();
    let kept = fixture.keep(&bytes, "image/jpeg", "screen.jpg");
    let safe = Some(ScreenArea {
        from: ScreenSpot { x: 0, y: 40 },
        to: ScreenSpot { x: 700, y: 930 },
    });
    let picture = |size: u64| ScreenPicture {
        digest: kept.digest().to_string(),
        media_type: "image/jpeg".into(),
        size,
        safe,
    };
    let size = bytes.len() as u64;
    let answers = [
        (picture(size + 1), false, None),
        (picture(size), true, None),
        (picture(size), false, Some(bytes)),
        (picture(size), false, None),
    ];
    let release_fails = &fixture.attachments.release_fails;
    for (answer, is_kept, seen) in answers {
        release_fails.store(is_kept, std::sync::atomic::Ordering::SeqCst);
        let is_handed_on = seen.is_some();
        let look = admit(service, chat, "look", LOOK_TOOL).await.unwrap();
        let (used, ()) = tokio::join!(
            service.use_screen(&look, "look", ScreenAction::Look),
            async {
                let id = asked(told.recv().await);
                let answer = ScreenAnswer::Looked(answer);
                let settled = service.answer_screen(caller("look"), &panel, id, answer);
                assert_eq!(settled.await, is_handed_on);
            }
        );
        match (used, seen) {
            (
                Ok(ScreenUsed::Looked {
                    media_type,
                    bytes,
                    safe: told,
                }),
                Some(seen),
            ) => {
                assert_eq!((media_type.as_str(), bytes), ("image/jpeg", seen));
                assert_eq!(told, safe);
            }
            (Err(ScreenUseError::Refused("not_pictured")), None) => {}
            (used, _) => panic!("{used:?}"),
        }
    }
    assert!(fixture.attachments.files.lock().unwrap().is_empty());
    let releases = fixture.attachments.releases.lock().unwrap();
    assert!(!releases.is_empty());
    let seen = AttachmentReleaseCause::PictureTaken;
    assert!(releases.iter().all(|release| release.cause == seen));
    let outcomes: Vec<_> = audit
        .kept
        .lock()
        .unwrap()
        .iter()
        .map(|each| each.outcome.clone())
        .collect();
    let refused = ScreenUseOutcome::Refused {
        code: "not_pictured".into(),
    };
    let requested = ScreenUseOutcome::Requested;
    assert_eq!(
        outcomes,
        [
            requested.clone(),
            refused.clone(),
            requested.clone(),
            refused.clone(),
            requested.clone(),
            ScreenUseOutcome::Done,
            requested,
            refused
        ]
    );
}

#[tokio::test]
async fn spec_onscreen_035_a_picture_nobody_waits_for_any_more_is_let_go_of_too() {
    use crate::application::{input_files::tests::Fixture, ScreenTurn};
    let fixture = Fixture::new_with_wiring(wiring(uses(usize::MAX))).await;
    let (service, chat) = (&fixture.service, &fixture.id);
    let asks = service.screen_asks();
    let (panel, mut told) = asks.open(4);
    let _release = hold_message(service, &fixture.provider, chat, "ask", from_the_panel()).await;
    let turn = ScreenTurn {
        conversation: chat.clone(),
        execution: "ask".into(),
    };
    let keep = || {
        let kept = fixture.keep(b"a picture", "image/jpeg", "screen.jpg");
        ScreenAnswer::Looked(ScreenPicture {
            digest: kept.digest().to_string(),
            media_type: "image/jpeg".into(),
            size: 9,
            safe: None,
        })
    };
    let is_kept = || !fixture.attachments.files.lock().unwrap().is_empty();
    let answer = |id, answer| service.answer_screen(caller("look"), &panel, id, answer);

    drop(asks.ask(&turn, ScreenAction::Look).unwrap());
    let gave_up = asked(told.recv().await);
    assert!(!answer(gave_up, keep()).await);
    assert!(!is_kept(), "the agent stopped waiting");

    let waiting = asks.ask(&turn, ScreenAction::Look).unwrap();
    let ended = asked(told.recv().await);
    asks.over(&turn);
    assert!(!answer(ended, keep()).await);
    assert!(!is_kept(), "the turn ended during the upload");
    assert!(waiting.await.is_err());

    assert!(!answer(ended, keep()).await);
    assert!(
        is_kept(),
        "a look that was answered, or never asked, names nothing"
    );
}
