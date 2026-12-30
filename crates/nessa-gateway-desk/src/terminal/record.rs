use super::{ResumeCause, ResumeFact, ResumePending};
use nessa_terminal_core::record as core;

pub(crate) use core::{Ack, Ask, FileState, RecordStateError, Retention, RowState};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RecordState(core::RecordState);

impl RecordState {
    pub(crate) fn try_new(
        row: Option<RowState>,
        file: Option<FileState>,
        pending: Option<ResumePending>,
        retention: Retention,
    ) -> Result<Self, RecordStateError> {
        core::RecordState::try_new(row, file, pending.as_ref().map(to_core_pending), retention)
            .map(Self)
    }

    pub(crate) fn empty(retention: Retention) -> Self {
        Self(core::RecordState::empty(retention))
    }
}

#[cfg(test)]
impl RecordState {
    pub(crate) fn row(&self) -> Option<&RowState> {
        self.0.row()
    }

    pub(crate) fn file(&self) -> Option<&FileState> {
        self.0.file()
    }

    pub(crate) fn pending(&self) -> Option<ResumePending> {
        self.0.pending().cloned().map(from_core_pending)
    }

    pub(crate) fn retention(&self) -> Retention {
        self.0.retention()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RecordEvent {
    Open {
        title: String,
    },
    Adopt {
        helper_title: String,
    },
    InventoryRunning {
        helper_title: String,
    },
    InventoryExited,
    InventoryDropped,
    RenameRequest {
        title: String,
        initiator: String,
    },
    RenameAccepted {
        title: String,
        initiator: String,
    },
    TitleReconciled {
        title: String,
    },
    CloseRequest {
        initiator: String,
    },
    CloseAck {
        outcome: Ack,
        initiator: String,
    },
    Exited,
    ThreadEnded,
    DeferTermination,
    ResumeClear,
    SaveReport,
    ResumeOff {
        initiator: String,
        cause: ResumeCause,
    },
    ResumeOn,
    Reconnect {
        bring_back: bool,
    },
    RestoreFailed,
    ForgetSaved {
        initiator: String,
    },
    Reconcile,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Effect {
    Pending(Option<ResumePending>),
    RemoveFile,
    WriteTitle(String),
    SaveFile {
        title: String,
        generation: u64,
        resumed: bool,
    },
    Audit {
        fact: ResumeFact,
        cause: ResumeCause,
        initiator: String,
        before: String,
        after: String,
    },
    ShowTitle(String),
    DropSavedMemory,
    Ask(Ask),
    RetryClose,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Next {
        state: RecordState,
        effects: Vec<Effect>,
    },
    Closing,
}

pub(crate) fn step(state: &RecordState, event: &RecordEvent) -> Step {
    let core_event = to_core_event(event);
    match core::step(&state.0, &core_event) {
        core::Step::Closing => Step::Closing,
        core::Step::Next { state, effects } => Step::Next {
            state: RecordState(state),
            effects: effects.into_iter().map(from_core_effect).collect(),
        },
    }
}

fn to_core_cause(cause: ResumeCause) -> core::ResumeCause {
    match cause {
        ResumeCause::Person => core::ResumeCause::Person,
        ResumeCause::Reconnect => core::ResumeCause::Reconnect,
        ResumeCause::Helper => core::ResumeCause::Helper,
    }
}

fn from_core_cause(cause: core::ResumeCause) -> ResumeCause {
    match cause {
        core::ResumeCause::Person => ResumeCause::Person,
        core::ResumeCause::Reconnect => ResumeCause::Reconnect,
        core::ResumeCause::Helper => ResumeCause::Helper,
    }
}

fn from_core_fact(fact: core::ResumeFact) -> ResumeFact {
    match fact {
        core::ResumeFact::Settings => ResumeFact::Settings,
        core::ResumeFact::Close => ResumeFact::Close,
        core::ResumeFact::Retention => ResumeFact::Retention,
        core::ResumeFact::Title => ResumeFact::Title,
        core::ResumeFact::Forget => ResumeFact::Forget,
        core::ResumeFact::Saved => ResumeFact::Saved,
    }
}

fn to_core_pending(pending: &ResumePending) -> core::ResumePending {
    match pending {
        ResumePending::Save { generation } => core::ResumePending::Save {
            generation: *generation,
        },
        ResumePending::Forget {
            generation,
            cause,
            initiator,
        } => core::ResumePending::Forget {
            generation: *generation,
            cause: to_core_cause(*cause),
            initiator: initiator.clone(),
        },
        ResumePending::Title { generation } => core::ResumePending::Title {
            generation: *generation,
        },
    }
}

fn from_core_pending(pending: core::ResumePending) -> ResumePending {
    match pending {
        core::ResumePending::Save { generation } => ResumePending::Save { generation },
        core::ResumePending::Forget {
            generation,
            cause,
            initiator,
        } => ResumePending::Forget {
            generation,
            cause: from_core_cause(cause),
            initiator,
        },
        core::ResumePending::Title { generation } => ResumePending::Title { generation },
    }
}

fn to_core_event(event: &RecordEvent) -> core::RecordEvent {
    match event {
        RecordEvent::Open { title } => core::RecordEvent::Open {
            title: title.clone(),
        },
        RecordEvent::Adopt { helper_title } => core::RecordEvent::Adopt {
            helper_title: helper_title.clone(),
        },
        RecordEvent::InventoryRunning { helper_title } => core::RecordEvent::InventoryRunning {
            helper_title: helper_title.clone(),
        },
        RecordEvent::InventoryExited => core::RecordEvent::InventoryExited,
        RecordEvent::InventoryDropped => core::RecordEvent::InventoryDropped,
        RecordEvent::RenameRequest { title, initiator } => core::RecordEvent::RenameRequest {
            title: title.clone(),
            initiator: initiator.clone(),
        },
        RecordEvent::RenameAccepted { title, initiator } => core::RecordEvent::RenameAccepted {
            title: title.clone(),
            initiator: initiator.clone(),
        },
        RecordEvent::TitleReconciled { title } => core::RecordEvent::TitleReconciled {
            title: title.clone(),
        },
        RecordEvent::CloseRequest { initiator } => core::RecordEvent::CloseRequest {
            initiator: initiator.clone(),
        },
        RecordEvent::CloseAck { outcome, initiator } => core::RecordEvent::CloseAck {
            outcome: *outcome,
            initiator: initiator.clone(),
        },
        RecordEvent::Exited => core::RecordEvent::Exited,
        RecordEvent::ThreadEnded => core::RecordEvent::ThreadEnded,
        RecordEvent::DeferTermination => core::RecordEvent::DeferTermination,
        RecordEvent::ResumeClear => core::RecordEvent::ResumeClear,
        RecordEvent::SaveReport => core::RecordEvent::SaveReport,
        RecordEvent::ResumeOff { initiator, cause } => core::RecordEvent::ResumeOff {
            initiator: initiator.clone(),
            cause: to_core_cause(*cause),
        },
        RecordEvent::ResumeOn => core::RecordEvent::ResumeOn,
        RecordEvent::Reconnect { bring_back } => core::RecordEvent::Reconnect {
            bring_back: *bring_back,
        },
        RecordEvent::RestoreFailed => core::RecordEvent::RestoreFailed,
        RecordEvent::ForgetSaved { initiator } => core::RecordEvent::ForgetSaved {
            initiator: initiator.clone(),
        },
        RecordEvent::Reconcile => core::RecordEvent::Reconcile,
    }
}

fn from_core_effect(effect: core::Effect) -> Effect {
    match effect {
        core::Effect::Pending(pending) => Effect::Pending(pending.map(from_core_pending)),
        core::Effect::RemoveFile => Effect::RemoveFile,
        core::Effect::WriteTitle(title) => Effect::WriteTitle(title),
        core::Effect::SaveFile {
            title,
            generation,
            resumed,
        } => Effect::SaveFile {
            title,
            generation,
            resumed,
        },
        core::Effect::Audit {
            fact,
            cause,
            initiator,
            before,
            after,
        } => Effect::Audit {
            fact: from_core_fact(fact),
            cause: from_core_cause(cause),
            initiator,
            before,
            after,
        },
        core::Effect::ShowTitle(title) => Effect::ShowTitle(title),
        core::Effect::DropSavedMemory => Effect::DropSavedMemory,
        core::Effect::Ask(ask) => Effect::Ask(ask),
        core::Effect::RetryClose => Effect::RetryClose,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adapter_delegates_record_steps_to_terminal_core() {
        let retention = Retention {
            stores_saves: true,
            retained: true,
            frozen: false,
        };
        assert_eq!(
            RecordState::try_new(
                None,
                Some(FileState {
                    generation: 2,
                    title: "old".to_owned(),
                }),
                Some(ResumePending::Title { generation: 1 }),
                retention,
            ),
            Err(RecordStateError::TitlePendingMismatch)
        );
        let state = RecordState::try_new(
            Some(RowState {
                title: "old".to_owned(),
                ended: false,
                saved_memory: true,
            }),
            Some(FileState {
                generation: 1,
                title: "old".to_owned(),
            }),
            None,
            retention,
        )
        .expect("valid adapter state");
        assert_eq!(state.row().map(|row| row.title.as_str()), Some("old"));
        assert_eq!(state.file().map(|file| file.generation), Some(1));
        assert_eq!(state.retention(), retention);
        let Step::Next { state, effects } = step(
            &state,
            &RecordEvent::CloseRequest {
                initiator: "org:ana".to_owned(),
            },
        ) else {
            panic!("close request must advance");
        };
        assert!(matches!(
            state.pending(),
            Some(ResumePending::Forget {
                generation: 1,
                cause: ResumeCause::Person,
                ..
            })
        ));
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, Effect::Ask(Ask::Close))));
        let closing = step(
            &state,
            &RecordEvent::RenameRequest {
                title: "new".to_owned(),
                initiator: "org:ana".to_owned(),
            },
        );
        assert!(matches!(closing, Step::Closing));
    }

    #[test]
    fn direct_record_writes_stay_in_the_applier() {
        for (name, source) in [
            ("hub/resume.rs", include_str!("hub/resume.rs")),
            ("hub/gate.rs", include_str!("hub/gate.rs")),
            ("hub/inventory.rs", include_str!("hub/inventory.rs")),
            ("hub/lifecycle.rs", include_str!("hub/lifecycle.rs")),
            ("hub/views.rs", include_str!("hub/views.rs")),
        ] {
            assert_clean(name, source);
        }
        let hub = strip_functions(include_str!("hub.rs"), &["show_title", "drop_saved_memory"]);
        assert_clean("hub.rs", &hub);
        let apply = include_str!("hub/apply.rs");
        assert!(
            apply.contains("fn persist_record"),
            "the applier is the writer"
        );
    }

    fn assert_clean(name: &str, source: &str) {
        for pattern in [
            "entry.title =",
            "ResumePending::",
            "pending: Some(",
            "save: vec![",
            "remove: vec![",
            "remove: files",
            ".forget(",
            "pending_set(",
            "pending_cleared(",
            "pending_for_save(",
        ] {
            assert!(
                !source.contains(pattern),
                "{name} writes the record with {pattern}"
            );
        }
    }

    fn strip_functions(source: &str, names: &[&str]) -> String {
        let mut out = String::new();
        let mut index = 0;
        let bytes = source.as_bytes();
        while index < source.len() {
            let stripped = names.iter().find_map(|name| {
                let marker = format!("fn {name}");
                if source[index..].starts_with(&marker) {
                    Some(marker.len())
                } else {
                    None
                }
            });
            if let Some(marker_len) = stripped {
                let brace = source[index + marker_len..]
                    .find('{')
                    .expect("function body")
                    + index
                    + marker_len;
                let mut depth = 0;
                let mut cursor = brace;
                while cursor < bytes.len() {
                    match bytes[cursor] {
                        b'{' => depth += 1,
                        b'}' => {
                            depth -= 1;
                            if depth == 0 {
                                cursor += 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                    cursor += 1;
                }
                index = cursor;
                continue;
            }
            let next = source[index..].chars().next().expect("char");
            out.push(next);
            index += next.len_utf8();
        }
        out
    }
}
