use super::*;

fn retention_on() -> Retention {
    Retention {
        stores_saves: true,
        retained: true,
        frozen: false,
    }
}

fn row(title: &str) -> RowState {
    RowState {
        title: title.to_owned(),
        ended: false,
        saved_memory: true,
    }
}

fn file(generation: u64, title: &str) -> FileState {
    FileState {
        generation,
        title: title.to_owned(),
    }
}

fn person_close(generation: u64) -> ResumePending {
    ResumePending::Forget {
        generation,
        cause: ResumeCause::Person,
        initiator: "org:ana".to_owned(),
    }
}

fn running_saved() -> RecordState {
    RecordState {
        row: Some(row("old")),
        file: Some(file(1, "old")),
        pending: None,
        retention: retention_on(),
    }
}

fn running_live() -> RecordState {
    RecordState {
        row: Some(RowState {
            title: "old".to_owned(),
            ended: false,
            saved_memory: false,
        }),
        file: None,
        pending: None,
        retention: retention_on(),
    }
}

fn with_pending(mut state: RecordState, pending: ResumePending) -> RecordState {
    state.pending = Some(pending);
    state
}

struct Golden {
    name: &'static str,
    state: RecordState,
    event: RecordEvent,
    closing: bool,
    title: Option<&'static str>,
    file: Option<Option<(&'static str, u64)>>,
    pending_kind: Option<PendingKind>,
    ask: Option<AskKind>,
    person_audit: bool,
    retry_close: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PendingKind {
    None,
    Person,
    Title,
    Save,
    OtherForget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AskKind {
    Close,
    Rename,
}

fn goldens() -> Vec<Golden> {
    vec![
        Golden {
            name: "open sets the live title and no file",
            state: RecordState {
                row: None,
                file: None,
                pending: None,
                retention: retention_on(),
            },
            event: RecordEvent::Open { title: "sh".into() },
            closing: false,
            title: Some("sh"),
            file: Some(None),
            pending_kind: Some(PendingKind::None),
            ask: None,
            person_audit: false,
            retry_close: false,
        },
        Golden {
            name: "a saved rename commits before the helper is asked",
            state: running_saved(),
            event: RecordEvent::RenameRequest {
                title: "logs".into(),
                initiator: "org:ana".into(),
            },
            closing: false,
            title: Some("logs"),
            file: Some(Some(("logs", 1))),
            pending_kind: Some(PendingKind::Title),
            ask: Some(AskKind::Rename),
            person_audit: false,
            retry_close: false,
        },
        Golden {
            name: "an accepted live rename shows the title",
            state: running_live(),
            event: RecordEvent::RenameAccepted {
                title: "logs".into(),
                initiator: "org:ana".into(),
            },
            closing: false,
            title: Some("logs"),
            file: Some(None),
            pending_kind: Some(PendingKind::None),
            ask: None,
            person_audit: false,
            retry_close: false,
        },
        Golden {
            name: "a live rename asks without showing the title",
            state: running_live(),
            event: RecordEvent::RenameRequest {
                title: "logs".into(),
                initiator: "org:ana".into(),
            },
            closing: false,
            title: Some("old"),
            file: Some(None),
            pending_kind: Some(PendingKind::None),
            ask: Some(AskKind::Rename),
            person_audit: false,
            retry_close: false,
        },
        Golden {
            name: "a rename during a close is refused",
            state: with_pending(running_saved(), person_close(1)),
            event: RecordEvent::RenameRequest {
                title: "logs".into(),
                initiator: "org:ana".into(),
            },
            closing: true,
            title: None,
            file: None,
            pending_kind: None,
            ask: None,
            person_audit: false,
            retry_close: false,
        },
        Golden {
            name: "a close writes the person before the kill",
            state: running_saved(),
            event: RecordEvent::CloseRequest {
                initiator: "org:ana".into(),
            },
            closing: false,
            title: Some("old"),
            file: Some(Some(("old", 1))),
            pending_kind: Some(PendingKind::Person),
            ask: Some(AskKind::Close),
            person_audit: false,
            retry_close: false,
        },
        Golden {
            name: "an unknown close leaves the person",
            state: with_pending(running_saved(), person_close(1)),
            event: RecordEvent::CloseAck {
                outcome: Ack::Unknown,
                initiator: "org:ana".into(),
            },
            closing: false,
            title: Some("old"),
            file: Some(Some(("old", 1))),
            pending_kind: Some(PendingKind::Person),
            ask: None,
            person_audit: false,
            retry_close: false,
        },
        Golden {
            name: "a refused close clears the intent and leaves the file",
            state: with_pending(running_saved(), person_close(1)),
            event: RecordEvent::CloseAck {
                outcome: Ack::Refused,
                initiator: "org:ana".into(),
            },
            closing: false,
            title: Some("old"),
            file: Some(Some(("old", 1))),
            pending_kind: Some(PendingKind::None),
            ask: None,
            person_audit: false,
            retry_close: false,
        },
        Golden {
            name: "an exit keeps the person on the audit",
            state: with_pending(running_saved(), person_close(1)),
            event: RecordEvent::Exited,
            closing: false,
            title: Some("old"),
            file: Some(None),
            pending_kind: Some(PendingKind::None),
            ask: None,
            person_audit: true,
            retry_close: false,
        },
        Golden {
            name: "a resume clear drops the file and keeps the close",
            state: with_pending(running_saved(), person_close(1)),
            event: RecordEvent::ResumeClear,
            closing: false,
            title: Some("old"),
            file: Some(None),
            pending_kind: Some(PendingKind::Person),
            ask: None,
            person_audit: false,
            retry_close: false,
        },
        Golden {
            name: "a running inventory retries a close",
            state: with_pending(running_live(), person_close(0)),
            event: RecordEvent::Reconcile,
            closing: false,
            title: Some("old"),
            file: Some(None),
            pending_kind: Some(PendingKind::Person),
            ask: None,
            person_audit: false,
            retry_close: true,
        },
        Golden {
            name: "resume off removes the file and retains a pending close",
            state: with_pending(running_saved(), person_close(1)),
            event: RecordEvent::ResumeOff {
                initiator: "org:ana".into(),
                cause: ResumeCause::Person,
            },
            closing: false,
            title: Some("old"),
            file: Some(None),
            pending_kind: Some(PendingKind::Person),
            ask: None,
            person_audit: true,
            retry_close: false,
        },
        Golden {
            name: "a late save after exit cannot recreate the record",
            state: RecordState {
                row: Some(RowState {
                    ended: true,
                    ..row("old")
                }),
                file: None,
                pending: None,
                retention: retention_on(),
            },
            event: RecordEvent::SaveReport,
            closing: false,
            title: Some("old"),
            file: Some(None),
            pending_kind: Some(PendingKind::None),
            ask: None,
            person_audit: false,
            retry_close: false,
        },
        Golden {
            name: "a save while resume is off writes nothing",
            state: RecordState {
                row: Some(row("old")),
                file: None,
                pending: None,
                retention: Retention::off(),
            },
            event: RecordEvent::SaveReport,
            closing: false,
            title: Some("old"),
            file: Some(None),
            pending_kind: Some(PendingKind::None),
            ask: None,
            person_audit: false,
            retry_close: false,
        },
        Golden {
            name: "reconnect does not relaunch a person's close",
            state: with_pending(running_saved(), person_close(1)),
            event: RecordEvent::Reconnect { bring_back: true },
            closing: false,
            title: Some("old"),
            file: Some(Some(("old", 1))),
            pending_kind: Some(PendingKind::Person),
            ask: None,
            person_audit: false,
            retry_close: false,
        },
    ]
}

#[test]
fn rename_replies_preserve_a_newer_intent_and_settle_the_matching_current_title() {
    let state = RecordState {
        row: Some(row("build")),
        file: Some(file(3, "build")),
        pending: Some(ResumePending::Title { generation: 3 }),
        retention: retention_on(),
    };
    for event in [
        RecordEvent::RenameAccepted {
            title: "logs".into(),
            initiator: "org:ana".into(),
        },
        RecordEvent::TitleReconciled {
            title: "logs".into(),
        },
    ] {
        assert_eq!(step(&state, &event), same(&state));
    }
    for event in [
        RecordEvent::RenameAccepted {
            title: "build".into(),
            initiator: "org:ana".into(),
        },
        RecordEvent::TitleReconciled {
            title: "build".into(),
        },
    ] {
        let Step::Next {
            state: settled,
            effects,
        } = step(&state, &event)
        else {
            panic!("expected title settlement");
        };
        assert_eq!(settled.file, state.file);
        assert_eq!(settled.row, state.row);
        assert!(settled.pending.is_none());
        assert_eq!(effects, vec![Effect::Pending(None)]);
    }
    let closing = with_pending(state, person_close(3));
    assert_eq!(
        step(
            &closing,
            &RecordEvent::RenameAccepted {
                title: "logs".into(),
                initiator: "org:ana".into(),
            }
        ),
        same(&closing)
    );
}

#[test]
fn every_golden_row_matches_the_table() {
    for row in goldens() {
        let got = step(&row.state, &row.event);
        if row.closing {
            assert!(matches!(got, Step::Closing), "{}", row.name);
            continue;
        }
        let Step::Next { state, effects } = got else {
            panic!("{} closed", row.name);
        };
        if let Some(title) = row.title {
            assert_eq!(
                state.row.as_ref().map(|row| row.title.as_str()),
                Some(title),
                "{}",
                row.name
            );
        }
        if let Some(file) = row.file {
            match file {
                None => assert!(state.file.is_none(), "{}", row.name),
                Some((title, generation)) => {
                    let held = state.file.as_ref().expect(row.name);
                    assert_eq!(held.title, title, "{}", row.name);
                    assert_eq!(held.generation, generation, "{}", row.name);
                }
            }
        }
        if let Some(kind) = row.pending_kind {
            assert_eq!(pending_kind(&state.pending), kind, "{}", row.name);
        }
        assert_eq!(ask_kind(&effects), row.ask, "{}", row.name);
        assert_eq!(
            effects.iter().any(|effect| matches!(
                effect,
                Effect::Audit {
                    fact: ResumeFact::Forget,
                    cause: ResumeCause::Person,
                    initiator,
                    ..
                } if initiator == "org:ana"
            )),
            row.person_audit,
            "{}",
            row.name
        );
        assert_eq!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::RetryClose)),
            row.retry_close,
            "{}",
            row.name
        );
    }
}

