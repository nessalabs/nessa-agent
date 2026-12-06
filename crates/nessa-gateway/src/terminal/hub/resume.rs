//! The hub's side of keeping programs across restarts (OSC 7577): the
//! token a new terminal is given, the records its engine reports, the
//! person's settings and kept programs, and the start that opens kept
//! terminals again.
//!
//! ```text
//! program ── OSC 7577 (mac with the token) ──▶ engine: ResumeTracker ── Saved/Forget ──▶ hub ──▶ store (0600 files)
//! gateway start ── resume_saved ──▶ store ── allowed by the rules? ──▶ open(reopen: same id, title) ──▶ shell runs env -- argv
//! gateway stop  ── freeze ──▶ nothing kept is forgotten while every terminal ends
//! ```
use super::*;

pub(super) fn actor(owner: &TerminalOwner) -> String {
    format!("{}:{}", owner.organization, owner.principal)
}

pub(super) fn evidence(
    at_ms: u64,
    fact: ResumeFact,
    target: &str,
    before: &str,
    after: &str,
    cause: ResumeCause,
    initiator: &str,
) -> ResumeAudit {
    ResumeAudit {
        at_ms,
        fact,
        target: target.to_owned(),
        before: before.to_owned(),
        after: after.to_owned(),
        cause,
        initiator: initiator.to_owned(),
    }
}

/// Why a kept terminal is not opened again.
#[derive(Debug)]
enum Skip {
    Off,
    OtherAccount,
    StartedOnce,
    NotAllowed,
    FolderGone,
    Unstartable,
}

impl TerminalHub {
    /// A token for a terminal about to start, when resume is on. None as
    /// root: a program run as root would be brought back as root.
    pub(super) fn resume_token(&self) -> Option<String> {
        let resume = self.resume.as_ref()?;
        (resume.settings().enabled && resume.processes.own_uid() != 0).then(new_token)
    }

    /// The record kept for `id` as it would be written now.
    pub(super) fn saved_terminal(&self, id: &str) -> Option<SavedTerminal> {
        let hub = self.lock();
        let live = hub.terminals.iter().find(|live| live.entry.id == id)?;
        let record = live.saved.clone()?;
        Some(SavedTerminal {
            id: live.entry.id.clone(),
            request_id: live.entry.request_id.clone(),
            title: live.entry.title.clone(),
            organization: live.owner.organization.clone(),
            principal: live.owner.principal.clone(),
            channel_id: live.entry.channel_id.clone(),
            conversation_id: live.entry.conversation_id.clone(),
            folder: live.entry.folder.clone(),
            kind: match &live.entry.kind {
                TerminalKind::Shell => SavedKind::Shell,
                TerminalKind::Run { command } => SavedKind::Run {
                    command: command.clone(),
                },
            },
            cols: live.size.cols,
            rows: live.size.rows,
            record,
            generation: self
                .resume
                .as_ref()
                .map(|resume| resume.generation_of(&live.entry.id))
                .unwrap_or(0),
        })
    }

