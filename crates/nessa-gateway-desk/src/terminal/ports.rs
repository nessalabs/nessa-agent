use super::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub trait EngineEvents: Send + Sync {
    fn exited(&self, terminal: &str, status: Option<i32>, program_status: Option<ProgramStatus>);
    fn thread_ended(&self, terminal: &str);
    fn program_status(&self, terminal: &str, status: Option<ProgramStatus>);
    fn resume(&self, _terminal: &str, _change: ResumeChange) {}
    fn processes(&self) -> Arc<dyn Processes> {
        Arc::new(SystemProcesses)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordedRename {
    pub token: u64,
    pub title: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionClose {
    Local,
    Confirmed,
}

pub trait RunningTerminal: Send + Sync {
    fn send(&self, command: EngineCommand) -> Result<(), TerminalError>;
}

pub trait TerminalEngine: Send + Sync {
    fn start(
        &self,
        id: &str,
        spec: &StartSpec,
        events: Arc<dyn EngineEvents>,
    ) -> Result<Box<dyn RunningTerminal>, TerminalError>;

    fn inventory(&self) -> Option<Vec<super::ipc::InventorySession>> {
        None
    }

    fn omitted(&self) -> Vec<String> {
        Vec::new()
    }

    fn on_inventory(&self, _hook: super::ipc::InventoryHook) {}

    fn is_current_frame(&self, _epoch: u64) -> bool {
        false
    }

    fn acknowledge_resume_clear(&self, _epoch: u64, _id: String, _token: u64) {}

    fn note_inventory_applied(&self) {}

    fn wait_ready(&self, limit: std::time::Duration) -> bool {
        let _ = limit;
        false
    }

    fn prepare_open(&self) -> Result<(), TerminalError> {
        Ok(())
    }

    fn on_frames(
        &self,
        _hook: std::sync::Arc<dyn Fn(u64, super::ipc::HelperMessage) + Send + Sync>,
    ) {
    }

    fn apply_frame(&self, _epoch: u64, _message: super::ipc::HelperMessage) {}

    fn mark_saturated(&self, _epoch: u64, _id: &str, _connection: u64, _view: &str) {}

    fn retry_close(&self, _id: &str) {}

    fn close_session(&self, id: &str) -> Result<SessionClose, TerminalError> {
        let _ = id;
        Ok(SessionClose::Local)
    }

    fn rename_session(
        &self,
        id: &str,
        title: &str,
    ) -> Result<Option<RecordedRename>, TerminalError> {
        let _ = (id, title);
        Ok(None)
    }

    fn bind(
        &self,
        id: &str,
        events: Arc<dyn EngineEvents>,
    ) -> Result<Box<dyn RunningTerminal>, TerminalError> {
        let _ = (id, events);
        Err(TerminalError::Unavailable)
    }
}

pub trait TerminalClock: Send + Sync {
    fn now_ms(&self) -> u64;
}

pub struct SystemTerminalClock;

impl TerminalClock for SystemTerminalClock {
    fn now_ms(&self) -> u64 {
        nessa_timer::clock::wall_now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis() as u64)
            .unwrap_or(0)
    }
}

pub trait TerminalHost: Send + Sync {
    fn folder(&self, folder: &Path) -> Option<PathBuf>;
    fn login_shell(&self) -> PathBuf;
}