fn pending_kind(pending: &Option<ResumePending>) -> PendingKind {
    match pending {
        None => PendingKind::None,
        Some(ResumePending::Title { .. }) => PendingKind::Title,
        Some(ResumePending::Save { .. }) => PendingKind::Save,
        Some(ResumePending::Forget {
            cause: ResumeCause::Person,
            initiator,
            ..
        }) if initiator == "org:ana" => PendingKind::Person,
        Some(ResumePending::Forget { .. }) => PendingKind::OtherForget,
    }
}

fn ask_kind(effects: &[Effect]) -> Option<AskKind> {
    effects.iter().find_map(|effect| match effect {
        Effect::Ask(Ask::Close) => Some(AskKind::Close),
        Effect::Ask(Ask::Rename { .. }) => Some(AskKind::Rename),
        _ => None,
    })
}

#[test]
fn every_state_and_event_keeps_the_record_lawful() {
    let mut checked = 0usize;
    for state in states() {
        assert!(agrees(&state), "seed {state:?}");
        for event in events() {
            checked += 1;
            match step(&state, &event) {
                Step::Closing => {
                    assert!(
                        matches!(event, RecordEvent::RenameRequest { .. }),
                        "closed on {event:?}"
                    );
                    assert!(matches!(state.pending, Some(ResumePending::Forget { .. })));
                }
                Step::Next {
                    state: next,
                    effects,
                } => {
                    check_step(&state, &event, &next, &effects);
                }
            }
        }
    }
    assert!(checked > 10_000, "checked {checked}");
}

