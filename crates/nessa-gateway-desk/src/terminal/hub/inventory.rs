use super::*;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;

impl TerminalHub {
    pub fn restore(&self) -> bool {
        if !super::super::lane::on_this_thread() {
            return self.on_lane(|hub| hub.restore());
        }
        if self.snapshot_applied.load(Ordering::Acquire) {
            return true;
        }
        let Some(facts) = self.facts.clone() else {
            return false;
        };
        let Some(sessions) = facts.inventory() else {
            return false;
        };
        let omitted = facts.omitted();
        self.finish_inventory(sessions, omitted);
        true
    }

    pub(super) fn bind_inventory_rows(
        &self,
        sessions: &[ipc::InventorySession],
        omitted: Vec<String>,
    ) {
        let _adopt = self
            .adopt_tx
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        {
            let mut hub = self.lock();
            hub.omitted = omitted
                .into_iter()
                .chain(sessions.iter().map(|session| session.id.clone()))
                .collect();
        }
        let Some(facts) = self.facts.clone() else {
            return;
        };
        let events: Arc<dyn EngineEvents> = Arc::new(HubEvents(self.me.clone()));
        for session in sessions {
            let Some(identity) = session.spec.identity.clone() else {
                continue;
            };
            if self
                .lock()
                .terminals
                .iter()
                .any(|live| live.entry.id == session.id)
            {
                continue;
            }
            let Ok(running) = facts.bind(&session.id, Arc::clone(&events)) else {
                continue;
            };
            let at_ms = self.clock.now_ms();
            let ended = match &session.life {
                ipc::SessionLife::Running => None,
                ipc::SessionLife::Exited { status } => Some(TerminalEnd {
                    status: *status,
                    at_ms,
                }),
            };
            let program_status =
                session
                    .program_status
                    .clone()
                    .map(|status| StampedProgramStatus {
                        status,
                        updated_at_ms: at_ms,
                    });
            let owner = TerminalOwner {
                organization: identity.organization.clone(),
                principal: identity.principal.clone(),
            };
            let id = session.id.clone();
            let _retention = self.resume.as_ref().map(|resume| resume.hold());
            let clear_unresolved = self.lock().unresolved_resume_clears.contains(&id);
            let kept = self
                .resume
                .as_ref()
                .filter(|resume| resume.settings().enabled && !clear_unresolved)
                .and_then(|resume| {
                    resume
                        .store
                        .saved()
                        .into_iter()
                        .find(|saved| saved.id == session.id)
                });
            let title = kept
                .as_ref()
                .map(|saved| saved.title.clone())
                .unwrap_or_else(|| identity.title.clone());
            let resume_command = kept
                .as_ref()
                .map(|saved| display_command(&saved.record.argv));
            let saved_record = kept.as_ref().map(|saved| saved.record.clone());
            {
                let mut hub = self.lock();
                if hub.terminals.iter().any(|live| live.entry.id == session.id) {
                    continue;
                }
                hub.terminals.push(Live {
                    owner: owner.clone(),
                    entry: TerminalEntry {
                        id: session.id.clone(),
                        request_id: identity.request_id,
                        title,
                        kind: session.spec.kind.clone(),
                        channel_id: identity.channel_id,
                        conversation_id: identity.conversation_id,
                        folder: session.spec.folder.display().to_string(),
                        shell: session.spec.shell.display().to_string(),
                        runs_on: identity.runs_on,
                        started_at_ms: identity.started_at_ms,
                        ended,
                        program_status,
                        resume_command,
                        resumed_at_ms: None,
                    },
                    saved: saved_record,
                    running: Process::Started(running),
                    views: HashMap::new(),
                    size_owner: None,
                    size: session.spec.size,
                });
                self.announce(&mut hub, &owner);
            }
            let _ = self.apply_record(
                &id,
                super::super::record::RecordEvent::Adopt {
                    helper_title: identity.title.clone(),
                },
            );
        }
        {
            let mut hub = self.lock();
            for session in sessions {
                if hub.terminals.iter().any(|live| live.entry.id == session.id) {
                    hub.omitted.remove(&session.id);
                }
            }
        }
        let stale: Vec<String> = {
            let hub = self.lock();
            hub.terminals
                .iter()
                .filter(|live| {
                    matches!(live.running, Process::Started(_))
                        && live.entry.ended.is_none()
                        && !hub.omitted.contains(&live.entry.id)
                        && !sessions.iter().any(|session| session.id == live.entry.id)
                })
                .map(|live| live.entry.id.clone())
                .collect()
        };
        for id in stale {
            self.settle_termination(&id, super::super::record::RecordEvent::InventoryDropped);
            self.take_running(&id, None);
        }
    }

    pub(super) fn reconcile_session(&self, session: &ipc::InventorySession) {
        let already_ended = self
            .lock()
            .terminals
            .iter()
            .any(|live| live.entry.id == session.id && live.entry.ended.is_some());
        if already_ended && matches!(session.life, ipc::SessionLife::Running) {
            return;
        }
        if let ipc::SessionLife::Exited { status } = &session.life {
            if !already_ended {
                self.ended(&session.id, *status, session.program_status.clone());
            }
        } else {
            self.program_status_changed(&session.id, session.program_status.clone());
        }
        self.apply_resume(&session.id, session);
        self.apply_recorded_fit(session);
    }

    fn apply_recorded_fit(&self, session: &ipc::InventorySession) {
        let lease = self.terminal_gate(&session.id);
        let Ok(_held) = lease.gate.try_lock() else {
            return;
        };
        let helper_title = {
            let mut hub = self.lock();
            let Some(live) = hub
                .terminals
                .iter_mut()
                .find(|live| live.entry.id == session.id)
            else {
                return;
            };
            live.size = session.spec.size;
            session
                .spec
                .identity
                .as_ref()
                .map(|identity| identity.title.clone())
        };
        if let Some(helper_title) = helper_title {
            let _ = self.apply_record(
                &session.id,
                super::super::record::RecordEvent::InventoryRunning { helper_title },
            );
        }
    }

    fn apply_resume(&self, id: &str, session: &ipc::InventorySession) {
        if matches!(session.life, ipc::SessionLife::Exited { .. }) {
            self.settle_termination(id, super::super::record::RecordEvent::InventoryExited);
        }
    }

    pub fn restore_when_ready(&self, limit: std::time::Duration) -> bool {
        let Some(engine) = &self.engine else {
            return false;
        };
        if !engine.wait_ready(limit) {
            return false;
        }
        if self.snapshot_applied.load(Ordering::Acquire) {
            return true;
        }
        self.restore()
    }

    pub(super) fn finish_restore(&self, id: &str, outcome: RestoreOpen) {
        let deferred = {
            let mut hub = self.lock();
            hub.restoring.remove(id);
            let mut kept = Vec::new();
            hub.deferred.retain(|(deferred_id, event)| {
                if deferred_id == id {
                    kept.push(event.clone());
                    false
                } else {
                    true
                }
            });
            kept
        };
        if outcome == RestoreOpen::Failed {
            let _ = self.apply_record(id, super::super::record::RecordEvent::RestoreFailed);
        }
        for event in deferred {
            match event {
                DeferredDuringRestore::Resume(change) => self.resume_changed(id, change),
                DeferredDuringRestore::ResumeClear { epoch, token } => {
                    self.helper_resume_clear(id, epoch, token);
                }
                DeferredDuringRestore::Ended {
                    status,
                    program_status,
                } => self.ended(id, status, program_status),
            }
        }
        if let Some(resume) = &self.resume {
            resume.wake.notify_all();
        }
    }
}
