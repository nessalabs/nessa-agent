use crate::record::{
    agrees, step, Ack, Effect, FileState, RecordEvent, RecordState, RecordText, ResumeCause,
    ResumeFact, ResumePending, Retention, RowState, Step,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Sym(u8);

impl RecordText for Sym {
    fn from_static(text: &'static str) -> Self {
        let bytes = text.as_bytes();
        if bytes.len() < 2 {
            return Self(0);
        }
        match (bytes.len(), bytes[0], bytes[1]) {
            (7, b'g', b'a') => Self(10),
            (7, b'p', b'r') => Self(11),
            (7, b'p', b'e') => Self(12),
            (9, b'c', b'o') => Self(13),
            (5, b's', b'a') => Self(14),
            (4, b'g', b'o') => Self(15),
            (6, b'a', b'b') => Self(16),
            (4, b'k', b'e') => Self(17),
            (7, b'r', b'e') => Self(18),
            _ => Self(0),
        }
    }
}

fn any_sym() -> Sym {
    let v: u8 = kani::any();
    kani::assume(v < 3);
    Sym(v)
}

fn any_gen() -> u64 {
    let v: u8 = kani::any();
    kani::assume(v < 4);
    v as u64
}

fn any_cause() -> ResumeCause {
    let v: u8 = kani::any();
    kani::assume(v < 3);
    match v {
        0 => ResumeCause::Person,
        1 => ResumeCause::Reconnect,
        _ => ResumeCause::Helper,
    }
}

fn any_ack() -> Ack {
    let v: u8 = kani::any();
    kani::assume(v < 3);
    match v {
        0 => Ack::Ok,
        1 => Ack::Refused,
        _ => Ack::Unknown,
    }
}

fn any_retention() -> Retention {
    Retention {
        stores_saves: kani::any(),
        retained: kani::any(),
        frozen: kani::any(),
    }
}

fn any_row() -> Option<RowState<Sym>> {
    if kani::any() {
        Some(RowState {
            title: any_sym(),
            ended: kani::any(),
            saved_memory: kani::any(),
        })
    } else {
        None
    }
}

fn any_file() -> Option<FileState<Sym>> {
    if kani::any() {
        Some(FileState {
            generation: any_gen(),
            title: any_sym(),
        })
    } else {
        None
    }
}

fn any_pending() -> Option<ResumePending<Sym>> {
    let v: u8 = kani::any();
    kani::assume(v < 4);
    match v {
        0 => None,
        1 => Some(ResumePending::Save {
            generation: any_gen(),
        }),
        2 => Some(ResumePending::Title {
            generation: any_gen(),
        }),
        _ => Some(ResumePending::Forget {
            generation: any_gen(),
            cause: any_cause(),
            initiator: any_sym(),
        }),
    }
}

fn any_valid_state() -> RecordState<Sym> {
    let Ok(state) = RecordState::try_new(any_row(), any_file(), any_pending(), any_retention())
    else {
        kani::assume(false);
        unreachable!()
    };
    state
}

fn any_event() -> RecordEvent<Sym> {
    let v: u8 = kani::any();
    kani::assume(v < 21);
    match v {
        0 => RecordEvent::Open { title: any_sym() },
        1 => RecordEvent::Adopt {
            helper_title: any_sym(),
        },
        2 => RecordEvent::InventoryRunning {
            helper_title: any_sym(),
        },
        3 => RecordEvent::InventoryExited,
        4 => RecordEvent::InventoryDropped,
        5 => RecordEvent::RenameRequest {
            title: any_sym(),
            initiator: any_sym(),
        },
        6 => RecordEvent::RenameAccepted {
            title: any_sym(),
            initiator: any_sym(),
        },
        7 => RecordEvent::TitleReconciled { title: any_sym() },
        8 => RecordEvent::CloseRequest {
            initiator: any_sym(),
        },
        9 => RecordEvent::CloseAck {
            outcome: any_ack(),
            initiator: any_sym(),
        },
        10 => RecordEvent::Exited,
        11 => RecordEvent::ThreadEnded,
        12 => RecordEvent::DeferTermination,
        13 => RecordEvent::ResumeClear,
        14 => RecordEvent::SaveReport,
        15 => RecordEvent::ResumeOff {
            initiator: any_sym(),
            cause: any_cause(),
        },
        16 => RecordEvent::ResumeOn,
        17 => RecordEvent::Reconnect {
            bring_back: kani::any(),
        },
        18 => RecordEvent::RestoreFailed,
        19 => RecordEvent::ForgetSaved {
            initiator: any_sym(),
        },
        _ => RecordEvent::Reconcile,
    }
}

fn is_termination(event: &RecordEvent<Sym>) -> bool {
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

#[kani::proof]
#[kani::unwind(7)]
fn proof_termrec_001_lawful_step_preserves_state_agreement() {
    let state = any_valid_state();
    let event = any_event();
    match step(&state, &event) {
        Step::Closing => {
            kani::cover!(true);
            assert!(matches!(event, RecordEvent::RenameRequest { .. }));
            assert!(matches!(
                state.pending(),
                Some(ResumePending::Forget { .. })
            ));
        }
        Step::Next {
            state: next,
            effects,
        } => {
            kani::cover!(effects.is_empty());
            kani::cover!(!effects.is_empty());
            assert!(agrees(&next));
        }
    }
}

#[kani::proof]
#[kani::unwind(7)]
fn proof_termrec_002_person_close_survives_until_discharged() {
    let initiator = any_sym();
    let Ok(state) = RecordState::try_new(
        any_row(),
        any_file(),
        Some(ResumePending::Forget {
            generation: any_gen(),
            cause: ResumeCause::Person,
            initiator,
        }),
        any_retention(),
    ) else {
        kani::assume(false);
        unreachable!()
    };
    let event = any_event();
    match step(&state, &event) {
        Step::Closing => {
            kani::cover!(true);
            assert!(matches!(event, RecordEvent::RenameRequest { .. }));
        }
        Step::Next {
            state: next,
            effects,
        } => {
            if let Some(ResumePending::Forget {
                cause: ResumeCause::Person,
                initiator: kept,
                ..
            }) = next.pending()
            {
                kani::cover!(true);
                assert_eq!(*kept, initiator);
                return;
            }
            let lawful_discharge = match &event {
                RecordEvent::Exited
                | RecordEvent::ThreadEnded
                | RecordEvent::InventoryExited
                | RecordEvent::InventoryDropped
                | RecordEvent::CloseAck {
                    outcome: Ack::Ok, ..
                } => true,
                RecordEvent::CloseAck {
                    outcome: Ack::Refused,
                    initiator: ack_init,
                } => *ack_init == initiator,
                RecordEvent::Reconcile => state.row().is_none_or(|row| row.ended),
                _ => false,
            };
            assert!(lawful_discharge);
            if is_termination(&event) {
                kani::cover!(true);
                assert!(effects.iter().any(|effect| matches!(
                    effect,
                    Effect::Audit {
                        cause: ResumeCause::Person,
                        initiator: audited,
                        ..
                    } if *audited == initiator
                )));
            } else {
                kani::cover!(true);
            }
        }
    }
}

#[kani::proof]
#[kani::unwind(7)]
fn proof_termrec_003_nothing_saves_or_writes_while_retention_off() {
    let Ok(state) = RecordState::try_new(
        any_row(),
        any_file(),
        any_pending(),
        Retention {
            stores_saves: false,
            retained: false,
            frozen: kani::any(),
        },
    ) else {
        kani::assume(false);
        unreachable!()
    };
    let event = any_event();
    kani::assume(!matches!(event, RecordEvent::ResumeOn));
    match step(&state, &event) {
        Step::Closing => {
            kani::cover!(true);
        }
        Step::Next {
            state: next,
            effects,
        } => {
            kani::cover!(state.file().is_none());
            kani::cover!(state.file().is_some());
            if state.file().is_none() {
                assert!(next.file().is_none());
            }
            assert!(!effects
                .iter()
                .any(|effect| matches!(effect, Effect::SaveFile { .. } | Effect::WriteTitle(_))));
        }
    }
}

#[kani::proof]
#[kani::unwind(7)]
fn proof_termrec_004_rename_during_close_refused_and_stale_title_ignored() {
    let state = any_valid_state();
    let title = any_sym();
    let initiator = any_sym();

    let req = step(&state, &RecordEvent::RenameRequest { title, initiator });
    if let Some(row) = state.row() {
        if row.title != title && matches!(state.pending(), Some(ResumePending::Forget { .. })) {
            kani::cover!(true);
            assert!(matches!(req, Step::Closing));
        } else {
            kani::cover!(true);
            assert!(matches!(req, Step::Next { .. }));
        }
    }

    if let Some(ResumePending::Title { generation }) = state.pending() {
        let reconciled = step(&state, &RecordEvent::TitleReconciled { title });
        let Step::Next {
            state: next,
            effects,
        } = reconciled
        else {
            panic!("TitleReconciled must not close");
        };
        let matches_file = state
            .file()
            .is_some_and(|file| file.title == title && file.generation == *generation);
        if matches_file {
            kani::cover!(true);
            assert!(next.pending().is_none());
            assert_eq!(effects.len(), 1);
            assert!(matches!(effects[0], Effect::Pending(None)));
        } else {
            kani::cover!(true);
            assert_eq!(next, state);
            assert!(effects.is_empty());
        }
    }
}

#[kani::proof]
#[kani::unwind(7)]
fn proof_termrec_005_late_save_after_exit_or_freeze_writes_nothing() {
    let state = any_valid_state();
    let Step::Next {
        state: next,
        effects,
    } = step(&state, &RecordEvent::SaveReport)
    else {
        panic!("SaveReport must not close");
    };
    let eligible = !state.retention().frozen
        && state.retention().stores_saves
        && state.row().is_some_and(|row| !row.ended);
    if !eligible {
        kani::cover!(true);
        assert_eq!(next, state);
        assert!(effects.is_empty());
    } else {
        kani::cover!(true);
        let expected_gen = state
            .file()
            .map(|file| file.generation.saturating_add(1))
            .unwrap_or(1);
        let saved = next.file().expect("eligible save creates file");
        assert_eq!(saved.generation, expected_gen);
        assert!(next.row().is_some_and(|row| row.saved_memory));
        assert!(effects.iter().any(|effect| matches!(
            effect,
            Effect::Audit {
                fact: ResumeFact::Saved,
                cause: ResumeCause::Helper,
                ..
            }
        )));
    }
}
