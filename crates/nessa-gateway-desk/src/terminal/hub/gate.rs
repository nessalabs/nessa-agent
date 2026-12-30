use super::*;
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};

pub struct ResumeParts {
    pub store: Arc<dyn ResumeStore>,
    pub processes: Arc<dyn Processes>,
}

pub(super) struct ResumeBody {
    pub(super) settings: ResumeSettings,
    pub(super) phase: ResumePhase,
    pub(super) pending: HashMap<String, ResumePending>,
    pub(super) frozen: bool,
    pub(super) owner: Option<std::thread::ThreadId>,
    pub(super) depth: u32,
}

pub(super) struct Resume {
    pub(super) store: Arc<dyn ResumeStore>,
    pub(super) processes: Arc<dyn Processes>,
    pub(super) body: Mutex<ResumeBody>,
    pub(super) wake: Condvar,
    #[cfg(test)]
    pub(super) resume_window: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    #[cfg(test)]
    pub(super) admission_window: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

pub(crate) struct ResumeHold<'a> {
    pub(super) resume: &'a Resume,
}

impl Drop for ResumeHold<'_> {
    fn drop(&mut self) {
        let mut body = self
            .resume
            .body
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        body.depth = body.depth.saturating_sub(1);
        if body.depth == 0 {
            body.owner = None;
            self.resume.wake.notify_all();
        }
    }
}

impl Resume {
    pub(super) fn body(&self) -> std::sync::MutexGuard<'_, ResumeBody> {
        self.body
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(super) fn hold(&self) -> ResumeHold<'_> {
        let id = std::thread::current().id();
        let mut body = self.body();
        while body.depth > 0 && body.owner != Some(id) {
            body = self
                .wake
                .wait(body)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
        body.owner = Some(id);
        body.depth += 1;
        drop(body);
        ResumeHold { resume: self }
    }

    pub(super) fn settings(&self) -> ResumeSettings {
        self.body().settings.clone()
    }

    pub(super) fn phase(&self) -> ResumePhase {
        self.body().phase.clone()
    }

    pub(super) fn frozen(&self) -> bool {
        self.body().frozen
    }

    pub(super) fn held_by_current_thread(&self) -> bool {
        let body = self.body();
        body.depth > 0 && body.owner == Some(std::thread::current().id())
    }

    pub(super) fn set_frozen(&self, frozen: bool) {
        self.body().frozen = frozen;
    }

    pub(super) fn pending_map(&self) -> HashMap<String, ResumePending> {
        self.body().pending.clone()
    }

    pub(super) fn pending_of(&self, id: &str) -> Option<ResumePending> {
        self.body().pending.get(id).cloned()
    }

    pub(super) fn pending_entries(&self) -> Vec<(String, ResumePending)> {
        self.body()
            .pending
            .iter()
            .map(|(id, pending)| (id.clone(), pending.clone()))
            .collect()
    }

    pub(super) fn pending_list(pending: &HashMap<String, ResumePending>) -> Vec<PendingEntry> {
        let mut entries: Vec<PendingEntry> = pending
            .iter()
            .map(|(id, pending)| PendingEntry {
                id: id.clone(),
                pending: pending.clone(),
            })
            .collect();
        entries.sort_by(|left, right| left.id.cmp(&right.id));
        entries
    }

    pub(super) fn commit(&self, write: ResumeWrite) -> Result<(), String> {
        let result = self.store.commit(&write);
        if result.is_ok() {
            let mut body = self.body();
            if let Some(settings) = &write.settings {
                body.settings = settings.clone();
            }
            if let Some(phase) = &write.phase {
                body.phase = phase.clone();
            }
            if let Some(pending) = &write.pending {
                body.pending = pending
                    .iter()
                    .map(|entry| (entry.id.clone(), entry.pending.clone()))
                    .collect();
            }
        }
        result
    }
}

pub(super) struct TerminalGate {
    pub(super) state: Mutex<GateState>,
    pub(super) wake: Condvar,
}

