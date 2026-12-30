use super::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

enum Reserved {
    Existing(TerminalEntry),
    New {
        entry: TerminalEntry,
        engine: Arc<dyn TerminalEngine>,
    },
}

struct Reservation<'a> {
    hub: &'a TerminalHub,
    id: &'a str,
}

impl Drop for Reservation<'_> {
    fn drop(&mut self) {
        let mut hub = self.hub.lock();
        hub.terminals.retain(|live| {
            live.entry.id != self.id || !matches!(live.running, Process::Starting(_))
        });
    }
}

impl TerminalHub {
    fn reserve(
        &self,
        request: &OpenRequest,
        shell_display: &str,
        id: String,
    ) -> Result<Reserved, TerminalError> {
        let engine = self.engine.clone().ok_or(TerminalError::Unavailable)?;
        let shell_name = std::path::Path::new(shell_display)
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.is_empty())
            .unwrap_or("shell")
            .to_owned();
        let title = match (&request.reopen, &request.kind) {
            (Some(reopen), _) => reopen.title.clone(),
            (None, TerminalKind::Shell) => shell_name,
            (None, TerminalKind::Run { command }) => run_title(command),
        };
        let now = self.clock.now_ms();
        let entry = TerminalEntry {
            id,
            request_id: request.request_id.clone(),
            title,
            kind: request.kind.clone(),
            channel_id: request.channel_id.clone(),
            conversation_id: request.conversation_id.clone(),
            folder: request.folder.to_string_lossy().into_owned(),
            shell: shell_display.to_owned(),
            runs_on: request.runs_on.clone(),
            started_at_ms: now,
            ended: None,
            program_status: None,
            resume_command: request
                .reopen
                .as_ref()
                .map(|reopen| display_command(&reopen.start.argv)),
            resumed_at_ms: request.reopen.as_ref().map(|_| now),
        };
        let mut hub = self.lock();
        if hub.terminals.iter().any(|live| live.entry.id == entry.id) {
            return Err(TerminalError::Invalid);
        }
        if let Some(live) = hub
            .terminals
            .iter()
            .find(|live| live.owner == request.owner && live.entry.request_id == request.request_id)
        {
            return Ok(Reserved::Existing(live.entry.clone()));
        }
        if hub.closed || hub.omitted.contains(&entry.id) {
            return Err(TerminalError::Unavailable);
        }
        if hub
            .terminals
            .iter()
            .filter(|live| live.owner == request.owner)
            .count()
            >= MAX_TERMINALS_PER_OWNER
        {
            return Err(TerminalError::Limit);
        }
        hub.terminals.push(Live {
            owner: request.owner.clone(),
            entry: entry.clone(),
            saved: request.reopen.as_ref().map(|reopen| reopen.saved.clone()),
            running: Process::Starting(Vec::new()),
            views: HashMap::new(),
            size_owner: None,
            size: request.size,
        });
        Ok(Reserved::New { entry, engine })
    }

    fn commit(
        &self,
        owner: &TerminalOwner,
        id: &str,
        started: Result<Box<dyn RunningTerminal>, TerminalError>,
    ) -> Result<TerminalEntry, TerminalError> {
        let mut hub = self.lock();
        let index = hub.terminals.iter().position(|live| live.entry.id == id);
        let running = match started {
            Ok(running) => running,
            Err(error) => {
                if let Some(index) = index {
                    hub.terminals.remove(index);
                }
                return Err(error);
            }
        };
        let Some(index) = index else {
            let _ = running.send(EngineCommand::Close);
            return Err(TerminalError::NotFound);
        };
        let live = &mut hub.terminals[index];
        let Process::Starting(waiting) =
            std::mem::replace(&mut live.running, Process::Started(running))
        else {
            unreachable!("only this open starts its reservation");
        };
        for command in waiting {
            let _ = live.running.send(command);
        }
        let entry = live.entry.clone();
        self.announce(&mut hub, owner);
        drop(hub);
        let _ = self.apply_record(
            id,
            super::super::record::RecordEvent::Open {
                title: entry.title.clone(),
            },
        );
        Ok(entry)
    }

    pub fn open(
        &self,
        request: OpenRequest,
        shell: PathBuf,
    ) -> Result<TerminalEntry, TerminalError> {
        if super::super::lane::on_this_thread() {
            let id = match &request.reopen {
                Some(reopen) => reopen.id.clone(),
                None => format!("t_{}", uuid::Uuid::new_v4().simple()),
            };
            let key = id.clone();
            return self.with_terminal_tx(&key, || self.open_in(request, shell, id));
        }
        if let Some(engine) = &self.engine {
            engine.prepare_open()?;
        }
        let id = match &request.reopen {
            Some(reopen) => reopen.id.clone(),
            None => format!("t_{}", uuid::Uuid::new_v4().simple()),
        };
        let shell_display = shell.to_string_lossy().into_owned();
        let reserved = {
            let request = request.clone();
            let shell_display = shell_display.clone();
            let id = id.clone();
            self.on_lane(move |hub| hub.reserve(&request, &shell_display, id))?
        };
        let (entry, engine) = match reserved {
            Reserved::Existing(entry) => return Ok(entry),
            Reserved::New { entry, engine } => (entry, engine),
        };
        let spec = StartSpec {
            folder: request.folder.clone(),
            shell,
            kind: request.kind.clone(),
            size: request.size,
            resume_token: self.resume_token(),
            resume: request.reopen.clone().map(|reopen| reopen.start),
            identity: Some(super::super::SessionIdentity {
                organization: request.owner.organization.clone(),
                principal: request.owner.principal.clone(),
                request_id: entry.request_id.clone(),
                title: entry.title.clone(),
                channel_id: entry.channel_id.clone(),
                conversation_id: entry.conversation_id.clone(),
                runs_on: entry.runs_on.clone(),
                started_at_ms: entry.started_at_ms,
            }),
        };
        let events: Arc<dyn EngineEvents> = Arc::new(HubEvents(self.me.clone()));
        let owner = request.owner.clone();
        let id = entry.id.clone();
        let key = id.clone();
        self.with_terminal_tx(&key, || {
            let started = {
                let reservation = Reservation {
                    hub: self,
                    id: &entry.id,
                };
                let started = engine.start(&entry.id, &spec, events);
                std::mem::forget(reservation);
                started
            };
            self.on_lane(move |hub| hub.commit(&owner, &id, started))
        })
    }

    fn open_in(
        &self,
        request: OpenRequest,
        shell: PathBuf,
        id: String,
    ) -> Result<TerminalEntry, TerminalError> {
        let shell_display = shell.to_string_lossy().into_owned();
        let (entry, engine) = match self.reserve(&request, &shell_display, id)? {
            Reserved::Existing(entry) => return Ok(entry),
            Reserved::New { entry, engine } => (entry, engine),
        };
        let spec = StartSpec {
            folder: request.folder,
            shell,
            kind: request.kind,
            size: request.size,
            resume_token: self.resume_token(),
            resume: request.reopen.map(|reopen| reopen.start),
            identity: Some(super::super::SessionIdentity {
                organization: request.owner.organization.clone(),
                principal: request.owner.principal.clone(),
                request_id: entry.request_id.clone(),
                title: entry.title.clone(),
                channel_id: entry.channel_id.clone(),
                conversation_id: entry.conversation_id.clone(),
                runs_on: entry.runs_on.clone(),
                started_at_ms: entry.started_at_ms,
            }),
        };
        let events: Arc<dyn EngineEvents> = Arc::new(HubEvents(self.me.clone()));
        let reservation = Reservation {
            hub: self,
            id: &entry.id,
        };
        let started = engine.start(&entry.id, &spec, events);
        std::mem::forget(reservation);
        self.commit(&request.owner, &entry.id, started)
    }

    pub(super) fn ended(
        &self,
        terminal: &str,
        status: Option<i32>,
        program_status: Option<ProgramStatus>,
    ) {
        {
            let mut hub = self.lock();
            if hub.restoring.contains(terminal) {
                hub.deferred.push((
                    terminal.to_owned(),
                    DeferredDuringRestore::Ended {
                        status,
                        program_status,
                    },
                ));
                return;
            }
        }
        let at_ms = self.clock.now_ms();
        let mut hub = self.lock();
        let (owner, listed) = {
            let Some(live) = hub
                .terminals
                .iter_mut()
                .find(|live| live.entry.id == terminal)
            else {
                return;
            };
            live.entry.ended = Some(TerminalEnd { status, at_ms });
            let post_exit = program_status.filter(|s| !s.state.is_live());
            if live.entry.program_status.as_ref().map(|s| &s.status) != post_exit.as_ref() {
                live.entry.program_status = post_exit.map(|status| StampedProgramStatus {
                    status,
                    updated_at_ms: at_ms,
                });
            }
            (
                live.owner.clone(),
                matches!(live.running, Process::Started(_)),
            )
        };
        if listed {
            self.announce(&mut hub, &owner);
        }
        drop(hub);
        self.settle_termination(terminal, super::super::record::RecordEvent::Exited);
    }

    pub(super) fn program_status_changed(&self, terminal: &str, status: Option<ProgramStatus>) {
        let updated_at_ms = self.clock.now_ms();
        let mut hub = self.lock();
        let Some(live) = hub
            .terminals
            .iter_mut()
            .find(|live| live.entry.id == terminal)
        else {
            return;
        };
        if live.entry.ended.is_some() && status.as_ref().is_some_and(|s| s.state.is_live()) {
            return;
        }
        if live.entry.program_status.as_ref().map(|s| &s.status) == status.as_ref() {
            return;
        }
        live.entry.program_status = status.map(|status| StampedProgramStatus {
            status,
            updated_at_ms,
        });
        let owner = live.owner.clone();
        let listed = matches!(live.running, Process::Started(_));
        if listed {
            self.announce(&mut hub, &owner);
        }
    }

    pub fn close(&self, owner: &TerminalOwner, id: &str) -> Result<(), TerminalError> {
        self.close_as(owner, owner, id)
    }

    pub(super) fn close_as(
        &self,
        owner: &TerminalOwner,
        by: &TerminalOwner,
        id: &str,
    ) -> Result<(), TerminalError> {
        if super::super::lane::on_this_thread() {
            let Some(me) = self.me.upgrade() else {
                return Ok(());
            };
            let owner = owner.clone();
            let by = by.clone();
            let id = id.to_owned();
            let _started = std::thread::Builder::new()
                .name("terminal-close".into())
                .spawn(move || {
                    let key = id.clone();
                    let _ = me.with_terminal_tx(&key, || me.close_in(&owner, &by, &id));
                });
            return Ok(());
        }
        let by = by.clone();
        let owner = owner.clone();
        let id = id.to_owned();
        let key = id.clone();
        self.with_terminal_tx(&key, || self.close_in(&owner, &by, &id))
    }

    fn arm_close(
        &self,
        owner: &TerminalOwner,
        by: &TerminalOwner,
        id: &str,
    ) -> Result<bool, TerminalError> {
        let owned = self
            .lock()
            .terminals
            .iter()
            .any(|live| live.entry.id == id && &live.owner == owner);
        if !owned {
            return Err(TerminalError::NotFound);
        }
        let outcome = self.apply_record(
            id,
            super::super::record::RecordEvent::CloseRequest {
                initiator: resume::actor(by),
            },
        )?;
        Ok(outcome.wrote_pending)
    }

    fn finish_close(
        &self,
        owner: &TerminalOwner,
        by: &TerminalOwner,
        id: &str,
        outcome: Result<super::super::SessionClose, TerminalError>,
        armed: bool,
    ) -> Result<(), TerminalError> {
        let initiator = resume::actor(by);
        let confirmed = match outcome {
            Ok(close) => matches!(close, super::super::SessionClose::Confirmed),
            Err(error) => {
                let outcome = match error {
                    TerminalError::Refused if armed => Some(super::super::record::Ack::Refused),
                    TerminalError::Unknown => Some(super::super::record::Ack::Unknown),
                    _ => None,
                };
                if let Some(outcome) = outcome {
                    self.apply_record(
                        id,
                        super::super::record::RecordEvent::CloseAck { outcome, initiator },
                    )?;
                }
                return Err(error);
            }
        };
        let Some(mut running) = self.take_running(id, Some(owner)) else {
            if confirmed {
                self.apply_record(
                    id,
                    super::super::record::RecordEvent::CloseAck {
                        outcome: super::super::record::Ack::Ok,
                        initiator,
                    },
                )?;
                return Ok(());
            }
            return Err(TerminalError::NotFound);
        };
        if !confirmed {
            let _ = running.send(EngineCommand::Close);
        }
        self.apply_record(
            id,
            super::super::record::RecordEvent::CloseAck {
                outcome: super::super::record::Ack::Ok,
                initiator,
            },
        )?;
        Ok(())
    }

    fn close_in(
        &self,
        owner: &TerminalOwner,
        by: &TerminalOwner,
        id: &str,
    ) -> Result<(), TerminalError> {
        let armed = self.arm_close(owner, by, id)?;
        let outcome = match &self.engine {
            Some(engine) => engine.close_session(id),
            None => Ok(super::super::SessionClose::Local),
        };
        let owner = owner.clone();
        let by = by.clone();
        let id = id.to_owned();
        self.on_lane(move |hub| hub.finish_close(&owner, &by, &id, outcome, armed))
    }

    pub(super) fn settle_termination(&self, id: &str, event: super::super::record::RecordEvent) {
        let _hold = self.resume.as_ref().map(|resume| resume.hold());
        if let Err(error) = self.apply_record(id, event) {
            let deferred =
                self.apply_record(id, super::super::record::RecordEvent::DeferTermination);
            tracing::warn!(terminal = id, ?error,
                recovery_error = ?deferred.err(), "terminal termination commit failed");
        }
    }

    pub(super) fn thread_ended(&self, id: &str) {
        if self.lock().terminals.iter().any(|live| live.entry.id == id) {
            self.settle_termination(id, super::super::record::RecordEvent::ThreadEnded);
            self.take_running(id, None);
        }
    }

    pub(super) fn take_running(&self, id: &str, owner: Option<&TerminalOwner>) -> Option<Process> {
        let mut hub = self.lock();
        let index = hub.terminals.iter().position(|live| {
            live.entry.id == id && owner.is_none_or(|owner| &live.owner == owner)
        })?;
        let live = hub.terminals.remove(index);
        let owner = live.owner.clone();
        let listed = matches!(live.running, Process::Started(_));
        if listed {
            self.announce(&mut hub, &owner);
        }
        Some(live.running)
    }

    #[cfg(all(test, unix, feature = "terminal-engine"))]
    pub(in super::super) fn fault(
        &self,
        owner: &TerminalOwner,
        id: &str,
    ) -> Result<(), TerminalError> {
        self.with_terminal(owner, id, |live| {
            let _ = live.running.send(EngineCommand::Fault);
            Ok(())
        })
    }

    #[cfg(all(test, unix, feature = "terminal-engine"))]
    pub(in super::super) fn fail_drive(
        &self,
        owner: &TerminalOwner,
        id: &str,
    ) -> Result<(), TerminalError> {
        self.with_terminal(owner, id, |live| {
            let _ = live.running.send(EngineCommand::Fail);
            Ok(())
        })
    }

    pub fn rename(
        &self,
        owner: &TerminalOwner,
        id: &str,
        title: String,
    ) -> Result<(), TerminalError> {
        self.rename_as(owner, owner, id, title)
    }

    pub(super) fn rename_as(
        &self,
        owner: &TerminalOwner,
        by: &TerminalOwner,
        id: &str,
        title: String,
    ) -> Result<(), TerminalError> {
        let owner = owner.clone();
        let by = by.clone();
        let id = id.to_owned();
        if super::super::lane::on_this_thread() {
            let Some(me) = self.me.upgrade() else {
                return Ok(());
            };
            std::thread::Builder::new()
                .name("terminal-rename".into())
                .spawn(move || {
                    let _ = me.rename_in(owner, by, id, title);
                })
                .map_err(|error| TerminalError::Spawn(error.to_string()))?;
            return Ok(());
        }
        self.rename_in(owner, by, id, title)
    }

    fn rename_in(
        &self,
        owner: TerminalOwner,
        by: TerminalOwner,
        id: String,
        title: String,
    ) -> Result<(), TerminalError> {
        let key = id.clone();
        self.with_terminal_tx(&key, || {
            let initiator = resume::actor(&by);
            let plan = self.on_lane({
                let id = id.clone();
                let by = by.clone();
                move |hub| hub.write_rename_intent(&owner, &by, &id, title)
            })?;
            let Some(title) = plan else {
                return Ok(());
            };
            if let Some(engine) = &self.engine {
                if engine
                    .rename_session(&id, &title)?
                    .is_some_and(|recorded| recorded.title != title)
                {
                    return Err(TerminalError::Refused);
                }
            }
            self.on_lane(move |hub| {
                hub.apply_record(
                    &id,
                    super::super::record::RecordEvent::RenameAccepted { title, initiator },
                )
                .map(|_| ())
            })
        })
    }

    fn write_rename_intent(
        &self,
        owner: &TerminalOwner,
        by: &TerminalOwner,
        id: &str,
        title: String,
    ) -> Result<Option<String>, TerminalError> {
        let known = {
            let hub = self.lock();
            let live = hub
                .terminals
                .iter()
                .find(|live| live.entry.id == id && &live.owner == owner)
                .ok_or(TerminalError::NotFound)?;
            live.entry.title.clone()
        };
        if known == title {
            return Ok(None);
        }
        if self.resume.is_some() {
            #[cfg(test)]
            if let Some(window) = self
                .before_saved_write
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .take()
            {
                window();
            }
        }
        let outcome = self.apply_record(
            id,
            super::super::record::RecordEvent::RenameRequest {
                title: title.clone(),
                initiator: resume::actor(by),
            },
        )?;
        Ok(match outcome.ask {
            Some(super::super::record::Ask::Rename { title }) => Some(title),
            _ => None,
        })
    }
}
