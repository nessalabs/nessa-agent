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
    pub(super) fn resume_token(&self) -> Option<String> {
        let resume = self.resume.as_ref()?;
        (resume.settings().enabled && resume.processes.own_uid() != 0).then(new_token)
    }

    pub(super) fn saved_terminal(
        &self,
        id: &str,
        generation: u64,
        incoming: Option<&SavedRecord>,
    ) -> Option<SavedTerminal> {
        let hub = self.lock();
        let live = hub.terminals.iter().find(|live| live.entry.id == id)?;
        let record = incoming.or(live.saved.as_ref())?.clone();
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

    pub(super) fn resume_changed(&self, terminal: &str, change: ResumeChange) {
        {
            let mut hub = self.lock();
            if hub.restoring.contains(terminal) {
                hub.deferred
                    .push((terminal.to_owned(), DeferredDuringRestore::Resume(change)));
                return;
            }
        }
        let Some(_resume) = &self.resume else {
            return;
        };
        let now = self.clock.now_ms();
        match change {
            ResumeChange::Saved(record) => {
                let stage = SavedRecord {
                    pid: record.pid,
                    started: record.started,
                    uid: record.uid,
                    argv: record.argv.clone(),
                    cwd: record.cwd.clone(),
                    owner_cwd: record.owner_cwd.clone(),
                    time: record.time,
                    saved_at_ms: now,
                    resumed: false,
                };
                match self.apply_with(
                    terminal,
                    super::super::record::RecordEvent::SaveReport,
                    Some(stage),
                    None,
                ) {
                    Ok(outcome) if outcome.wrote_file => tracing::info!(
                        terminal = %terminal,
                        "terminal program will be kept across restarts"
                    ),
                    Ok(_) => {}
                    Err(error) => tracing::warn!(
                        terminal = %terminal,
                        ?error,
                        "resume record not kept"
                    ),
                }
            }
            ResumeChange::Forget => {
                let _ = self.apply_record(terminal, super::super::record::RecordEvent::ResumeClear);
            }
        }
    }

    pub(super) fn helper_resume_clear(&self, id: &str, epoch: u64, token: u64) {
        if !self
            .facts
            .as_ref()
            .is_some_and(|facts| facts.is_current_frame(epoch))
        {
            return;
        }
        let _hold = self.resume.as_ref().map(|resume| resume.hold());
        {
            let mut hub = self.lock();
            if hub.restoring.contains(id) {
                hub.deferred.push((
                    id.to_owned(),
                    DeferredDuringRestore::ResumeClear { epoch, token },
                ));
                return;
            }
        }
        let cleared = self.resume.as_ref().map_or(Ok(true), |resume| {
            self.apply_record(id, super::super::record::RecordEvent::ResumeClear)?;
            resume
                .store
                .saved_file_absent(id)
                .map_err(TerminalError::Storage)
        });
        if matches!(cleared, Ok(true)) {
            self.lock().unresolved_resume_clears.remove(id);
            if let Some(facts) = &self.facts {
                facts.acknowledge_resume_clear(epoch, id.to_owned(), token);
            }
        } else {
            self.lock().unresolved_resume_clears.insert(id.to_owned());
            if let Err(error) = cleared {
                tracing::warn!(
                    terminal = %id,
                    ?error,
                    "program resume clear is still pending"
                );
            }
        }
    }

    pub fn freeze(&self) {
        if let Some(resume) = &self.resume {
            let _hold = resume.hold();
            resume.set_frozen(true);
        }
    }

    #[cfg(test)]
    pub(crate) fn hold_resume_writes(&self) -> ResumeHold<'_> {
        self.resume.as_ref().expect("resume is set").hold()
    }

    #[cfg(test)]
    pub(crate) fn mark_frozen(&self) {
        if let Some(resume) = &self.resume {
            let _hold = resume.hold();
            resume.set_frozen(true);
        }
    }

    pub fn resume_settings(&self) -> Option<ResumeSettings> {
        self.resume.as_ref().map(Resume::settings)
    }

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
        let _hold = self.hold_outside_restoration(resume);
        let was = resume.settings();
        tracing::info!(
            enabled = requested.enabled,
            rules = requested.rules.len(),
            "terminal resume settings change asked for"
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
            for id in resume.store.saved().into_iter().map(|saved| saved.id) {
                let _ = self.apply_record(&id, super::super::record::RecordEvent::ResumeOn);
            }
            return Ok(on);
        }
        self.commit_resume_off(resume, &requested, &who)
    }

    fn commit_resume_off(
        &self,
        _resume: &Resume,
        requested: &ResumeSettings,
        who: &str,
    ) -> Result<ResumeSettings, ResumeSettingsError> {
        let mut off = requested.clone();
        off.enabled = false;
        let audit = evidence(
            self.clock.now_ms(),
            ResumeFact::Settings,
            "gateway",
            "on",
            "off",
            ResumeCause::Person,
            who,
        );
        self.apply_retention_off(
            off.clone(),
            ResumePhase::Off,
            audit,
            ResumeCause::Person,
            who,
        )
        .map_err(ResumeSettingsError::Storage)?;
        Ok(off)
    }

    pub(super) fn sync_retention_after_inventory(
        &self,
        sessions: Vec<crate::terminal::ipc::InventorySession>,
        omitted: Vec<String>,
    ) {
        self.bind_inventory_rows(&sessions, omitted);
        self.snapshot_applied
            .store(true, std::sync::atomic::Ordering::Release);
        self.reconcile_retention();
        for session in &sessions {
            let bound = self
                .lock()
                .terminals
                .iter()
                .any(|live| live.entry.id == session.id);
            if bound {
                self.reconcile_session(session);
            }
        }
        self.reconcile_records();
    }

    fn reconcile_records(&self) {
        let Some(resume) = &self.resume else {
            return;
        };
        let entries = {
            let _hold = resume.hold();
            resume.pending_entries()
        };
        for (id, _) in entries {
            if self.lock().omitted.contains(&id) {
                continue;
            }
            let Ok(outcome) = self.apply_record(&id, super::super::record::RecordEvent::Reconcile)
            else {
                continue;
            };
            if matches!(outcome.ask, Some(super::super::record::Ask::Rename { .. })) {
                self.reconcile_title(&id);
            }
        }
    }

    fn reconcile_title(&self, id: &str) {
        if super::lane::on_this_thread() {
            let Some(me) = self.me.upgrade() else {
                return;
            };
            let id = id.to_owned();
            let started = std::thread::Builder::new()
                .name("terminal-title".into())
                .spawn(move || me.reconcile_title_now(&id));
            #[cfg(test)]
            if let Ok(started) = started {
                *self
                    .title_reconcile
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(started);
            }
            #[cfg(not(test))]
            drop(started);
            return;
        }
        self.reconcile_title_now(id);
    }

    fn reconcile_title_now(&self, id: &str) {
        let id = id.to_owned();
        self.with_terminal_tx(&id, || {
            #[cfg(test)]
            if let Some(hook) = self
                .before_title_reconcile
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .take()
            {
                hook();
            }
            let Some(engine) = &self.engine else {
                return;
            };
            let Ok(outcome) = self.apply_record(&id, super::super::record::RecordEvent::Reconcile)
            else {
                return;
            };
            let Some(super::super::record::Ask::Rename { title }) = outcome.ask else {
                return;
            };
            if !matches!(engine.rename_session(&id, &title), Ok(recorded)
                if recorded.as_ref().is_none_or(|recorded| recorded.title == title))
            {
                return;
            }
            let id = id.clone();
            self.on_lane(move |hub| {
                let _ = hub.apply_record(
                    &id,
                    super::super::record::RecordEvent::TitleReconciled { title },
                );
            });
        });
    }

    fn reconcile_retention(&self) {
        let Some(resume) = &self.resume else {
            return;
        };
        let _hold = resume.hold();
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
            for id in resume.store.saved().into_iter().map(|saved| saved.id) {
                let _ = self.apply_record(&id, super::super::record::RecordEvent::ResumeOn);
            }
        } else {
            let _ = self.commit_resume_off_reconnect(resume, &initiator);
        }
    }

    fn commit_resume_off_reconnect(&self, resume: &Resume, initiator: &str) -> Result<(), String> {
        let mut off = resume.settings();
        off.enabled = false;
        let audit = evidence(
            self.clock.now_ms(),
            ResumeFact::Settings,
            "gateway",
            "off",
            "off",
            ResumeCause::Reconnect,
            initiator,
        );
        self.apply_retention_off(
            off,
            ResumePhase::Off,
            audit,
            ResumeCause::Reconnect,
            initiator,
        )
    }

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

    pub fn forget_saved(&self, owner: &TerminalOwner, id: &str) -> Result<(), TerminalError> {
        if super::super::lane::on_this_thread() {
            return self.forget_saved_in(owner, id);
        }
        self.with_terminal_tx(id, || self.forget_saved_in(owner, id))
    }

    fn forget_saved_in(&self, owner: &TerminalOwner, id: &str) -> Result<(), TerminalError> {
        let resume = self.resume.as_ref().ok_or(TerminalError::Unavailable)?;
        let _hold = resume.hold();
        let held = resume.store.saved().into_iter().any(|saved| {
            saved.id == id
                && saved.organization == owner.organization
                && saved.principal == owner.principal
        });
        if !held {
            return Err(TerminalError::NotFound);
        }
        self.apply_record(
            id,
            super::super::record::RecordEvent::ForgetSaved {
                initiator: actor(owner),
            },
        )?;
        Ok(())
    }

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

    fn admit_restored(&self, host: &dyn TerminalHost, id: &str) -> usize {
        let Some(resume) = &self.resume else {
            return 0;
        };
        self.with_terminal_tx(id, || {
            let planned = {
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
                self.lock().restoring.insert(id.to_owned());
                (request, shell, marked)
            };
            let (request, shell, marked) = planned;
            let _restoration = Restoration {
                hub: self,
                id: id.to_owned(),
            };
            let outcome = match self.open(request, shell) {
                Err(TerminalError::Unavailable | TerminalError::Unknown) => {
                    RestoreOpen::Unavailable
                }
                Err(TerminalError::StartUnsure(reason)) => {
                    tracing::warn!(
                        terminal = %id,
                        reason,
                        "kept terminal program may have started"
                    );
                    RestoreOpen::Unavailable
                }
                Ok(entry) => {
                    tracing::info!(
                        terminal = %entry.id,
                        principal = %marked.principal,
                        "terminal program resumed after restart"
                    );
                    RestoreOpen::Started
                }
                Err(error) => {
                    tracing::warn!(terminal = %id, ?error, "kept terminal program did not start");
                    RestoreOpen::Failed
                }
            };
            let id = id.to_owned();
            self.on_lane(move |hub| hub.finish_restore(&id, outcome));
            usize::from(outcome == RestoreOpen::Started)
        })
    }

    #[cfg(test)]
    pub(crate) fn arm_resume_window(&self, window: impl FnOnce() + Send + 'static) {
        let resume = self.resume.as_ref().expect("resume is set");
        *resume
            .resume_window
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Box::new(window));
    }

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
        let unavailable = {
            let hub = self.lock();
            hub.omitted.contains(&saved.id) || hub.unresolved_resume_clears.contains(&saved.id)
        };
        if unavailable {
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
                let _ = self.apply_with(
                    &saved.id,
                    super::super::record::RecordEvent::Reconnect { bring_back: false },
                    None,
                    Some(saved.clone()),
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
                    terminal = %saved.id,
                    reason = ?skip,
                    "kept terminal program not resumed"
                );
                let _ = self.apply_with(
                    &saved.id,
                    super::super::record::RecordEvent::Reconnect { bring_back: false },
                    None,
                    Some(saved.clone()),
                );
                return None;
            }
        };
        let mut marked = saved.clone();
        marked.record.resumed = true;
        marked.generation = 0;
        match self.apply_with(
            &saved.id,
            super::super::record::RecordEvent::Reconnect { bring_back: true },
            None,
            Some(saved.clone()),
        ) {
            Ok(outcome) if outcome.launch => {}
            Ok(_) => return None,
            Err(error) => {
                tracing::warn!(terminal = %saved.id, ?error, "kept terminal not marked; not resumed");
                let _ = self.apply_with(
                    &saved.id,
                    super::super::record::RecordEvent::Reconnect { bring_back: false },
                    None,
                    Some(saved.clone()),
                );
                return None;
            }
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
