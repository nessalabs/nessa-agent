use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex, PoisonError,
};

use crate::application::{SandboxAudit, SandboxAuditError, SandboxAuditEvent};

#[derive(Clone, Default)]
pub struct MemorySandboxAudit {
    events: Arc<Mutex<Vec<SandboxAuditEvent>>>,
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

    pub fn fail(&self, failing: bool) {
        self.failing.store(failing, Ordering::SeqCst);
    }
}

impl SandboxAudit for MemorySandboxAudit {
    fn record(&self, event: SandboxAuditEvent) -> Result<(), SandboxAuditError> {
        if self.failing.load(Ordering::SeqCst) {
            return Err(SandboxAuditError("the memory audit is failing".to_owned()));
        }
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(event);
        Ok(())
    }
}