#[test]
fn random_sequences_hold_the_invariants() {
    let mut rng = 0x51e7_u64;
    for _ in 0..300 {
        let mut state = match rng_next(&mut rng) % 3 {
            0 => running_saved(),
            1 => running_live(),
            _ => with_pending(running_saved(), person_close(1)),
        };
        for _ in 0..40 {
            let event = events()[(rng_next(&mut rng) as usize) % events().len()].clone();
            match step(&state, &event) {
                Step::Closing => {
                    assert!(matches!(state.pending, Some(ResumePending::Forget { .. })));
                }
                Step::Next {
                    state: next,
                    effects,
                } => {
                    check_step(&state, &event, &next, &effects);
                    state = next;
                }
            }
        }
    }
}

fn rng_next(rng: &mut u64) -> u64 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 7;
    *rng ^= *rng << 17;
    *rng
}

fn check_step(before: &RecordState, event: &RecordEvent, after: &RecordState, effects: &[Effect]) {
    if agrees(before) {
        assert!(agrees(after), "{event:?}\n{before:?}\n{after:?}");
    }
    close_survives(before, event, after, effects);
    title_follows_evidence(before, event, after, effects);
    nothing_returns_while_off(before, event, after, effects);
}

fn close_survives(
    before: &RecordState,
    event: &RecordEvent,
    after: &RecordState,
    effects: &[Effect],
) {
    let Some(ResumePending::Forget {
        cause: ResumeCause::Person,
        initiator,
        ..
    }) = &before.pending
    else {
        return;
    };
    if is_person_close(&after.pending) {
        let ResumePending::Forget {
            initiator: next,
            cause: ResumeCause::Person,
            ..
        } = after.pending.clone().unwrap()
        else {
            panic!("close changed shape");
        };
        assert_eq!(&next, initiator);
        return;
    }
    assert!(
        discharges_close(event, before),
        "lost {initiator} on {event:?}"
    );
    if termination(event) {
        assert!(
            effects.iter().any(|effect| matches!(
                effect,
                Effect::Audit {
                    cause: ResumeCause::Person,
                    initiator: audited,
                    ..
                } if audited == initiator
            )),
            "exit dropped {initiator}"
        );
    }
}

