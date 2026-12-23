//! One terminal's saved record. `step` is the transition table in
//! `docs/adr/done/1671-supervised-terminal-helper.md`. It performs no I/O.

use super::{ResumeCause, ResumeFact, ResumePending};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RecordState {
    pub row: Option<RowState>,
    pub file: Option<FileState>,
    pub pending: Option<ResumePending>,
    pub retention: Retention,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RowState {
    pub title: String,
    pub ended: bool,
    pub saved_memory: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileState {
    pub generation: u64,
    pub title: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Retention {
    pub stores_saves: bool,
    pub retained: bool,
    pub frozen: bool,
}

impl Retention {
    pub(crate) fn off() -> Self {
        Self {
            stores_saves: false,
            retained: false,
            frozen: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ack {
    Ok,
    Refused,
    Unknown,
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
pub(crate) enum Ask {
    Rename { title: String },
    Close,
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
    match event {
        RecordEvent::Open { title } => open(state, title),
        RecordEvent::Adopt { helper_title } => adopt(state, helper_title),
        RecordEvent::InventoryRunning { helper_title } => inventory_running(state, helper_title),
        RecordEvent::InventoryExited => finish_life(state, false),
        RecordEvent::InventoryDropped => finish_life(state, true),
        RecordEvent::RenameRequest { title, initiator } => rename_request(state, title, initiator),
        RecordEvent::RenameAccepted { title, initiator } => {
            rename_accepted(state, title, initiator)
        }
        RecordEvent::TitleReconciled { title } => settle_title(state, title),
        RecordEvent::CloseRequest { initiator } => close_request(state, initiator),
        RecordEvent::CloseAck { outcome, initiator } => close_ack(state, *outcome, initiator),
        RecordEvent::Exited => finish_life(state, false),
        RecordEvent::ThreadEnded => finish_life(state, true),
        RecordEvent::DeferTermination => defer_termination(state),
        RecordEvent::ResumeClear => resume_clear(state),
        RecordEvent::SaveReport => save_report(state),
        RecordEvent::ResumeOff { initiator, cause } => resume_off(state, initiator, *cause),
        RecordEvent::ResumeOn => resume_on(state),
        RecordEvent::Reconnect { bring_back } => reconnect(state, *bring_back),
        RecordEvent::RestoreFailed => restore_failed(state),
        RecordEvent::ForgetSaved { initiator } => forget_saved(state, initiator),
        RecordEvent::Reconcile => reconcile(state),
    }
}

fn same(state: &RecordState) -> Step {
    Step::Next {
        state: state.clone(),
        effects: Vec::new(),
    }
}

fn next(state: RecordState, effects: Vec<Effect>) -> Step {
    Step::Next { state, effects }
}

fn open(state: &RecordState, title: &str) -> Step {
    if state.row.is_some() {
        return same(state);
    }
    let mut opened = state.clone();
    opened.row = Some(RowState {
        title: title.to_owned(),
        ended: false,
        saved_memory: false,
    });
    next(opened, vec![Effect::ShowTitle(title.to_owned())])
}

fn adopt(state: &RecordState, helper_title: &str) -> Step {
    let Some(file) = &state.file else {
        return same(state);
    };
    if !state.retention.retained || file.title == helper_title || state.pending.is_some() {
        return same(state);
    }
    let pending = ResumePending::Title {
        generation: file.generation,
    };
    let mut owed = state.clone();
    owed.pending = Some(pending.clone());
    next(owed, vec![Effect::Pending(Some(pending))])
}

fn inventory_running(state: &RecordState, helper_title: &str) -> Step {
    let Some(row) = &state.row else {
        return same(state);
    };
    if matches!(state.pending, Some(ResumePending::Title { .. })) || row.title == helper_title {
        return same(state);
    }
    if state
        .file
        .as_ref()
        .is_some_and(|file| file.title == row.title)
    {
        return adopt(state, helper_title);
    }
    show_title(state, helper_title)
}

fn rename_request(state: &RecordState, title: &str, initiator: &str) -> Step {
    let Some(row) = &state.row else {
        return same(state);
    };
    if row.title == title {
        return same(state);
    }
    if matches!(state.pending, Some(ResumePending::Forget { .. })) {
        return Step::Closing;
    }
    let ask = rename_ask(title);
    let Some(file) = state.file.as_ref().filter(|_| state.retention.retained) else {
        return next(state.clone(), vec![ask]);
    };
    if file.title == title {
        return show_title(state, title);
    }
    let pending = ResumePending::Title {
        generation: file.generation,
    };
    let mut renamed = state.clone();
    renamed.pending = Some(pending.clone());
    write_title(
        renamed,
        &file.title,
        title,
        initiator,
        vec![Effect::Pending(Some(pending)), ask],
    )
}

fn rename_ask(title: &str) -> Effect {
    Effect::Ask(Ask::Rename {
        title: title.to_owned(),
    })
}

fn write_title(
    mut state: RecordState,
    previous: &str,
    title: &str,
    initiator: &str,
    mut effects: Vec<Effect>,
) -> Step {
    if let Some(file) = state.file.as_mut() {
        file.title = title.to_owned();
    }
    if let Some(row) = state.row.as_mut() {
        row.title = title.to_owned();
    }
    effects.extend([
        Effect::WriteTitle(title.to_owned()),
        audit(
            ResumeFact::Title,
            ResumeCause::Person,
            initiator,
            previous,
            title,
        ),
        Effect::ShowTitle(title.to_owned()),
    ]);
    next(state, effects)
}

fn rename_accepted(state: &RecordState, title: &str, initiator: &str) -> Step {
    if state.row.is_none() {
        return same(state);
    }
    match &state.pending {
        Some(ResumePending::Forget { .. }) => return same(state),
        Some(ResumePending::Title { .. }) => return settle_title(state, title),
        Some(ResumePending::Save { .. }) | None => {}
    }
    if let Some(file) = state.file.as_ref().filter(|_| state.retention.retained) {
        if file.title != title {
            return write_title(state.clone(), &file.title, title, initiator, Vec::new());
        }
    }
    show_title(state, title)
}

fn settle_title(state: &RecordState, title: &str) -> Step {
    let Some(ResumePending::Title { generation }) = &state.pending else {
        return same(state);
    };
    if !state
        .file
        .as_ref()
        .is_some_and(|file| file.title == title && file.generation == *generation)
    {
        return same(state);
    }
    clear_pending(state, None, false)
}

fn close_request(state: &RecordState, initiator: &str) -> Step {
    if matches!(state.pending, Some(ResumePending::Forget { .. })) {
        return next(state.clone(), vec![Effect::Ask(Ask::Close)]);
    }
    let generation = state.file.as_ref().map(|file| file.generation).unwrap_or(0);
    let pending = ResumePending::Forget {
        generation,
        cause: ResumeCause::Person,
        initiator: initiator.to_owned(),
    };
    let mut closed = state.clone();
    closed.pending = Some(pending.clone());
    next(
        closed,
        vec![Effect::Pending(Some(pending)), Effect::Ask(Ask::Close)],
    )
}

fn close_ack(state: &RecordState, outcome: Ack, initiator: &str) -> Step {
    match outcome {
        Ack::Unknown => same(state),
        Ack::Refused => refuse_close(state, initiator),
        Ack::Ok => discharge(state),
    }
}

fn refuse_close(state: &RecordState, initiator: &str) -> Step {
    let matches = matches!(
        &state.pending,
        Some(ResumePending::Forget {
            cause: ResumeCause::Person,
            initiator: held,
            ..
        }) if held == initiator
    );
    if !matches {
        return same(state);
    }
    let mut cleared = state.clone();
    cleared.pending = None;
    next(cleared, vec![Effect::Pending(None)])
}

fn finish_life(state: &RecordState, remove_row: bool) -> Step {
    let Step::Next {
        state: mut next,
        effects,
    } = discharge(state)
    else {
        return same(state);
    };
    if remove_row {
        next.row = None;
    } else if let Some(row) = next.row.as_mut() {
        row.ended = true;
    }
    Step::Next {
        state: next,
        effects,
    }
}

fn defer_termination(state: &RecordState) -> Step {
    let Some(file) = &state.file else {
        return same(state);
    };
    if state.retention.frozen || matches!(state.pending, Some(ResumePending::Forget { .. })) {
        return same(state);
    }
    let pending = ResumePending::Forget {
        generation: file.generation,
        cause: ResumeCause::Helper,
        initiator: "gateway".into(),
    };
    let mut deferred = state.clone();
    deferred.pending = Some(pending.clone());
    next(deferred, vec![Effect::Pending(Some(pending))])
}

fn discharge(state: &RecordState) -> Step {
    let person = match &state.pending {
        Some(ResumePending::Forget {
            cause: ResumeCause::Person,
            initiator,
            ..
        }) => Some(initiator.clone()),
        _ => None,
    };
    if person.is_none() && state.retention.frozen {
        return same(state);
    }
    let (cause, initiator) = match person.clone() {
        Some(initiator) => (ResumeCause::Person, initiator),
        None => (ResumeCause::Helper, "gateway".to_owned()),
    };
    if state.file.is_none() {
        if person.is_none() && state.pending.is_none() {
            return same(state);
        }
        let audit_effect = person
            .is_some()
            .then(|| audit(ResumeFact::Close, cause, &initiator, "pending", "confirmed"));
        return clear_pending(state, audit_effect, true);
    }
    forget_now(state, cause, &initiator, true)
}

fn resume_clear(state: &RecordState) -> Step {
    if state.retention.frozen {
        return same(state);
    }
    if matches!(
        &state.pending,
        Some(ResumePending::Forget {
            cause: ResumeCause::Person,
            ..
        })
    ) {
        return drop_file_keep_pending(state, ResumeCause::Helper, "program", true);
    }
    if matches!(state.pending, Some(ResumePending::Forget { .. })) || state.file.is_none() {
        return same(state);
    }
    forget_now(state, ResumeCause::Helper, "program", true)
}

fn drop_file_keep_pending(
    state: &RecordState,
    cause: ResumeCause,
    initiator: &str,
    drop_memory: bool,
) -> Step {
    if state.file.is_none() {
        if !drop_memory || state.row.is_none() {
            return same(state);
        }
        let mut next_state = state.clone();
        if let Some(row) = next_state.row.as_mut() {
            row.saved_memory = false;
        }
        return next(next_state, vec![Effect::DropSavedMemory]);
    }
    let mut next_state = state.clone();
    next_state.file = None;
    let mut effects = vec![
        Effect::RemoveFile,
        audit(ResumeFact::Forget, cause, initiator, "saved", "gone"),
    ];
    if drop_memory && state.row.is_some() {
        if let Some(row) = next_state.row.as_mut() {
            row.saved_memory = false;
        }
        effects.push(Effect::DropSavedMemory);
    }
    next(next_state, effects)
}

fn save_report(state: &RecordState) -> Step {
    if state.retention.frozen || !state.retention.stores_saves {
        return same(state);
    }
    let Some(row) = &state.row else {
        return same(state);
    };
    if row.ended {
        return same(state);
    }
    let generation = state
        .file
        .as_ref()
        .map(|file| file.generation + 1)
        .unwrap_or(1);
    write_save(
        state,
        &row.title,
        generation,
        false,
        audit(
            ResumeFact::Saved,
            ResumeCause::Helper,
            "program",
            "absent",
            "saved",
        ),
    )
}

fn write_save(
    state: &RecordState,
    title: &str,
    generation: u64,
    resumed: bool,
    saved_audit: Effect,
) -> Step {
    let pending = pending_after_save(&state.pending, generation);
    let mut saved = state.clone();
    saved.file = Some(FileState {
        generation,
        title: title.to_owned(),
    });
    saved.pending = pending.clone();
    if let Some(row) = saved.row.as_mut() {
        row.saved_memory = true;
    }
    next(
        saved,
        vec![
            Effect::SaveFile {
                title: title.to_owned(),
                generation,
                resumed,
            },
            Effect::Pending(pending),
            saved_audit,
        ],
    )
}

fn pending_after_save(pending: &Option<ResumePending>, generation: u64) -> Option<ResumePending> {
    match pending {
        Some(ResumePending::Forget { .. }) => pending.clone(),
        Some(ResumePending::Title { .. }) => Some(ResumePending::Title { generation }),
        Some(ResumePending::Save { .. }) | None => None,
    }
}

fn resume_off(state: &RecordState, initiator: &str, cause: ResumeCause) -> Step {
    let mut disabled = state.clone();
    disabled.retention.stores_saves = false;
    disabled.retention.retained = false;
    disabled.file = None;
    if !matches!(state.pending, Some(ResumePending::Forget { .. })) {
        disabled.pending = None;
    }
    if let Some(row) = disabled.row.as_mut() {
        row.saved_memory = false;
    }
    let mut effects = Vec::new();
    if state.file.is_some() {
        effects.push(Effect::RemoveFile);
        effects.push(audit(ResumeFact::Forget, cause, initiator, "saved", "gone"));
    }
    if state.pending != disabled.pending {
        effects.push(Effect::Pending(None));
    }
    if state.row.is_some() {
        effects.push(Effect::DropSavedMemory);
    }
    next(disabled, effects)
}

fn resume_on(state: &RecordState) -> Step {
    let mut enabled = state.clone();
    enabled.retention.stores_saves = true;
    enabled.retention.retained = true;
    enabled.retention.frozen = false;
    next(enabled, Vec::new())
}

fn reconnect(state: &RecordState, bring_back: bool) -> Step {
    if matches!(state.pending, Some(ResumePending::Forget { .. })) {
        return same(state);
    }
    if !bring_back || !state.retention.retained || state.file.is_none() {
        return forget_now(state, ResumeCause::Reconnect, "gateway", false);
    }
    let title = state
        .file
        .as_ref()
        .map(|file| file.title.clone())
        .unwrap_or_default();
    write_save(
        state,
        &title,
        0,
        true,
        audit(
            ResumeFact::Saved,
            ResumeCause::Reconnect,
            "gateway",
            "kept",
            "resumed",
        ),
    )
}

fn restore_failed(state: &RecordState) -> Step {
    if matches!(
        &state.pending,
        Some(ResumePending::Forget {
            cause: ResumeCause::Person,
            ..
        })
    ) {
        return drop_file_keep_pending(state, ResumeCause::Reconnect, "gateway", false);
    }
    forget_now(state, ResumeCause::Reconnect, "gateway", false)
}

fn forget_saved(state: &RecordState, initiator: &str) -> Step {
    let Some(file) = &state.file else {
        return same(state);
    };
    if matches!(state.pending, Some(ResumePending::Forget { .. })) {
        return drop_file_keep_pending(state, ResumeCause::Person, initiator, true);
    }
    forget_at(state, file.generation, ResumeCause::Person, initiator, true)
}

fn reconcile(state: &RecordState) -> Step {
    match &state.pending {
        Some(ResumePending::Forget {
            generation,
            cause,
            initiator,
        }) => {
            let running = state.row.as_ref().is_some_and(|row| !row.ended);
            if running {
                return next(state.clone(), vec![Effect::RetryClose]);
            }
            if *cause == ResumeCause::Person {
                return discharge(state);
            }
            forget_at(state, *generation, *cause, initiator, true)
        }
        Some(ResumePending::Title { generation }) => match &state.file {
            Some(file) if file.generation == *generation => {
                next(state.clone(), vec![rename_ask(&file.title)])
            }
            _ => clear_pending(state, None, false),
        },
        Some(ResumePending::Save { generation }) => reconcile_save(state, *generation),
        None => same(state),
    }
}

fn reconcile_save(state: &RecordState, generation: u64) -> Step {
    if state
        .file
        .as_ref()
        .is_some_and(|file| !save_still_applies(file.generation, generation))
    {
        if matches!(state.pending, Some(ResumePending::Save { .. })) {
            return clear_pending(state, None, false);
        }
        return same(state);
    }
    if !state.retention.retained {
        return same(state);
    }
    let owed = matches!(
        state.pending,
        Some(ResumePending::Save {
            generation: pending
        }) if pending == generation
    );
    if !owed || !state.row.as_ref().is_some_and(|row| row.saved_memory) {
        return same(state);
    }
    let title = state
        .row
        .as_ref()
        .map(|row| row.title.clone())
        .unwrap_or_default();
    write_save(
        state,
        &title,
        generation,
        false,
        audit(
            ResumeFact::Saved,
            ResumeCause::Helper,
            "program",
            "absent",
            "saved",
        ),
    )
}

fn forget_at(
    state: &RecordState,
    generation: u64,
    cause: ResumeCause,
    initiator: &str,
    drop_memory: bool,
) -> Step {
    if let Some(file) = &state.file {
        if !forget_still_applies(file.generation, generation) {
            let stale = matches!(
                &state.pending,
                Some(ResumePending::Forget {
                    generation: owed,
                    ..
                }) if *owed == generation
            );
            if stale {
                return clear_pending(state, None, false);
            }
            return same(state);
        }
    }
    forget_now(state, cause, initiator, drop_memory)
}

fn forget_now(state: &RecordState, cause: ResumeCause, initiator: &str, drop_memory: bool) -> Step {
    if state.file.is_none() {
        if state.pending.is_none() {
            return same(state);
        }
        return clear_pending(state, None, drop_memory);
    }
    let mut forgotten = state.clone();
    forgotten.file = None;
    forgotten.pending = None;
    let mut effects = vec![
        Effect::RemoveFile,
        Effect::Pending(None),
        audit(ResumeFact::Forget, cause, initiator, "saved", "gone"),
    ];
    if drop_memory && state.row.is_some() {
        if let Some(row) = forgotten.row.as_mut() {
            row.saved_memory = false;
        }
        effects.push(Effect::DropSavedMemory);
    }
    next(forgotten, effects)
}

fn clear_pending(state: &RecordState, audit_effect: Option<Effect>, drop_memory: bool) -> Step {
    let mut cleared = state.clone();
    cleared.pending = None;
    let mut effects = vec![Effect::Pending(None)];
    if let Some(audit_effect) = audit_effect {
        effects.push(audit_effect);
    }
    if drop_memory && state.row.is_some() {
        if let Some(row) = cleared.row.as_mut() {
            row.saved_memory = false;
        }
        effects.push(Effect::DropSavedMemory);
    }
    next(cleared, effects)
}

fn show_title(state: &RecordState, title: &str) -> Step {
    let Some(row) = &state.row else {
        return same(state);
    };
    if row.title == title {
        return same(state);
    }
    let mut shown = state.clone();
    if let Some(row) = shown.row.as_mut() {
        row.title = title.to_owned();
    }
    next(shown, vec![Effect::ShowTitle(title.to_owned())])
}

fn audit(
    fact: ResumeFact,
    cause: ResumeCause,
    initiator: &str,
    before: &str,
    after: &str,
) -> Effect {
    Effect::Audit {
        fact,
        cause,
        initiator: initiator.to_owned(),
        before: before.to_owned(),
        after: after.to_owned(),
    }
}

fn forget_still_applies(file: u64, gap: u64) -> bool {
    file <= gap
}

fn save_still_applies(file: u64, gap: u64) -> bool {
    file < gap
}

#[cfg(test)]
mod tests {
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

    fn check_step(
        before: &RecordState,
        event: &RecordEvent,
        after: &RecordState,
        effects: &[Effect],
    ) {
        if agrees(before) {
            assert!(agrees(after), "{event:?}\n{before:?}\n{after:?}");
        }
        close_survives(before, event, after, effects);
        title_follows_evidence(before, event, after, effects);
        nothing_returns_while_off(before, event, after, effects);
    }

    fn agrees(state: &RecordState) -> bool {
        if let Some(ResumePending::Title { generation }) = &state.pending {
            if !state
                .file
                .as_ref()
                .is_some_and(|file| file.generation == *generation)
            {
                return false;
            }
        }
        if let Some(ResumePending::Save { generation }) = &state.pending {
            if state
                .file
                .as_ref()
                .is_some_and(|file| !save_still_applies(file.generation, *generation))
            {
                return false;
            }
        }
        if state.row.is_none() {
            return state.row.as_ref().is_none_or(|row| !row.saved_memory);
        }
        true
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

    #[test]
    fn direct_record_writes_stay_in_the_applier() {
        let resume = include_str!("hub/resume.rs");
        assert_clean("hub/resume.rs", resume);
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