    /// The engine took or dropped `terminal`'s record.
    pub(super) fn resume_changed(&self, terminal: &str, change: ResumeChange) {
        let Some(resume) = &self.resume else {
            return;
        };
        // Checked under the write lock `freeze` takes, so a change that
        // passed the check cannot land after the freeze.
        let _writing = resume.writing();
        if resume.frozen.load(Ordering::Acquire) {
            return;
        }
        let now = self.clock.now_ms();
        let command = {
            let mut hub = self.lock();
            let Some(live) = hub
                .terminals
                .iter_mut()
                .find(|live| live.entry.id == terminal)
            else {
                return;
            };
            let command = match &change {
                ResumeChange::Saved(record) => {
                    if !resume.settings().enabled || resume.suppress.load(Ordering::Acquire) {
                        return;
                    }
                    live.saved = Some(SavedRecord {
                        pid: record.pid,
                        started: record.started,
                        uid: record.uid,
                        argv: record.argv.clone(),
                        cwd: record.cwd.clone(),
                        owner_cwd: record.owner_cwd.clone(),
                        time: record.time,
                        saved_at_ms: now,
                        resumed: false,
                    });
                    Some(display_command(&record.argv))
                }
                ResumeChange::Forget => {
                    live.saved = None;
                    None
                }
            };
            if live.entry.resume_command != command {
                live.entry.resume_command = command.clone();
                let owner = live.owner.clone();
                self.announce(&mut hub, &owner);
            }
            command
        };
        match command {
            Some(_) => {
                if let Some(saved) = self.saved_terminal(terminal) {
                    let generation = saved.generation;
                    match resume.commit_or_gap(
                        terminal,
                        ResumeWrite {
                            settings: None,
                            save: vec![saved.clone()],
                            remove: Vec::new(),
                            audits: vec![evidence(
                                now,
                                ResumeFact::Saved,
                                terminal,
                                "absent",
                                "saved",
                                ResumeCause::Helper,
                                "program",
                            )],
                        },
                        RecordGap::Save { generation },
                    ) {
                        Ok(()) => tracing::info!(
                            target: "nessa::terminal",
                            terminal = %terminal,
                            program = %saved.record.argv.first().map(String::as_str).unwrap_or(""),
                            "terminal program will be kept across restarts"
                        ),
                        Err(error) => tracing::warn!(
                            target: "nessa::terminal",
                            terminal = %terminal,
                            %error,
                            "resume record not kept"
                        ),
                    }
                }
            }
            None => {
                let generation = resume.generation_of(terminal);
                if resume.gap_open(terminal, |gap| matches!(gap, RecordGap::Forget { .. })) {
                    return;
                }
                let still_saved = resume
                    .store
                    .saved()
                    .iter()
                    .any(|saved| saved.id == terminal);
                if !still_saved {
                    return;
                }
                if resume
                    .stored_generation(terminal)
                    .is_some_and(|file| !forget_still_applies(file, generation))
                {
                    return;
                }
                let _ = resume.forget_generation(
                    terminal,
                    generation,
                    evidence(
                        now,
                        ResumeFact::Forget,
                        terminal,
                        "saved",
                        "gone",
                        ResumeCause::Helper,
                        "program",
                    ),
                );
            }
        }
    }

    /// The gateway is stopping: every terminal is about to end with it, and
    /// none of that is the person ending a program, so nothing kept goes.
    pub fn freeze(&self) {
        if let Some(resume) = &self.resume {
            let _writing = resume.writing();
            resume.frozen.store(true, Ordering::Release);
        }
    }

