use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex, PoisonError,
};

use crate::application::{
    EgressConnectionEvent, EgressDecisionEvent, SandboxAudit, SandboxAuditError, SandboxAuditEvent,
    UploadEndedEvent,
};

#[derive(Clone, Default)]
pub struct MemorySandboxAudit {
    events: Arc<Mutex<Vec<SandboxAuditEvent>>>,
    egress: Arc<Mutex<Vec<EgressDecisionEvent>>>,
    connections: Arc<Mutex<Vec<EgressConnectionEvent>>>,
    uploads: Arc<Mutex<Vec<UploadEndedEvent>>>,
    failing: Arc<AtomicBool>,
}

impl MemorySandboxAudit {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn events(&self) -> Vec<SandboxAuditEvent> {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn egress_decisions(&self) -> Vec<EgressDecisionEvent> {
        self.egress
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn connections(&self) -> Vec<EgressConnectionEvent> {
        self.connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn uploads_ended(&self) -> Vec<UploadEndedEvent> {
        self.uploads
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn fail(&self, failing: bool) {
        self.failing.store(failing, Ordering::SeqCst);
    }
}

pub const MAX_KEPT_EVENTS: usize = 10_000;

fn keep<T>(events: &Mutex<Vec<T>>, event: T, kind: &str) {
    let mut events = events.lock().unwrap_or_else(PoisonError::into_inner);
    if events.len() >= MAX_KEPT_EVENTS {
        let over = events.len() + 1 - MAX_KEPT_EVENTS / 2;
        events.drain(..over);
        tracing::warn!(
            kind,
            dropped = over,
            kept = events.len(),
            "the in-memory sandbox audit dropped its oldest events"
        );
    }
    events.push(event);
}

impl SandboxAudit for MemorySandboxAudit {
    fn record(&self, event: SandboxAuditEvent) -> Result<(), SandboxAuditError> {
        if self.failing.load(Ordering::SeqCst) {
            return Err(SandboxAuditError("the memory audit is failing".to_owned()));
        }
        keep(&self.events, event, "lifecycle");
        Ok(())
    }

    fn upload_ended(&self, event: UploadEndedEvent) -> Result<(), SandboxAuditError> {
        if self.failing.load(Ordering::SeqCst) {
            return Err(SandboxAuditError("the memory audit is failing".to_owned()));
        }
        keep(&self.uploads, event, "upload ended");
        Ok(())
    }

    fn egress(&self, event: EgressDecisionEvent) -> Result<(), SandboxAuditError> {
        if self.failing.load(Ordering::SeqCst) {
            return Err(SandboxAuditError("the memory audit is failing".to_owned()));
        }
        keep(&self.egress, event, "egress decision");
        Ok(())
    }

    fn connection(&self, event: EgressConnectionEvent) -> Result<(), SandboxAuditError> {
        if self.failing.load(Ordering::SeqCst) {
            return Err(SandboxAuditError("the memory audit is failing".to_owned()));
        }
        keep(&self.connections, event, "egress connection");
        Ok(())
    }
}