fn discharges_close(event: &RecordEvent, before: &RecordState) -> bool {
    match event {
        RecordEvent::Exited
        | RecordEvent::ThreadEnded
        | RecordEvent::InventoryExited
        | RecordEvent::InventoryDropped
        | RecordEvent::CloseAck {
            outcome: Ack::Ok, ..
        } => true,
        RecordEvent::CloseAck {
            outcome: Ack::Refused,
            initiator,
        } => match &before.pending {
            Some(ResumePending::Forget {
                initiator: held, ..
            }) => held == initiator,
            _ => false,
        },
        RecordEvent::Reconcile => before.row.as_ref().is_none_or(|row| row.ended),
        _ => false,
    }
}

fn termination(event: &RecordEvent) -> bool {
    matches!(
        event,
        RecordEvent::Exited
            | RecordEvent::ThreadEnded
            | RecordEvent::InventoryExited
            | RecordEvent::InventoryDropped
            | RecordEvent::CloseAck {
                outcome: Ack::Ok,
                ..
            }
    )
}

fn title_follows_evidence(
    before: &RecordState,
    event: &RecordEvent,
    after: &RecordState,
    effects: &[Effect],
) {
    let previous = before.row.as_ref().map(|row| row.title.as_str());
    let shown = after.row.as_ref().map(|row| row.title.as_str());
    if previous == shown || after.row.is_none() {
        return;
    }
    if before.file.is_none() {
        assert!(
            matches!(
                event,
                RecordEvent::RenameAccepted { .. }
                    | RecordEvent::InventoryRunning { .. }
                    | RecordEvent::Open { .. }
            ),
            "unsaved title changed on {event:?}"
        );
        return;
    }
    match event {
        RecordEvent::RenameRequest { .. } => {
            assert!(effects
                .iter()
                .any(|effect| matches!(effect, Effect::WriteTitle(_) | Effect::ShowTitle(_))));
        }
        RecordEvent::RenameAccepted { .. }
        | RecordEvent::InventoryRunning { .. }
        | RecordEvent::Open { .. } => {}
        other => panic!("title changed on {other:?}"),
    }
}

