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
                    match resume.store.save(&saved) {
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
            None => resume.forget(terminal),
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

    /// Keep `settings` and answer what is kept. Turning resume off forgets
    /// every kept program; terminals already open keep their token, but
    /// nothing they report is kept.
    pub fn set_resume_settings(
        &self,
        settings: ResumeSettings,
    ) -> Result<ResumeSettings, ResumeSettingsError> {
        let resume = self
            .resume
            .as_ref()
            .ok_or(ResumeSettingsError::Unavailable)?;
        let settings = settings.checked().map_err(ResumeSettingsError::Invalid)?;
        // The enabled bit, the helper tell, and the store are one section.
        // An update that leaves resume on holds it too, so a disable cannot
        // turn the helper off between the read and the store.
        let _syncing = resume.syncing();
        let was_enabled = resume.settings().enabled;
        #[cfg(test)]
        self.pause_settings_update(resume);
        tracing::info!(
            target: "nessa::terminal",
            enabled = settings.enabled,
            rules = settings.rules.len(),
            "terminal resume settings changed"
        );
        if settings.enabled {
            if !was_enabled {
                self.tell_retention_on(resume)?;
            }
            self.store_resume_settings(resume, &settings)?;
            return Ok(settings);
        }
        if was_enabled {
            self.store_resume_settings(resume, &settings)?;
            resume.suppress.store(true, Ordering::Release);
            let told = match &self.engine {
                Some(engine) => engine.set_retention(false).is_ok(),
                None => true,
            };
            if told {
                resume.suppress.store(false, Ordering::Release);
                self.drop_saved(resume, false);
            } else {
                self.drop_saved(resume, true);
            }
            return Ok(settings);
        }
        self.store_resume_settings(resume, &settings)?;
        Ok(settings)
    }

    fn store_resume_settings(
        &self,
        resume: &Resume,
        settings: &ResumeSettings,
    ) -> Result<(), ResumeSettingsError> {
        let _writing = resume.writing();
        resume
            .store
            .save_settings(settings)
            .map_err(ResumeSettingsError::Storage)?;
        if let Ok(mut held) = resume.settings.lock() {
            *held = settings.clone();
        }
        Ok(())
    }

    fn tell_retention_on(&self, resume: &Resume) -> Result<(), ResumeSettingsError> {
        if resume.suppress.load(Ordering::Acquire) {
            if let Some(engine) = &self.engine {
                engine
                    .set_retention(false)
                    .map_err(|_| ResumeSettingsError::Unavailable)?;
            }
            resume.suppress.store(false, Ordering::Release);
        }
        if let Some(engine) = &self.engine {
            engine
                .set_retention(true)
                .map_err(|_| ResumeSettingsError::Unavailable)?;
        }
        Ok(())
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
            resume.forget(id);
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
        let Some(resume) = &self.resume else {
            return;
        };
        if resume.settings().enabled {
            return;
        }
        if std::thread::current().name() == Some("terminal-helper-read") {
            let hub = Arc::clone(self);
            std::thread::spawn(move || hub.sync_retention_if_off());
        } else {
            self.sync_retention_if_off();
        }
    }

    fn sync_retention_if_off(&self) {
        let Some(resume) = &self.resume else {
            return;
        };
        if resume.settings().enabled {
            return;
        }
        let _syncing = resume.syncing();
        if resume.settings().enabled {
            return;
        }
        let Some(engine) = &self.engine else {
            return;
        };
        if engine.set_retention(false).is_ok() {
            resume.suppress.store(false, Ordering::Release);
            self.drop_saved(resume, false);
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
        let resume = self.resume.as_ref().ok_or(TerminalError::Unavailable)?;
        let held = {
            let _writing = resume.writing();
            resume.store.saved().into_iter().any(|saved| {
                saved.id == id
                    && saved.organization == owner.organization
                    && saved.principal == owner.principal
            })
        };
        if !held {
            return Err(TerminalError::NotFound);
        }
        let live = self
            .lock()
            .terminals
            .iter()
            .any(|live| live.entry.id == id && live.entry.ended.is_none());
        if live {
            if let Some(engine) = &self.engine {
                engine.forget_resume(id)?;
            }
        }
        // An explicit forget answers only once the file is gone; otherwise
        // the program would still come back.
        let _writing = resume.writing();
        resume.store.remove(id).map_err(TerminalError::Storage)?;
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
        let settings = resume.settings();
        let own_uid = resume.processes.own_uid();
        let mut resumed = 0;
        for saved in resume.store.saved() {
            if self.lock().omitted.contains(&saved.id) {
                continue;
            }
            let existing = {
                let hub = self.lock();
                hub.terminals
                    .iter()
                    .find(|live| live.entry.id == saved.id)
                    .map(|live| live.entry.ended.is_some())
            };
            if let Some(ended) = existing {
                if ended {
                    let _writing = resume.writing();
                    resume.forget(&saved.id);
                }
                continue;
            }
            let shell = host.login_shell();
            let planned =
                decide(&settings, own_uid, &saved).and_then(|()| plan(&saved, host, &shell));
            let (folder, start) = match planned {
                Ok(planned) => planned,
                Err(skip) => {
                    tracing::info!(
                        target: "nessa::terminal",
                        terminal = %saved.id,
                        reason = ?skip,
                        "kept terminal program not resumed"
                    );
                    let _writing = resume.writing();
                    resume.forget(&saved.id);
                    continue;
                }
            };
            // Marked started before it starts: a gateway that dies while it
            // runs does not start it again on the next start.
            let mut marked = saved.clone();
            marked.record.resumed = true;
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
                // The same kind it was; what runs is `start`, not a Run's
                // command, so nothing is run twice.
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
            {
                let _writing = resume.writing();
                if let Err(error) = resume.store.save(&marked) {
                    tracing::warn!(target: "nessa::terminal", terminal = %saved.id, %error, "kept terminal not marked; not resumed");
                    resume.forget(&saved.id);
                    continue;
                }
            }
            match self.open(request, shell) {
                Err(TerminalError::Unavailable) => continue,
                Ok(entry) => {
                    resumed += 1;
                    tracing::info!(
                        target: "nessa::terminal",
                        terminal = %entry.id,
                        principal = %marked.principal,
                        program = %marked.record.argv.first().map(String::as_str).unwrap_or(""),
                        "terminal program resumed after restart"
                    );
                }
                Err(error) => {
                    tracing::warn!(target: "nessa::terminal", terminal = %saved.id, ?error, "kept terminal program did not start");
                    let _writing = resume.writing();
                    resume.forget(&saved.id);
                }
            }
        }
        resumed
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