    /// For tests: the next settings update waits after it holds the settings
    /// lock and has read whether resume was on.
    #[cfg(test)]
    pub(crate) fn arm_settings_hold(&self) -> Arc<SettingsHold> {
        let hold = SettingsHold::new();
        *self
            .resume
            .as_ref()
            .expect("resume is set")
            .settings_hold
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Arc::clone(&hold));
        hold
    }

    #[cfg(test)]
    fn pause_settings_update(&self, resume: &Resume) {
        let hold = resume
            .settings_hold
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        let Some(hold) = hold else {
            return;
        };
        {
            let mut entered = hold
                .entered
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *entered = true;
            hold.entered_wake.notify_all();
        }
        let mut release = hold
            .release
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        while !*release {
            release = hold
                .release_wake
                .wait(release)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }

    /// For tests: hold the write lock `freeze` takes, so a change can be made
    /// to wait on it while the freeze lands.
    #[cfg(test)]
    pub(crate) fn hold_resume_writes(&self) -> std::sync::MutexGuard<'_, ()> {
        self.resume.as_ref().expect("resume is set").writing()
    }

    /// For tests: what `freeze` does once it holds the write lock.
    #[cfg(test)]
    pub(crate) fn mark_frozen(&self) {
        if let Some(resume) = &self.resume {
            resume.frozen.store(true, Ordering::Release);
        }
    }

    /// The person's resume settings; `None` on a gateway that keeps none.
    pub fn resume_settings(&self) -> Option<ResumeSettings> {
        self.resume.as_ref().map(Resume::settings)
    }

    /// Keep `settings` and answer what is kept. Turning resume off tells the
    /// helper to stop saving, then commits the settings and the file removals.
    /// The helper's saved records are forgotten only after that commit. A
    /// refusal or a failed commit leaves the records and the files as they were.
    pub fn set_resume_settings(
        &self,
        initiator: &TerminalOwner,
        settings: ResumeSettings,
    ) -> Result<ResumeSettings, ResumeSettingsError> {
        let resume = self
            .resume
            .as_ref()
            .ok_or(ResumeSettingsError::Unavailable)?;
        let settings = settings.checked().map_err(ResumeSettingsError::Invalid)?;
        let _syncing = resume.syncing();
        let was = resume.settings();
        #[cfg(test)]
        self.pause_settings_update(resume);
        tracing::info!(
            target: "nessa::terminal",
            enabled = settings.enabled,
            rules = settings.rules.len(),
            "terminal resume settings changed"
        );
        let tell =
            settings.enabled != was.enabled || resume.retention_dirty.load(Ordering::Acquire);
        if tell {
            if let Some(engine) = &self.engine {
                if let Err(error) = engine.set_retention(settings.enabled) {
                    if matches!(error, TerminalError::Unknown) {
                        resume.retention_dirty.store(true, Ordering::Release);
                        return Err(ResumeSettingsError::Unknown);
                    }
                    return Err(ResumeSettingsError::Rejected);
                }
            }
        }
        let outcome = {
            let _writing = resume.writing();
            let files: Vec<String> = if was.enabled && !settings.enabled {
                resume
                    .store
                    .saved()
                    .into_iter()
                    .map(|saved| saved.id)
                    .collect()
            } else {
                Vec::new()
            };
            let mut remove = files.clone();
            if was.enabled && !settings.enabled {
                for id in self
                    .lock()
                    .terminals
                    .iter()
                    .filter_map(|live| live.saved.as_ref().map(|_| live.entry.id.clone()))
                {
                    if !remove.iter().any(|held| held == &id) {
                        remove.push(id);
                    }
                }
                for (id, gap) in resume.gaps_snapshot() {
                    if matches!(gap, RecordGap::Save { .. })
                        && !remove.iter().any(|held| held == &id)
                    {
                        remove.push(id);
                    }
                }
            }
            match resume.store.commit(&ResumeWrite {
                settings: Some(settings.clone()),
                save: Vec::new(),
                remove: files.clone(),
                audits: {
                    let who = actor(initiator);
                    let at_ms = self.clock.now_ms();
                    let mut audits = vec![evidence(
                        at_ms,
                        ResumeFact::Settings,
                        "gateway",
                        if was.enabled { "on" } else { "off" },
                        if settings.enabled { "on" } else { "off" },
                        ResumeCause::Person,
                        &who,
                    )];
                    if was.enabled && !settings.enabled {
                        for id in &files {
                            audits.push(evidence(
                                at_ms,
                                ResumeFact::Forget,
                                id,
                                "saved",
                                "gone",
                                ResumeCause::Person,
                                &who,
                            ));
                        }
                    }
                    audits
                },
            }) {
                Ok(()) => {
                    if let Ok(mut held) = resume.settings.lock() {
                        *held = settings.clone();
                    }
                    self.clear_saved_rows(&remove);
                    for id in &remove {
                        resume.record_gone(id);
                    }
                    Ok(remove)
                }
                Err(error) => Err(error),
            }
        };
        let removed = match outcome {
            Ok(removed) => removed,
            Err(error) => {
                if tell && was.enabled != settings.enabled {
                    if let Some(engine) = &self.engine {
                        if engine.set_retention(was.enabled).is_err() {
                            resume.retention_dirty.store(true, Ordering::Release);
                        }
                    }
                }
                return Err(ResumeSettingsError::Storage(error));
            }
        };
        if !settings.enabled {
            if let Some(engine) = &self.engine {
                let mut ids = removed;
                if let Some(sessions) = engine.inventory() {
                    for session in sessions {
                        if matches!(
                            session.resume,
                            crate::terminal::ipc::InventoryResume::Saved { .. }
                        ) && !ids.iter().any(|id| id == &session.id)
                        {
                            ids.push(session.id);
                        }
                    }
                }
                self.forget_recorded(
                    engine.as_ref(),
                    &ids,
                    ResumeCause::Person,
                    &actor(initiator),
                );
            }
        }
        resume.retention_dirty.store(false, Ordering::Release);
        if !settings.enabled {
            resume.suppress.store(false, Ordering::Release);
        }
        Ok(settings)
    }

    fn forget_recorded(
        &self,
        engine: &dyn TerminalEngine,
        ids: &[String],
        cause: ResumeCause,
        initiator: &str,
    ) {
        let Some(resume) = &self.resume else {
            return;
        };
        for id in ids {
            if engine.forget_resume(id, None).is_err() {
                resume.note_gap(
                    id,
                    RecordGap::Forget {
                        generation: resume.generation_of(id),
                        cause,
                        initiator: initiator.to_owned(),
                    },
                );
            }
        }
    }

    fn clear_saved_rows(&self, ids: &[String]) {
        if ids.is_empty() {
            return;
        }
        let mut owners = Vec::new();
        let mut hub = self.lock();
        for id in ids {
            let Some(live) = hub.terminals.iter_mut().find(|live| live.entry.id == *id) else {
                continue;
            };
            live.saved = None;
            if live.entry.resume_command.take().is_some() {
                owners.push(live.owner.clone());
            }
        }
        owners.dedup();
        for owner in owners {
            self.announce(&mut hub, &owner);
        }
    }

    fn drop_saved(&self, resume: &Resume, live_stay: bool) {
        let saved: Vec<String> = resume
            .store
            .saved()
            .into_iter()
            .map(|saved| saved.id)
            .collect();
        let mut remove = Vec::new();
        for id in saved {
            let live = self
                .lock()
                .terminals
                .iter()
                .any(|live| live.entry.id == id && live.entry.ended.is_none());
            if live_stay && live {
                continue;
            }
            remove.push(id);
        }
        let _writing = resume.writing();
        let mut owners = Vec::new();
        let mut hub = self.lock();
        for id in &remove {
            if resume
                .forget(
                    id,
                    evidence(
                        self.clock.now_ms(),
                        ResumeFact::Forget,
                        id,
                        "saved",
                        "gone",
                        ResumeCause::Reconnect,
                        "gateway",
                    ),
                )
                .is_err()
            {
                continue;
            }
            let Some(live) = hub.terminals.iter_mut().find(|live| live.entry.id == *id) else {
                continue;
            };
            live.saved = None;
            if live.entry.resume_command.take().is_some() {
                owners.push(live.owner.clone());
            }
        }
        owners.dedup();
        for owner in owners {
            self.announce(&mut hub, &owner);
        }
    }

    pub(super) fn sync_retention_after_inventory(self: &Arc<Self>) {
        if self.resume.is_none() {
            return;
        }
        if std::thread::current().name() == Some("terminal-helper-read") {
            let hub = Arc::clone(self);
            std::thread::spawn(move || hub.reconcile_after_inventory());
        } else {
            self.reconcile_after_inventory();
        }
    }

    fn reconcile_after_inventory(&self) {
        self.reconcile_retention();
        self.reconcile_records();
    }

    fn reconcile_records(&self) {
        let Some(resume) = &self.resume else {
            return;
        };
        for (id, gap) in resume.gaps_snapshot() {
            match gap {
                RecordGap::Forget {
                    generation,
                    cause,
                    initiator,
                } => self.reconcile_forget(&id, generation, cause, &initiator),
                RecordGap::Title { generation } => self.reconcile_title(&id, generation),
                RecordGap::Save { generation } => self.reconcile_save(&id, generation),
            }
        }
    }

    fn reconcile_forget(&self, id: &str, generation: u64, cause: ResumeCause, initiator: &str) {
        let Some(resume) = &self.resume else {
            return;
        };
        {
            let _writing = resume.writing();
            if !resume.gap_open(id, |gap| {
                matches!(gap, RecordGap::Forget { generation: owed, .. } if *owed == generation)
            }) {
                return;
            }
        }
        if let Some(engine) = &self.engine {
            if engine.forget_resume(id, Some(generation)).is_err() {
                return;
            }
        }
        let _writing = resume.writing();
        if !resume.gap_open(
            id,
            |gap| matches!(gap, RecordGap::Forget { generation: owed, .. } if *owed == generation),
        ) {
            return;
        }
        let _ = resume.forget_generation(
            id,
            generation,
            evidence(
                self.clock.now_ms(),
                ResumeFact::Forget,
                id,
                "saved",
                "gone",
                cause,
                initiator,
            ),
        );
    }

    fn reconcile_save(&self, id: &str, generation: u64) {
        let Some(resume) = &self.resume else {
            return;
        };
        if resume
            .stored_generation(id)
            .is_some_and(|file| !save_still_applies(file, generation))
        {
            resume.clear_gaps(
                id,
                |gap| matches!(gap, RecordGap::Save { generation: owed } if *owed == generation),
            );
            return;
        }
        let Some(mut saved) = self.saved_terminal(id) else {
            return;
        };
        saved.generation = generation;
        let _writing = resume.writing();
        if !resume.gap_open(
            id,
            |gap| matches!(gap, RecordGap::Save { generation: owed } if *owed == generation),
        ) {
            return;
        }
        let _ = resume.commit_or_gap(
            id,
            ResumeWrite {
                settings: None,
                save: vec![saved],
                remove: Vec::new(),
                audits: vec![evidence(
                    self.clock.now_ms(),
                    ResumeFact::Saved,
                    id,
                    "absent",
                    "saved",
                    ResumeCause::Helper,
                    "program",
                )],
            },
            RecordGap::Save { generation },
        );
    }

    fn reconcile_title(&self, id: &str, generation: u64) {
        let Some(resume) = &self.resume else {
            return;
        };
        let Some(engine) = &self.engine else {
            return;
        };
        #[cfg(test)]
        if let Some(hook) = self
            .before_title_reconcile
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
        {
            hook();
        }
        let id = id.to_owned();
        self.with_terminal_tx(&id, || {
            if !resume.gap_open(
                &id,
                |gap| matches!(gap, RecordGap::Title { generation: owed } if *owed == generation),
            ) {
                return;
            }
            let Some(saved) = resume
                .store
                .saved()
                .into_iter()
                .find(|saved| saved.id == id)
            else {
                resume.clear_gaps(&id, |gap| {
                    matches!(gap, RecordGap::Title { generation: owed } if *owed == generation)
                });
                return;
            };
            if saved.generation != generation {
                resume.clear_gaps(&id, |gap| {
                    matches!(gap, RecordGap::Title { generation: owed } if *owed == generation)
                });
                return;
            }
            if engine.rename_session(&id, &saved.title).is_err() {
                return;
            }
            let unchanged = resume
                .store
                .saved()
                .into_iter()
                .find(|held| held.id == id)
                .is_some_and(|held| held.title == saved.title && held.generation == generation);
            if unchanged {
                resume.clear_gaps(&id, |gap| {
                    matches!(gap, RecordGap::Title { generation: owed } if *owed == generation)
                });
            }
        });
    }

    /// Tell the helper the stored retention, on or off, and forget files only
    /// after it accepts off. Runs after inventory, including when settings are on.
    fn reconcile_retention(&self) {
        let Some(resume) = &self.resume else {
            return;
        };
        let _syncing = resume.syncing();
        let desired = resume.settings().enabled;
        let Some(engine) = &self.engine else {
            return;
        };
        match engine.set_retention(desired) {
            Ok(()) => {
                resume.retention_dirty.store(false, Ordering::Release);
                if !desired {
                    resume.suppress.store(false, Ordering::Release);
                    self.drop_saved(resume, false);
                    let saved = engine
                        .inventory()
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|session| {
                            matches!(
                                session.resume,
                                crate::terminal::ipc::InventoryResume::Saved { .. }
                            )
                        })
                        .map(|session| session.id)
                        .collect::<Vec<_>>();
                    self.forget_recorded(
                        engine.as_ref(),
                        &saved,
                        ResumeCause::Reconnect,
                        "gateway",
                    );
                }
            }
            Err(_) => {
                resume.retention_dirty.store(true, Ordering::Release);
            }
        }
    }

    /// `owner`'s kept programs, oldest first, and whether each comes back.
    pub fn saved_programs(&self, owner: &TerminalOwner) -> Vec<SavedProgram> {
        let Some(resume) = &self.resume else {
            return Vec::new();
        };
        let settings = resume.settings();
        let own_uid = resume.processes.own_uid();
        let hub = self.lock();
        resume
            .store
            .saved()
            .into_iter()
            .filter(|saved| {
                saved.organization == owner.organization && saved.principal == owner.principal
            })
            .map(|saved| SavedProgram {
                comes_back: decide(&settings, own_uid, &saved).is_ok(),
                open: hub
                    .terminals
                    .iter()
                    .any(|live| live.entry.id == saved.id && live.entry.ended.is_none()),
                command: display_command(&saved.record.argv),
                folder: saved.record.folder().map(str::to_owned),
                terminal_id: saved.id,
                title: saved.title,
                saved_at_ms: saved.record.saved_at_ms,
            })
            .collect()
    }

    /// Forget one of `owner`'s kept programs; it does not come back.
    pub fn forget_saved(&self, owner: &TerminalOwner, id: &str) -> Result<(), TerminalError> {
        self.with_terminal_tx(id, || self.forget_saved_in(owner, id))
    }

    fn forget_saved_in(&self, owner: &TerminalOwner, id: &str) -> Result<(), TerminalError> {
        let resume = self.resume.as_ref().ok_or(TerminalError::Unavailable)?;
        let acked = {
            let _writing = resume.writing();
            let held = resume.store.saved().into_iter().any(|saved| {
                saved.id == id
                    && saved.organization == owner.organization
                    && saved.principal == owner.principal
            });
            if !held {
                return Err(TerminalError::NotFound);
            }
            resume.generation_of(id)
        };
        let live = self
            .lock()
            .terminals
            .iter()
            .any(|live| live.entry.id == id && live.entry.ended.is_none());
        if live {
            if let Some(engine) = &self.engine {
                engine.forget_resume(id, Some(acked))?;
            }
        }
        let _writing = resume.writing();
        if resume.generation_of(id) > acked {
            return Ok(());
        }
        resume
            .forget(
                id,
                evidence(
                    self.clock.now_ms(),
                    ResumeFact::Forget,
                    id,
                    "saved",
                    "gone",
                    ResumeCause::Person,
                    &actor(owner),
                ),
            )
            .map_err(TerminalError::Storage)?;
        let mut hub = self.lock();
        if let Some(live) = hub.terminals.iter_mut().find(|live| live.entry.id == id) {
            live.saved = None;
            if live.entry.resume_command.take().is_some() {
                let owner = live.owner.clone();
                self.announce(&mut hub, &owner);
            }
        }
        Ok(())
    }

    /// Open every kept terminal the settings allow again, by its old id and
    /// name, running its command; forget the rest. Called once, as the
    /// gateway starts. Answers how many came back.
    pub fn resume_saved(&self, host: &dyn TerminalHost) -> usize {
        let Some(resume) = &self.resume else {
            return 0;
        };
        let ids: Vec<String> = resume
            .store
            .saved()
            .into_iter()
            .map(|saved| saved.id)
            .collect();
        #[cfg(test)]
        if let Some(window) = resume
            .resume_window
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
        {
            window();
        }
        ids.into_iter()
            .map(|id| self.admit_restored(host, &id))
            .sum()
    }

    /// Re-read one saved record and launch it without letting a forget or a
    /// settings change commit between those two steps.
    fn admit_restored(&self, host: &dyn TerminalHost, id: &str) -> usize {
        let Some(resume) = &self.resume else {
            return 0;
        };
        self.with_terminal_tx(id, || {
            let _retention = resume.syncing();
            let Some((request, shell, marked)) = self.restore_current(host, id) else {
                return 0;
            };
            #[cfg(test)]
            if let Some(window) = resume
                .admission_window
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .take()
            {
                window();
            }
            match self.open(request, shell) {
                Err(TerminalError::Unavailable) => 0,
                Ok(entry) => {
                    tracing::info!(
                        target: "nessa::terminal",
                        terminal = %entry.id,
                        principal = %marked.principal,
                        program = %marked.record.argv.first().map(String::as_str).unwrap_or(""),
                        "terminal program resumed after restart"
                    );
                    1
                }
                Err(error) => {
                    tracing::warn!(target: "nessa::terminal", terminal = %id, ?error, "kept terminal program did not start");
                    let _writing = resume.writing();
                    let _ = resume.forget(
                        id,
                        evidence(
                            self.clock.now_ms(),
                            ResumeFact::Forget,
                            id,
                            "saved",
                            "gone",
                            ResumeCause::Reconnect,
                            "gateway",
                        ),
                    );
                    0
                }
            }
        })
    }

    /// For a test: run `window` after the saved ids are listed and before
    /// each record is read again under the writing lock.
    #[cfg(test)]
    pub(crate) fn arm_resume_window(&self, window: impl FnOnce() + Send + 'static) {
        let resume = self.resume.as_ref().expect("resume is set");
        *resume
            .resume_window
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Box::new(window));
    }

    /// For a test: run `window` after one record is re-read and before its
    /// command is launched. The admission still holds the terminal
    /// transaction and the retention lock.
    #[cfg(test)]
    pub(crate) fn arm_admission_window(&self, window: impl FnOnce() + Send + 'static) {
        let resume = self.resume.as_ref().expect("resume is set");
        *resume
            .admission_window
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Box::new(window));
    }

    fn restore_current(
        &self,
        host: &dyn TerminalHost,
        id: &str,
    ) -> Option<(OpenRequest, std::path::PathBuf, SavedTerminal)> {
        let resume = self.resume.as_ref()?;
        let _writing = resume.writing();
        let saved = resume
            .store
            .saved()
            .into_iter()
            .find(|saved| saved.id == id)?;
        if self.lock().omitted.contains(&saved.id) {
            return None;
        }
        let ended = {
            let hub = self.lock();
            hub.terminals
                .iter()
                .find(|live| live.entry.id == saved.id)
                .map(|live| live.entry.ended.is_some())
        };
        if let Some(ended) = ended {
            if ended {
                let _ = resume.forget(
                    &saved.id,
                    evidence(
                        self.clock.now_ms(),
                        ResumeFact::Forget,
                        &saved.id,
                        "saved",
                        "gone",
                        ResumeCause::Reconnect,
                        "gateway",
                    ),
                );
            }
            return None;
        }
        let settings = resume.settings();
        let own_uid = resume.processes.own_uid();
        let shell = host.login_shell();
        let planned = decide(&settings, own_uid, &saved).and_then(|()| plan(&saved, host, &shell));
        let (folder, start) = match planned {
            Ok(planned) => planned,
            Err(skip) => {
                tracing::info!(
                    target: "nessa::terminal",
                    terminal = %saved.id,
                    reason = ?skip,
                    "kept terminal program not resumed"
                );
                let _ = resume.forget(
                    &saved.id,
                    evidence(
                        self.clock.now_ms(),
                        ResumeFact::Forget,
                        &saved.id,
                        "saved",
                        "gone",
                        ResumeCause::Reconnect,
                        "gateway",
                    ),
                );
                return None;
            }
        };
        let mut marked = saved.clone();
        marked.record.resumed = true;
        marked.generation = 0;
        resume.adopt_revision(&saved.id, 0);
        if let Err(error) = resume.store.commit(&ResumeWrite {
            settings: None,
            save: vec![marked.clone()],
            remove: Vec::new(),
            audits: vec![evidence(
                self.clock.now_ms(),
                ResumeFact::Saved,
                &saved.id,
                "kept",
                "resumed",
                ResumeCause::Reconnect,
                "gateway",
            )],
        }) {
            tracing::warn!(target: "nessa::terminal", terminal = %saved.id, %error, "kept terminal not marked; not resumed");
            let _ = resume.forget(
                &saved.id,
                evidence(
                    self.clock.now_ms(),
                    ResumeFact::Forget,
                    &saved.id,
                    "saved",
                    "gone",
                    ResumeCause::Reconnect,
                    "gateway",
                ),
            );
            return None;
        }
        resume.keep(&saved.id);
        let request = OpenRequest {
            owner: TerminalOwner {
                organization: saved.organization.clone(),
                principal: saved.principal.clone(),
            },
            request_id: saved.request_id.clone(),
            channel_id: saved.channel_id.clone(),
            conversation_id: saved.conversation_id.clone(),
            folder,
            runs_on: "here".into(),
            kind: match &saved.kind {
                SavedKind::Shell => TerminalKind::Shell,
                SavedKind::Run { command } => TerminalKind::Run {
                    command: command.clone(),
                },
            },
            size: GridSize::new(u64::from(saved.cols), u64::from(saved.rows))
                .unwrap_or(GridSize { cols: 80, rows: 24 }),
            reopen: Some(Reopened {
                id: saved.id.clone(),
                title: saved.title.clone(),
                start,
                saved: marked.record.clone(),
            }),
        };
        Some((request, shell, marked))
    }
}