fn nothing_returns_while_off(
    before: &RecordState,
    event: &RecordEvent,
    after: &RecordState,
    effects: &[Effect],
) {
    if before.retention.retained || before.retention.stores_saves {
        return;
    }
    if matches!(event, RecordEvent::ResumeOn) {
        return;
    }
    if before.file.is_none() {
        assert!(after.file.is_none(), "file returned on {event:?}");
    }
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::SaveFile { .. } | Effect::WriteTitle(_))),
        "save while off on {event:?}"
    );
}

fn is_person_close(pending: &Option<ResumePending>) -> bool {
    matches!(
        pending,
        Some(ResumePending::Forget {
            cause: ResumeCause::Person,
            ..
        })
    )
}

fn states() -> Vec<RecordState> {
    let titles = ["old", "new"];
    let generations = [0_u64, 1];
    let mut rows = vec![None];
    for title in titles {
        for ended in [false, true] {
            for saved_memory in [false, true] {
                rows.push(Some(RowState {
                    title: title.to_owned(),
                    ended,
                    saved_memory,
                }));
            }
        }
    }
    let mut files = vec![None];
    for generation in generations {
        for title in titles {
            files.push(Some(file(generation, title)));
        }
    }
    let mut pendings = vec![None];
    for generation in generations {
        pendings.push(Some(ResumePending::Save { generation }));
        pendings.push(Some(ResumePending::Title { generation }));
        pendings.push(Some(person_close(generation)));
        pendings.push(Some(ResumePending::Forget {
            generation,
            cause: ResumeCause::Helper,
            initiator: "gateway".into(),
        }));
    }
    let retentions = [
        retention_on(),
        Retention::off(),
        Retention {
            stores_saves: true,
            retained: true,
            frozen: true,
        },
        Retention {
            stores_saves: false,
            retained: true,
            frozen: false,
        },
    ];
    let mut states = Vec::new();
    for row in &rows {
        for file in &files {
            for pending in &pendings {
                for retention in retentions {
                    let state = RecordState {
                        row: row.clone(),
                        file: file.clone(),
                        pending: pending.clone(),
                        retention,
                    };
                    if agrees(&state) {
                        states.push(state);
                    }
                }
            }
        }
    }
    states
}

fn events() -> Vec<RecordEvent> {
    let mut events = vec![
        RecordEvent::InventoryExited,
        RecordEvent::InventoryDropped,
        RecordEvent::Exited,
        RecordEvent::ThreadEnded,
        RecordEvent::ResumeClear,
        RecordEvent::SaveReport,
        RecordEvent::ResumeOn,
        RecordEvent::RestoreFailed,
        RecordEvent::Reconcile,
        RecordEvent::CloseRequest {
            initiator: "org:ana".into(),
        },
        RecordEvent::ResumeOff {
            initiator: "org:ana".into(),
            cause: ResumeCause::Person,
        },
        RecordEvent::ForgetSaved {
            initiator: "org:ana".into(),
        },
    ];
    for title in ["old", "new"] {
        events.push(RecordEvent::Open {
            title: title.into(),
        });
        events.push(RecordEvent::Adopt {
            helper_title: title.into(),
        });
        events.push(RecordEvent::InventoryRunning {
            helper_title: title.into(),
        });
        events.push(RecordEvent::RenameRequest {
            title: title.into(),
            initiator: "org:ana".into(),
        });
    }
    for title in ["old", "new"] {
        events.push(RecordEvent::RenameAccepted {
            title: title.into(),
            initiator: "org:ana".into(),
        });
        events.push(RecordEvent::TitleReconciled {
            title: title.into(),
        });
    }
    for outcome in [Ack::Ok, Ack::Refused, Ack::Unknown] {
        for initiator in ["org:ana", "org:other"] {
            events.push(RecordEvent::CloseAck {
                outcome,
                initiator: initiator.into(),
            });
        }
    }
    for bring_back in [false, true] {
        events.push(RecordEvent::Reconnect { bring_back });
    }
    events
}
