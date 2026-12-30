pub trait RecordText: Clone + PartialEq + Eq + Default {
    fn from_static(text: &'static str) -> Self;
}

impl RecordText for String {
    fn from_static(text: &'static str) -> Self {
        text.to_owned()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResumeCause {
    Person,
    Reconnect,
    Helper,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResumeFact {
    Settings,
    Close,
    Retention,
    Title,
    Forget,
    Saved,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResumePending<S = String> {
    Save {
        generation: u64,
    },
    Forget {
        generation: u64,
        cause: ResumeCause,
        initiator: S,
    },
    Title {
        generation: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordState<S = String> {
    pub row: Option<RowState<S>>,
    pub file: Option<FileState<S>>,
    pub pending: Option<ResumePending<S>>,
    pub retention: Retention,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowState<S = String> {
    pub title: S,
    pub ended: bool,
    pub saved_memory: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileState<S = String> {
    pub generation: u64,
    pub title: S,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Retention {
    pub stores_saves: bool,
    pub retained: bool,
    pub frozen: bool,
}

impl Retention {
    pub fn off() -> Self {
        Self {
            stores_saves: false,
            retained: false,
            frozen: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ack {
    Ok,
    Refused,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordEvent<S = String> {
    Open { title: S },
    Adopt { helper_title: S },
    InventoryRunning { helper_title: S },
    InventoryExited,
    InventoryDropped,
    RenameRequest { title: S, initiator: S },
    RenameAccepted { title: S, initiator: S },
    TitleReconciled { title: S },
    CloseRequest { initiator: S },
    CloseAck { outcome: Ack, initiator: S },
    Exited,
    ThreadEnded,
    DeferTermination,
    ResumeClear,
    SaveReport,
    ResumeOff { initiator: S, cause: ResumeCause },
    ResumeOn,
    Reconnect { bring_back: bool },
    RestoreFailed,
    ForgetSaved { initiator: S },
    Reconcile,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask<S = String> {
    Rename { title: S },
    Close,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect<S = String> {
    Pending(Option<ResumePending<S>>),
    RemoveFile,
    WriteTitle(S),
    SaveFile {
        title: S,
        generation: u64,
        resumed: bool,
    },
    Audit {
        fact: ResumeFact,
        cause: ResumeCause,
        initiator: S,
        before: S,
        after: S,
    },
    ShowTitle(S),
    DropSavedMemory,
    Ask(Ask<S>),
    RetryClose,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step<S = String> {
    Next {
        state: RecordState<S>,
        effects: Vec<Effect<S>>,
    },
    Closing,
}

pub fn step<S: RecordText>(state: &RecordState<S>, event: &RecordEvent<S>) -> Step<S> {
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

pub fn agrees<S>(state: &RecordState<S>) -> bool {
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

pub fn forget_still_applies(file: u64, gap: u64) -> bool {
    file <= gap
}

pub fn save_still_applies(file: u64, gap: u64) -> bool {
    file < gap
}

fn same<S: RecordText>(state: &RecordState<S>) -> Step<S> {
    Step::Next {
        state: state.clone(),
        effects: Vec::new(),
    }
}

fn next<S>(state: RecordState<S>, effects: Vec<Effect<S>>) -> Step<S> {
    Step::Next { state, effects }
}

fn open<S: RecordText>(state: &RecordState<S>, title: &S) -> Step<S> {
    if state.row.is_some() {
        return same(state);
    }
    let mut opened = state.clone();
    opened.row = Some(RowState {
        title: title.clone(),
        ended: false,
        saved_memory: false,
    });
    next(opened, vec![Effect::ShowTitle(title.clone())])
}

fn adopt<S: RecordText>(state: &RecordState<S>, helper_title: &S) -> Step<S> {
    let Some(file) = &state.file else {
        return same(state);
    };
    if !state.retention.retained || file.title == *helper_title || state.pending.is_some() {
        return same(state);
    }
    let pending = ResumePending::Title {
        generation: file.generation,
    };
    let mut owed = state.clone();
    owed.pending = Some(pending.clone());
    next(owed, vec![Effect::Pending(Some(pending))])
}

fn inventory_running<S: RecordText>(state: &RecordState<S>, helper_title: &S) -> Step<S> {
    let Some(row) = &state.row else {
        return same(state);
    };
    if matches!(state.pending, Some(ResumePending::Title { .. })) || row.title == *helper_title {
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

fn rename_request<S: RecordText>(state: &RecordState<S>, title: &S, initiator: &S) -> Step<S> {
    let Some(row) = &state.row else {
        return same(state);
    };
    if row.title == *title {
        return same(state);
    }
    if matches!(state.pending, Some(ResumePending::Forget { .. })) {
        return Step::Closing;
    }
    let ask = rename_ask(title);
    let Some(file) = state.file.as_ref().filter(|_| state.retention.retained) else {
        return next(state.clone(), vec![ask]);
    };
    if file.title == *title {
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

fn rename_ask<S: RecordText>(title: &S) -> Effect<S> {
    Effect::Ask(Ask::Rename {
        title: title.clone(),
    })
}

fn write_title<S: RecordText>(
    mut state: RecordState<S>,
    previous: &S,
    title: &S,
    initiator: &S,
    mut effects: Vec<Effect<S>>,
) -> Step<S> {
    if let Some(file) = state.file.as_mut() {
        file.title = title.clone();
    }
    if let Some(row) = state.row.as_mut() {
        row.title = title.clone();
    }
    effects.extend([
        Effect::WriteTitle(title.clone()),
        audit(
            ResumeFact::Title,
            ResumeCause::Person,
            initiator.clone(),
            previous.clone(),
            title.clone(),
        ),
        Effect::ShowTitle(title.clone()),
    ]);
    next(state, effects)
}

fn rename_accepted<S: RecordText>(state: &RecordState<S>, title: &S, initiator: &S) -> Step<S> {
    if state.row.is_none() {
        return same(state);
    }
    match &state.pending {
        Some(ResumePending::Forget { .. }) => return same(state),
        Some(ResumePending::Title { .. }) => return settle_title(state, title),
        Some(ResumePending::Save { .. }) | None => {}
    }
    if let Some(file) = state.file.as_ref().filter(|_| state.retention.retained) {
        if file.title != *title {
            return write_title(state.clone(), &file.title, title, initiator, Vec::new());
        }
    }
    show_title(state, title)
}

fn settle_title<S: RecordText>(state: &RecordState<S>, title: &S) -> Step<S> {
    let Some(ResumePending::Title { generation }) = &state.pending else {
        return same(state);
    };
    if !state
        .file
        .as_ref()
        .is_some_and(|file| file.title == *title && file.generation == *generation)
    {
        return same(state);
    }
    clear_pending(state, None, false)
}

fn close_request<S: RecordText>(state: &RecordState<S>, initiator: &S) -> Step<S> {
    if matches!(state.pending, Some(ResumePending::Forget { .. })) {
        return next(state.clone(), vec![Effect::Ask(Ask::Close)]);
    }
    let generation = state.file.as_ref().map(|file| file.generation).unwrap_or(0);
    let pending = ResumePending::Forget {
        generation,
        cause: ResumeCause::Person,
        initiator: initiator.clone(),
    };
    let mut closed = state.clone();
    closed.pending = Some(pending.clone());
    next(
        closed,
        vec![Effect::Pending(Some(pending)), Effect::Ask(Ask::Close)],
    )
}

fn close_ack<S: RecordText>(state: &RecordState<S>, outcome: Ack, initiator: &S) -> Step<S> {
    match outcome {
        Ack::Unknown => same(state),
        Ack::Refused => refuse_close(state, initiator),
        Ack::Ok => discharge(state),
    }
}

fn refuse_close<S: RecordText>(state: &RecordState<S>, initiator: &S) -> Step<S> {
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

fn finish_life<S: RecordText>(state: &RecordState<S>, remove_row: bool) -> Step<S> {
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

fn defer_termination<S: RecordText>(state: &RecordState<S>) -> Step<S> {
    let Some(file) = &state.file else {
        return same(state);
    };
    if state.retention.frozen || matches!(state.pending, Some(ResumePending::Forget { .. })) {
        return same(state);
    }
    let pending = ResumePending::Forget {
        generation: file.generation,
        cause: ResumeCause::Helper,
        initiator: S::from_static("gateway"),
    };
    let mut deferred = state.clone();
    deferred.pending = Some(pending.clone());
    next(deferred, vec![Effect::Pending(Some(pending))])
}

fn discharge<S: RecordText>(state: &RecordState<S>) -> Step<S> {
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
        None => (ResumeCause::Helper, S::from_static("gateway")),
    };
    if state.file.is_none() {
        if person.is_none() && state.pending.is_none() {
            return same(state);
        }
        let audit_effect = person.is_some().then(|| {
            audit(
                ResumeFact::Close,
                cause,
                initiator,
                S::from_static("pending"),
                S::from_static("confirmed"),
            )
        });
        return clear_pending(state, audit_effect, true);
    }
    forget_now(state, cause, &initiator, true)
}

fn resume_clear<S: RecordText>(state: &RecordState<S>) -> Step<S> {
    if state.retention.frozen {
        return same(state);
    }
    let program = S::from_static("program");
    if matches!(
        &state.pending,
        Some(ResumePending::Forget {
            cause: ResumeCause::Person,
            ..
        })
    ) {
        return drop_file_keep_pending(state, ResumeCause::Helper, &program, true);
    }
    if matches!(state.pending, Some(ResumePending::Forget { .. })) || state.file.is_none() {
        return same(state);
    }
    forget_now(state, ResumeCause::Helper, &program, true)
}

fn drop_file_keep_pending<S: RecordText>(
    state: &RecordState<S>,
    cause: ResumeCause,
    initiator: &S,
    drop_memory: bool,
) -> Step<S> {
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
        audit(
            ResumeFact::Forget,
            cause,
            initiator.clone(),
            S::from_static("saved"),
            S::from_static("gone"),
        ),
    ];
    if drop_memory && state.row.is_some() {
        if let Some(row) = next_state.row.as_mut() {
            row.saved_memory = false;
        }
        effects.push(Effect::DropSavedMemory);
    }
    next(next_state, effects)
}

fn save_report<S: RecordText>(state: &RecordState<S>) -> Step<S> {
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
        .map(|file| file.generation.saturating_add(1))
        .unwrap_or(1);
    write_save(
        state,
        &row.title,
        generation,
        false,
        audit(
            ResumeFact::Saved,
            ResumeCause::Helper,
            S::from_static("program"),
            S::from_static("absent"),
            S::from_static("saved"),
        ),
    )
}

fn write_save<S: RecordText>(
    state: &RecordState<S>,
    title: &S,
    generation: u64,
    resumed: bool,
    saved_audit: Effect<S>,
) -> Step<S> {
    let pending = pending_after_save(&state.pending, generation);
    let mut saved = state.clone();
    saved.file = Some(FileState {
        generation,
        title: title.clone(),
    });
    saved.pending = pending.clone();
    if let Some(row) = saved.row.as_mut() {
        row.saved_memory = true;
    }
    next(
        saved,
        vec![
            Effect::SaveFile {
                title: title.clone(),
                generation,
                resumed,
            },
            Effect::Pending(pending),
            saved_audit,
        ],
    )
}

fn pending_after_save<S: RecordText>(
    pending: &Option<ResumePending<S>>,
    generation: u64,
) -> Option<ResumePending<S>> {
    match pending {
        Some(ResumePending::Forget { .. }) => pending.clone(),
        Some(ResumePending::Title { .. }) => Some(ResumePending::Title { generation }),
        Some(ResumePending::Save { .. }) | None => None,
    }
}

fn resume_off<S: RecordText>(state: &RecordState<S>, initiator: &S, cause: ResumeCause) -> Step<S> {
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
        effects.push(audit(
            ResumeFact::Forget,
            cause,
            initiator.clone(),
            S::from_static("saved"),
            S::from_static("gone"),
        ));
    }
    if state.pending != disabled.pending {
        effects.push(Effect::Pending(None));
    }
    if state.row.is_some() {
        effects.push(Effect::DropSavedMemory);
    }
    next(disabled, effects)
}

fn resume_on<S: RecordText>(state: &RecordState<S>) -> Step<S> {
    let mut enabled = state.clone();
    enabled.retention.stores_saves = true;
    enabled.retention.retained = true;
    enabled.retention.frozen = false;
    next(enabled, Vec::new())
}

fn reconnect<S: RecordText>(state: &RecordState<S>, bring_back: bool) -> Step<S> {
    if matches!(state.pending, Some(ResumePending::Forget { .. })) {
        return same(state);
    }
    let gateway = S::from_static("gateway");
    if !bring_back || !state.retention.retained || state.file.is_none() {
        return forget_now(state, ResumeCause::Reconnect, &gateway, false);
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
            gateway,
            S::from_static("kept"),
            S::from_static("resumed"),
        ),
    )
}

fn restore_failed<S: RecordText>(state: &RecordState<S>) -> Step<S> {
    let gateway = S::from_static("gateway");
    if matches!(
        &state.pending,
        Some(ResumePending::Forget {
            cause: ResumeCause::Person,
            ..
        })
    ) {
        return drop_file_keep_pending(state, ResumeCause::Reconnect, &gateway, false);
    }
    forget_now(state, ResumeCause::Reconnect, &gateway, false)
}

fn forget_saved<S: RecordText>(state: &RecordState<S>, initiator: &S) -> Step<S> {
    let Some(file) = &state.file else {
        return same(state);
    };
    if matches!(state.pending, Some(ResumePending::Forget { .. })) {
        return drop_file_keep_pending(state, ResumeCause::Person, initiator, true);
    }
    forget_at(state, file.generation, ResumeCause::Person, initiator, true)
}

fn reconcile<S: RecordText>(state: &RecordState<S>) -> Step<S> {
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

fn reconcile_save<S: RecordText>(state: &RecordState<S>, generation: u64) -> Step<S> {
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
            S::from_static("program"),
            S::from_static("absent"),
            S::from_static("saved"),
        ),
    )
}

fn forget_at<S: RecordText>(
    state: &RecordState<S>,
    generation: u64,
    cause: ResumeCause,
    initiator: &S,
    drop_memory: bool,
) -> Step<S> {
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

fn forget_now<S: RecordText>(
    state: &RecordState<S>,
    cause: ResumeCause,
    initiator: &S,
    drop_memory: bool,
) -> Step<S> {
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
        audit(
            ResumeFact::Forget,
            cause,
            initiator.clone(),
            S::from_static("saved"),
            S::from_static("gone"),
        ),
    ];
    if drop_memory && state.row.is_some() {
        if let Some(row) = forgotten.row.as_mut() {
            row.saved_memory = false;
        }
        effects.push(Effect::DropSavedMemory);
    }
    next(forgotten, effects)
}

fn clear_pending<S: RecordText>(
    state: &RecordState<S>,
    audit_effect: Option<Effect<S>>,
    drop_memory: bool,
) -> Step<S> {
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

fn show_title<S: RecordText>(state: &RecordState<S>, title: &S) -> Step<S> {
    let Some(row) = &state.row else {
        return same(state);
    };
    if row.title == *title {
        return same(state);
    }
    let mut shown = state.clone();
    if let Some(row) = shown.row.as_mut() {
        row.title = title.clone();
    }
    next(shown, vec![Effect::ShowTitle(title.clone())])
}

fn audit<S>(fact: ResumeFact, cause: ResumeCause, initiator: S, before: S, after: S) -> Effect<S> {
    Effect::Audit {
        fact,
        cause,
        initiator,
        before,
        after,
    }
}

#[cfg(test)]
#[path = "record_tests.rs"]
mod tests;