/// Whether the settings let `saved` come back on this account.
fn decide(settings: &ResumeSettings, own_uid: u32, saved: &SavedTerminal) -> Result<(), Skip> {
    if !settings.enabled {
        return Err(Skip::Off);
    }
    if saved.record.uid != own_uid || own_uid == 0 {
        return Err(Skip::OtherAccount);
    }
    if saved.record.resumed {
        return Err(Skip::StartedOnce);
    }
    if !settings.allows(&saved.record.argv, saved.record.folder()) {
        return Err(Skip::NotAllowed);
    }
    Ok(())
}

/// Where a kept terminal opens and what it runs. A folder the program named
/// that is gone means it does not come back; one the system saw that is
/// gone falls back to the terminal's own folder.
fn plan(
    saved: &SavedTerminal,
    host: &dyn TerminalHost,
    shell: &std::path::Path,
) -> Result<(std::path::PathBuf, ResumeStart), Skip> {
    let folder = host
        .folder(std::path::Path::new(&saved.folder))
        .ok_or(Skip::FolderGone)?;
    let cwd = match (&saved.record.cwd, &saved.record.owner_cwd) {
        (Some(cwd), _) => host
            .folder(std::path::Path::new(cwd))
            .ok_or(Skip::FolderGone)?,
        (None, Some(cwd)) => host
            .folder(std::path::Path::new(cwd))
            .unwrap_or_else(|| folder.clone()),
        (None, None) => folder.clone(),
    };
    let start = ResumeStart {
        argv: saved.record.argv.clone(),
        cwd,
    };
    start.shell_arguments(shell).ok_or(Skip::Unstartable)?;
    Ok((folder, start))
}
