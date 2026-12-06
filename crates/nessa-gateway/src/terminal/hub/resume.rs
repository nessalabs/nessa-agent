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
use std::collections::HashMap;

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
    /// `generation` is the helper revision this commit stores. `None` keeps
    /// the generation already on the file.
    pub(super) fn saved_terminal(
        &self,
        id: &str,
        generation: Option<u64>,
    ) -> Option<SavedTerminal> {
        let hub = self.lock();
        let live = hub.terminals.iter().find(|live| live.entry.id == id)?;
        let record = live.saved.clone()?;
        let generation = generation.unwrap_or_else(|| {
            self.resume
                .as_ref()
                .and_then(|resume| resume.file_generation(&live.entry.id))
                .unwrap_or(0)
        });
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
            generation,
        })
    }

    /// The engine took or dropped `terminal`'s record at `revision`.
    pub(super) fn resume_changed(&self, terminal: &str, change: ResumeChange, revision: u64) {
        let Some(resume) = &self.resume else {
            return;
        };
        // The same lock `freeze` takes, so a change that passed the check
        // cannot land after the freeze.
        let _hold = resume.hold();
        if resume.frozen() {
            return;
        }
        let now = self.clock.now_ms();
        // A save is stored only when the committed phase is On. One that
        // arrives earlier stays on the helper record; the next inventory
        // commits it once the phase is On.
        if matches!(change, ResumeChange::Saved(_)) && !resume.stores_saves() {
            return;
        }
        let keeping = match &change {
            ResumeChange::Saved(record) => Some(SavedRecord {
                pid: record.pid,
                started: record.started,
                uid: record.uid,
                argv: record.argv.clone(),
                cwd: record.cwd.clone(),
                owner_cwd: record.owner_cwd.clone(),
                time: record.time,
                saved_at_ms: now,
                resumed: false,
            }),
            ResumeChange::Forget => None,
        };
        if let Some(record) = &keeping {
            let mut hub = self.lock();
            let Some(live) = hub
                .terminals
                .iter_mut()
                .find(|live| live.entry.id == terminal)
            else {
                return;
            };
            live.saved = Some(record.clone());
            let command = Some(display_command(&record.argv));
            if live.entry.resume_command != command {
                live.entry.resume_command = command;
                let owner = live.owner.clone();
                self.announce(&mut hub, &owner);
            }
        }
        match keeping {
            Some(_) => {
                let Some(saved) = self.saved_terminal(terminal, Some(revision)) else {
                    return;
                };
                let pending = resume.pending_for_save(terminal, revision, false);
                match resume.commit(ResumeWrite {
                    settings: None,
                    phase: None,
                    pending: Some(pending),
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
                }) {
                    Ok(()) => tracing::info!(
                        target: "nessa::terminal",
                        terminal = %terminal,
                        program = %saved.record.argv.first().map(String::as_str).unwrap_or(""),
                        "terminal program will be kept across restarts"
                    ),
                    Err(error) => {
                        // The commit wrote nothing, including the mirror.
                        let mut hub = self.lock();
                        if let Some(live) = hub
                            .terminals
                            .iter_mut()
                            .find(|live| live.entry.id == terminal)
                        {
                            live.saved = None;
                            live.entry.resume_command = None;
                        }
                        tracing::warn!(
                            target: "nessa::terminal",
                            terminal = %terminal,
                            %error,
                            "resume record not kept"
                        );
                    }
                }
            }
            None => {
                if matches!(
                    resume.pending_of(terminal),
                    Some(ResumePending::Forget { .. })
                ) {
                    return;
                }
                let Some(file) = resume.file_generation(terminal) else {
                    return;
                };
                if !forget_still_applies(file, revision) {
                    return;
                }
                let removed = resume
                    .forget_generation(
                        terminal,
                        revision,
                        evidence(
                            now,
                            ResumeFact::Forget,
                            terminal,
                            "saved",
                            "gone",
                            ResumeCause::Helper,
                            "program",
                        ),
                    )
                    .is_ok();
                if !removed {
                    return;
                }
                let mut hub = self.lock();
                if let Some(live) = hub
                    .terminals
                    .iter_mut()
                    .find(|live| live.entry.id == terminal)
                {
                    live.saved = None;
                    if live.entry.resume_command.take().is_some() {
                        let owner = live.owner.clone();
                        self.announce(&mut hub, &owner);
                    }
                }
            }
        }
    }

    /// The gateway is stopping: every terminal is about to end with it, and
    /// none of that is the person ending a program, so nothing kept goes.
    pub fn freeze(&self) {
        if let Some(resume) = &self.resume {
            let _hold = resume.hold();
            resume.set_frozen(true);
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
    pub(crate) fn hold_resume_writes(&self) -> ResumeHold<'_> {
        self.resume.as_ref().expect("resume is set").hold()
    }

    /// For tests: what `freeze` does once it holds the lock.
    #[cfg(test)]
    pub(crate) fn mark_frozen(&self) {
        if let Some(resume) = &self.resume {
            let _hold = resume.hold();
            resume.set_frozen(true);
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
        let requested = settings.checked().map_err(ResumeSettingsError::Invalid)?;
        let _hold = resume.hold();
        #[cfg(test)]
        self.pause_settings_update(resume);
        let was = resume.settings();
        tracing::info!(
            target: "nessa::terminal",
            enabled = requested.enabled,
            rules = requested.rules.len(),
            "terminal resume settings changed"
        );
        let phase = resume.phase();
        let bit_changes = requested.enabled != was.enabled;
        let retrying = matches!(phase, ResumePhase::Reconciling { .. });
        if !bit_changes && !retrying {
            let mut kept = requested.clone();
            kept.enabled = was.enabled;
            resume
                .commit(ResumeWrite {
                    settings: Some(kept.clone()),
                    phase: None,
                    pending: None,
                    save: Vec::new(),
                    remove: Vec::new(),
                    audits: vec![evidence(
                        self.clock.now_ms(),
                        ResumeFact::Settings,
                        "gateway",
                        if was.enabled { "on" } else { "off" },
                        if was.enabled { "on" } else { "off" },
                        ResumeCause::Person,
                        &actor(initiator),
                    )],
                })
                .map_err(ResumeSettingsError::Storage)?;
            return Ok(kept);
        }
        let toward_on = if bit_changes {
            requested.enabled
        } else if let ResumePhase::Reconciling { toward_on, .. } = phase {
            toward_on
        } else {
            requested.enabled
        };
        let left = match &phase {
            ResumePhase::Reconciling { left, .. } => *left,
            ResumePhase::On => LeftPhase::On,
            ResumePhase::Off => LeftPhase::Off,
            ResumePhase::Starting => LeftPhase::Starting,
        };
        let who = actor(initiator);
        let already = matches!(
            phase,
            ResumePhase::Reconciling {
                toward_on: current, ..
            } if current == toward_on
        );
        if !already {
            let entered = ResumePhase::Reconciling {
                toward_on,
                initiator: who.clone(),
                left,
            };
            // `enabled` stays the last accepted bit until the helper accepts.
            resume
                .commit(ResumeWrite {
                    settings: Some(was.clone()),
                    phase: Some(entered),
                    pending: None,
                    save: Vec::new(),
                    remove: Vec::new(),
                    audits: vec![evidence(
                        self.clock.now_ms(),
                        ResumeFact::Settings,
                        "gateway",
                        if was.enabled { "on" } else { "off" },
                        if was.enabled { "on" } else { "off" },
                        ResumeCause::Person,
                        &who,
                    )],
                })
                .map_err(ResumeSettingsError::Storage)?;
        }
        if let Some(engine) = &self.engine {
            if let Err(error) = engine.set_retention(toward_on) {
                if matches!(error, TerminalError::Unknown) {
                    return Err(ResumeSettingsError::Unknown);
                }
                let back = phase_from_left(left);
                resume
                    .commit(ResumeWrite {
                        settings: Some(was.clone()),
                        phase: Some(back),
                        pending: None,
                        save: Vec::new(),
                        remove: Vec::new(),
                        audits: Vec::new(),
                    })
                    .map_err(ResumeSettingsError::Storage)?;
                return Err(ResumeSettingsError::Rejected);
            }
        }
        if toward_on {
            let mut on = requested;
            on.enabled = true;
            resume
                .commit(ResumeWrite {
                    settings: Some(on.clone()),
                    phase: Some(ResumePhase::On),
                    pending: None,
                    save: Vec::new(),
                    remove: Vec::new(),
                    audits: vec![evidence(
                        self.clock.now_ms(),
                        ResumeFact::Settings,
                        "gateway",
                        if was.enabled { "on" } else { "off" },
                        "on",
                        ResumeCause::Person,
                        &who,
                    )],
                })
                .map_err(ResumeSettingsError::Storage)?;
            return Ok(on);
        }
        self.commit_resume_off(resume, &requested, &who)
    }

    /// Helper accepted retention off. Files, other pending entries, `enabled`,
    /// and the phase become `Off` in one commit. A live save the helper did
    /// not mark forgotten stays as that terminal's forget pending.
    fn commit_resume_off(
        &self,
        resume: &Resume,
        requested: &ResumeSettings,
        who: &str,
    ) -> Result<ResumeSettings, ResumeSettingsError> {
        let files: Vec<String> = resume
            .store
            .saved()
            .into_iter()
            .map(|saved| saved.id)
            .collect();
        let mut owed = files.clone();
        for id in self.lock().terminals.iter().filter_map(|live| {
            (live.saved.is_some() || live.entry.resume_command.is_some())
                .then(|| live.entry.id.clone())
        }) {
            if !owed.iter().any(|held| held == &id) {
                owed.push(id);
            }
        }
        for (id, pending) in resume.pending_entries() {
            if matches!(pending, ResumePending::Save { .. }) && !owed.iter().any(|held| held == &id)
            {
                owed.push(id);
            }
        }
        let mut pending = HashMap::new();
        if let Some(engine) = &self.engine {
            let mut ids = owed.clone();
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
            for id in &ids {
                let generation = resume.file_generation(id).unwrap_or(0);
                if engine.forget_resume(id, Some(generation)).is_err() {
                    pending.insert(
                        id.clone(),
                        ResumePending::Forget {
                            generation,
                            cause: ResumeCause::Person,
                            initiator: who.to_owned(),
                        },
                    );
                }
            }
            owed = ids;
        }
        let mut off = requested.clone();
        off.enabled = false;
        let at_ms = self.clock.now_ms();
        let mut audits = vec![evidence(
            at_ms,
            ResumeFact::Settings,
            "gateway",
            "on",
            "off",
            ResumeCause::Person,
            who,
        )];
        for id in &files {
            audits.push(evidence(
                at_ms,
                ResumeFact::Forget,
                id,
                "saved",
                "gone",
                ResumeCause::Person,
                who,
            ));
        }
        resume
            .commit(ResumeWrite {
                settings: Some(off.clone()),
                phase: Some(ResumePhase::Off),
                pending: Some(Resume::pending_list(&pending)),
                save: Vec::new(),
                remove: files,
                audits,
            })
            .map_err(ResumeSettingsError::Storage)?;
        self.clear_saved_rows(&owed);
        Ok(off)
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

    /// Retention is committed before the snapshot's saves, so a save in this
    /// inventory is stored once the phase is `On`. On the helper's reader
    /// thread the whole step moves off that thread, still in this order.
    pub(super) fn sync_retention_after_inventory(
        self: &Arc<Self>,
        sessions: Vec<crate::terminal::ipc::InventorySession>,
        omitted: Vec<String>,
    ) {
        let hub = Arc::clone(self);
        let run = move || {
            hub.reconcile_retention();
            hub.adopt(sessions, omitted, true);
            hub.snapshot_applied
                .store(true, std::sync::atomic::Ordering::Release);
            hub.reconcile_records();
        };
        if std::thread::current().name() == Some("terminal-helper-read") {
            std::thread::spawn(run);
        } else {
            run();
        }
    }

    fn reconcile_records(&self) {
        let Some(resume) = &self.resume else {
            return;
        };
        // The title retry waits for the terminal transaction before it reads
        // the file. Holding this lock across that wait deadlocks a rename
        // that already holds the transaction and then needs this lock to commit.
        let entries = {
            let _hold = resume.hold();
            resume.pending_entries()
        };
        for (id, pending) in entries {
            match pending {
                ResumePending::Forget {
                    generation,
                    cause,
                    initiator,
                } => {
                    let _hold = resume.hold();
                    self.reconcile_forget(resume, &id, generation, cause, &initiator);
                }
                ResumePending::Title { generation } => {
                    self.reconcile_title(resume, &id, generation)
                }
                ResumePending::Save { generation } => {
                    let _hold = resume.hold();
                    self.reconcile_save(resume, &id, generation);
                }
            }
        }
    }

    fn clear_pending(&self, resume: &Resume, id: &str) {
        let pending = resume.pending_replacing(id, None);
        let _ = resume.commit(ResumeWrite {
            settings: None,
            phase: None,
            pending: Some(pending),
            save: Vec::new(),
            remove: Vec::new(),
            audits: Vec::new(),
        });
    }

    fn reconcile_forget(
        &self,
        resume: &Resume,
        id: &str,
        generation: u64,
        cause: ResumeCause,
        initiator: &str,
    ) {
        let still = matches!(
            resume.pending_of(id),
            Some(ResumePending::Forget {
                generation: owed, ..
            }) if owed == generation
        );
        if !still {
            return;
        }
        if let Some(engine) = &self.engine {
            if engine.forget_resume(id, Some(generation)).is_err() {
                return;
            }
        }
        let still = matches!(
            resume.pending_of(id),
            Some(ResumePending::Forget {
                generation: owed, ..
            }) if owed == generation
        );
        if !still {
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

    fn reconcile_save(&self, resume: &Resume, id: &str, generation: u64) {
        if resume
            .file_generation(id)
            .is_some_and(|file| !save_still_applies(file, generation))
        {
            self.clear_pending(resume, id);
            return;
        }
        let Some(mut saved) = self.saved_terminal(id, Some(generation)) else {
            return;
        };
        saved.generation = generation;
        if !matches!(
            resume.pending_of(id),
            Some(ResumePending::Save {
                generation: owed
            }) if owed == generation
        ) {
            return;
        }
        let pending = resume.pending_for_save(id, generation, false);
        let _ = resume.commit(ResumeWrite {
            settings: None,
            phase: None,
            pending: Some(pending),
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
        });
    }

    fn reconcile_title(&self, resume: &Resume, id: &str, generation: u64) {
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
            let _hold = resume.hold();
            if !matches!(
                resume.pending_of(&id),
                Some(ResumePending::Title {
                    generation: owed
                }) if owed == generation
            ) {
                return;
            }
            let Some(saved) = resume
                .store
                .saved()
                .into_iter()
                .find(|saved| saved.id == id)
            else {
                self.clear_pending(resume, &id);
                return;
            };
            if saved.generation != generation {
                self.clear_pending(resume, &id);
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
                self.clear_pending(resume, &id);
            }
        });
    }

    /// First inventory, or a tell left in `Reconciling`. A phase that is
    /// already `On` or `Off` is not told again.
    fn reconcile_retention(&self) {
        let Some(resume) = &self.resume else {
            return;
        };
        let _hold = resume.hold();
        let Some(engine) = &self.engine else {
            return;
        };
        let phase = resume.phase();
        let (toward_on, left, initiator) = match phase {
            ResumePhase::On | ResumePhase::Off => return,
            ResumePhase::Starting => (
                resume.settings().enabled,
                LeftPhase::Starting,
                "gateway".to_owned(),
            ),
            ResumePhase::Reconciling {
                toward_on,
                left,
                ref initiator,
            } => (toward_on, left, initiator.clone()),
        };
        if !matches!(phase, ResumePhase::Reconciling { .. }) {
            let was = resume.settings();
            if resume
                .commit(ResumeWrite {
                    settings: Some(was.clone()),
                    phase: Some(ResumePhase::Reconciling {
                        toward_on,
                        initiator: initiator.clone(),
                        left,
                    }),
                    pending: None,
                    save: Vec::new(),
                    remove: Vec::new(),
                    audits: vec![evidence(
                        self.clock.now_ms(),
                        ResumeFact::Settings,
                        "gateway",
                        if was.enabled { "on" } else { "off" },
                        if was.enabled { "on" } else { "off" },
                        ResumeCause::Reconnect,
                        &initiator,
                    )],
                })
                .is_err()
            {
                return;
            }
        }
        match engine.set_retention(toward_on) {
            Err(TerminalError::Unknown) => {}
            Err(_) => {
                let was = resume.settings();
                let _ = resume.commit(ResumeWrite {
                    settings: Some(was.clone()),
                    phase: Some(phase_from_left(left)),
                    pending: None,
                    save: Vec::new(),
                    remove: Vec::new(),
                    audits: Vec::new(),
                });
            }
            Ok(()) => {
                if toward_on {
                    let mut on = resume.settings();
                    on.enabled = true;
                    let _ = resume.commit(ResumeWrite {
                        settings: Some(on),
                        phase: Some(ResumePhase::On),
                        pending: None,
                        save: Vec::new(),
                        remove: Vec::new(),
                        audits: vec![evidence(
                            self.clock.now_ms(),
                            ResumeFact::Settings,
                            "gateway",
                            "on",
                            "on",
                            ResumeCause::Reconnect,
                            &initiator,
                        )],
                    });
                } else {
                    let _ = self.commit_resume_off_reconnect(resume, engine.as_ref());
                }
            }
        }
    }

    fn commit_resume_off_reconnect(
        &self,
        resume: &Resume,
        engine: &dyn TerminalEngine,
    ) -> Result<(), String> {
        let files: Vec<String> = resume
            .store
            .saved()
            .into_iter()
            .map(|saved| saved.id)
            .collect();
        let mut pending = HashMap::new();
        let mut owed = files.clone();
        if let Some(sessions) = engine.inventory() {
            for session in sessions {
                if matches!(
                    session.resume,
                    crate::terminal::ipc::InventoryResume::Saved { .. }
                ) && !owed.iter().any(|id| id == &session.id)
                {
                    owed.push(session.id);
                }
            }
        }
        for id in &owed {
            let generation = resume.file_generation(id).unwrap_or(0);
            if engine.forget_resume(id, Some(generation)).is_err() {
                pending.insert(
                    id.clone(),
                    ResumePending::Forget {
                        generation,
                        cause: ResumeCause::Reconnect,
                        initiator: "gateway".to_owned(),
                    },
                );
            }
        }
        let mut off = resume.settings();
        off.enabled = false;
        let at_ms = self.clock.now_ms();
        let mut audits = vec![evidence(
            at_ms,
            ResumeFact::Settings,
            "gateway",
            "off",
            "off",
            ResumeCause::Reconnect,
            "gateway",
        )];
        for id in &files {
            audits.push(evidence(
                at_ms,
                ResumeFact::Forget,
                id,
                "saved",
                "gone",
                ResumeCause::Reconnect,
                "gateway",
            ));
        }
        resume.commit(ResumeWrite {
            settings: Some(off),
            phase: Some(ResumePhase::Off),
            pending: Some(Resume::pending_list(&pending)),
            save: Vec::new(),
            remove: files,
            audits,
        })?;
        self.clear_saved_rows(&owed);
        Ok(())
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
        // Held across the helper ask. #1808 is the save the helper accepts
        // during that ask: this commit removes the generation read here.
        let _hold = resume.hold();
        let held = resume.store.saved().into_iter().any(|saved| {
            saved.id == id
                && saved.organization == owner.organization
                && saved.principal == owner.principal
        });
        if !held {
            return Err(TerminalError::NotFound);
        }
        let generation = resume.file_generation(id).unwrap_or(0);
        let live = self
            .lock()
            .terminals
            .iter()
            .any(|live| live.entry.id == id && live.entry.ended.is_none());
        if live {
            if let Some(engine) = &self.engine {
                if let Err(error) = engine.forget_resume(id, Some(generation)) {
                    if matches!(error, TerminalError::Unknown) {
                        return Err(error);
                    }
                    return Err(error);
                }
            }
        }
        resume
            .forget_generation(
                id,
                generation,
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
            let _hold = resume.hold();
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
                    let _hold = resume.hold();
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
        let _hold = resume.hold();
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
        let pending = resume.pending_for_save(&saved.id, 0, false);
        if let Err(error) = resume.commit(ResumeWrite {
            settings: None,
            phase: None,
            pending: Some(pending),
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

fn phase_from_left(left: LeftPhase) -> ResumePhase {
    match left {
        LeftPhase::On => ResumePhase::On,
        LeftPhase::Off => ResumePhase::Off,
        LeftPhase::Starting => ResumePhase::Starting,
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