pub(super) struct GateState {
    pub(super) owner: Option<std::thread::ThreadId>,
    pub(super) depth: u32,
    pub(super) users: u32,
}

pub(super) struct GateGuard<'a> {
    gate: &'a TerminalGate,
}

impl TerminalGate {
    pub(super) fn new() -> Self {
        Self {
            state: Mutex::new(GateState {
                owner: None,
                depth: 0,
                users: 0,
            }),
            wake: Condvar::new(),
        }
    }

    pub(super) fn lock(&self) -> GateGuard<'_> {
        self.enter(true)
            .expect("waiting for a terminal transaction does not give up")
    }

    pub(super) fn try_lock(&self) -> Result<GateGuard<'_>, ()> {
        self.enter(false)
    }

    fn enter(&self, wait: bool) -> Result<GateGuard<'_>, ()> {
        let me = std::thread::current().id();
        let mut state = if wait {
            self.state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        } else {
            self.state.try_lock().map_err(|_| ())?
        };
        loop {
            if state.owner.is_none() || state.owner == Some(me) {
                if state.owner == Some(me) {
                    state.depth += 1;
                } else {
                    state.owner = Some(me);
                    state.depth = 1;
                }
                return Ok(GateGuard { gate: self });
            }
            if !wait {
                return Err(());
            }
            state = self
                .wake
                .wait(state)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }
}

pub(super) struct GateLease {
    pub(super) id: String,
    pub(super) gate: Arc<TerminalGate>,
    pub(super) hub: std::sync::Weak<TerminalHub>,
}

impl Drop for GateLease {
    fn drop(&mut self) {
        if let Some(hub) = self.hub.upgrade() {
            hub.release_terminal_gate(&self.id, &self.gate);
        }
    }
}

impl Drop for GateGuard<'_> {
    fn drop(&mut self) {
        let mut state = self
            .gate
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.depth = state.depth.saturating_sub(1);
        if state.depth == 0 {
            state.owner = None;
            self.gate.wake.notify_one();
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedProgram {
    pub terminal_id: String,
    pub title: String,
    pub command: String,
    pub folder: Option<String>,
    pub saved_at_ms: u64,
    pub comes_back: bool,
    pub open: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResumeSettingsError {
    Unavailable,
    Invalid(RuleError),
    Storage(String),
}

impl TerminalHub {
    pub(super) fn terminal_gate(&self, id: &str) -> GateLease {
        let mut gates = self
            .terminal_gates
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let gate = gates
            .entry(id.to_owned())
            .or_insert_with(|| Arc::new(TerminalGate::new()))
            .clone();
        {
            let mut state = gate
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.users = state.users.saturating_add(1);
        }
        GateLease {
            id: id.to_owned(),
            gate,
            hub: self.me.clone(),
        }
    }

    pub(super) fn release_terminal_gate(&self, id: &str, gate: &Arc<TerminalGate>) {
        let mut gates = self
            .terminal_gates
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut state = gate
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.users = state.users.saturating_sub(1);
        if state.users == 0
            && state.owner.is_none()
            && gates.get(id).is_some_and(|held| Arc::ptr_eq(held, gate))
        {
            gates.remove(id);
        }
    }

    pub(super) fn with_terminal_tx<T>(&self, id: &str, body: impl FnOnce() -> T) -> T {
        let lease = self.terminal_gate(id);
        let _held = lease.gate.lock();
        body()
    }

    pub(super) fn hold_outside_restoration<'a>(&self, resume: &'a Resume) -> ResumeHold<'a> {
        let caller = std::thread::current().id();
        loop {
            let mut body = resume.body();
            while body.depth > 0 && body.owner != Some(caller) {
                body = resume
                    .wake
                    .wait(body)
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
            }
            if self.lock().restoring.is_empty() {
                body.owner = Some(caller);
                body.depth += 1;
                drop(body);
                return ResumeHold { resume };
            }
            let _waiting = resume
                .wake
                .wait(body)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }

    #[cfg(test)]
    pub(crate) fn gate_count(&self) -> usize {
        self.terminal_gates
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len()
    }
}
