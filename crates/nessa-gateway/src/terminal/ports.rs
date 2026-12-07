//! The seams terminals run on: the engine that starts them, the events it
//! reports back, the clock, and the machine's folders and login shell.
use super::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What an engine tells the hub about a terminal it runs.
pub trait EngineEvents: Send + Sync {
    /// The program ended, along with its post-exit OSC 7501 status (live states dropped).
    fn exited(&self, terminal: &str, status: Option<i32>, program_status: Option<ProgramStatus>);
    /// The engine thread has ended. Drop `terminal` if the hub still lists it.
    fn thread_ended(&self, terminal: &str);
    /// The terminal's effective OSC 7501 program status changed.
    fn program_status(&self, terminal: &str, status: Option<ProgramStatus>);
    /// The shell reported an OSC 7577 command. The helper does not store it.
    /// `revision` is unused; the gateway store is the only copy.
    fn resume(&self, _terminal: &str, _change: ResumeChange, _revision: u64) {}
    /// What reads the processes a resume report names.
    fn processes(&self) -> Arc<dyn Processes> {
        Arc::new(SystemProcesses)
    }
}

/// The title the helper recorded for one rename, and which request it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordedRename {
    pub token: u64,
    pub title: String,
}

/// Who records that a close landed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionClose {
    /// This engine has no helper record. The hub closes the terminal it holds.
    Local,
    /// The helper record no longer has the session.
    Confirmed,
}

/// A running terminal's engine side.
pub trait RunningTerminal: Send + Sync {
    /// Ask its thread; a thread that has gone ignores it.
    fn send(&self, command: EngineCommand) -> Result<(), TerminalError>;
}

/// What starts terminals. The Ghostty engine in a build with terminals.
pub trait TerminalEngine: Send + Sync {
    fn start(
        &self,
        id: &str,
        spec: &StartSpec,
        events: Arc<dyn EngineEvents>,
    ) -> Result<Box<dyn RunningTerminal>, TerminalError>;

    /// Sessions the helper still has. `None` until it has answered; an empty
    /// vec is a helper with no sessions, not a helper that has not answered.
    fn inventory(&self) -> Option<Vec<super::ipc::InventorySession>> {
        None
    }

    /// Sessions the helper still has but could not describe in one frame.
    /// They are not absent.
    fn omitted(&self) -> Vec<String> {
        Vec::new()
    }

    /// Called with each completed inventory. On the helper reader this only
    /// enqueues. The lane applies that input, then calls
    /// [`TerminalEngine::note_inventory_applied`] before it reads the next one.
    fn on_inventory(&self, _hook: super::ipc::InventoryHook) {}

    fn is_current_frame(&self, _epoch: u64) -> bool {
        false
    }

    fn acknowledge_resume_clear(&self, _epoch: u64, _id: String, _token: u64) {}

    /// The lane has finished the inventory input. Publish ready.
    fn note_inventory_applied(&self) {}

    /// Block until the helper has answered, or until `limit`.
    fn wait_ready(&self, limit: std::time::Duration) -> bool {
        let _ = limit;
        false
    }

    /// Wait until an open may send, before that open takes the lane.
    /// Ready is published by the inventory input, so this wait is not an input.
    fn prepare_open(&self) -> Result<(), TerminalError> {
        Ok(())
    }

    /// The reader forwards every raw frame here, in arrival order, with the
    /// link epoch the frame arrived on.
    fn on_frames(
        &self,
        _hook: std::sync::Arc<dyn Fn(u64, super::ipc::HelperMessage) + Send + Sync>,
    ) {
    }

    /// Apply one forwarded frame that arrived on `epoch`. The lane calls
    /// this; the reader does not. `epoch` is the link from arrival, not the
    /// link at apply time.
    fn apply_frame(&self, _epoch: u64, _message: super::ipc::HelperMessage) {}

    /// The queued output for one view was dropped. Ask the helper for a
    /// full frame. It does not wait.
    fn mark_saturated(&self, _epoch: u64, _id: &str, _connection: u64, _view: &str) {}

    /// Ask the helper to end `id` again. It does not wait: the caller may be
    /// the lane, and the answer is itself a lane input.
    fn retry_close(&self, _id: &str) {}

    /// Ask the helper to drop `id`. `Local` means this engine has no helper
    /// record, so the hub closes the running terminal itself. `Confirmed`
    /// means the helper record no longer has the session.
    fn close_session(&self, id: &str) -> Result<SessionClose, TerminalError> {
        let _ = id;
        Ok(SessionClose::Local)
    }

    /// Write `title` onto the helper record. `Ok(None)` means there is no
    /// helper record to update. `Ok(Some)` is the title that record now
    /// holds for this request.
    fn rename_session(
        &self,
        id: &str,
        title: &str,
    ) -> Result<Option<RecordedRename>, TerminalError> {
        let _ = (id, title);
        Ok(None)
    }

    /// A session the helper already has. Does not spawn.
    fn bind(
        &self,
        id: &str,
        events: Arc<dyn EngineEvents>,
    ) -> Result<Box<dyn RunningTerminal>, TerminalError> {
        let _ = (id, events);
        Err(TerminalError::Unavailable)
    }
}

/// Milliseconds since the epoch, injected so tests can fix it.
pub trait TerminalClock: Send + Sync {
    fn now_ms(&self) -> u64;
}

/// The system clock.
pub struct SystemTerminalClock;

impl TerminalClock for SystemTerminalClock {
    fn now_ms(&self) -> u64 {
        crate::timer::clock::wall_now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis() as u64)
            .unwrap_or(0)
    }
}

/// What `terminal.open` reads from this machine before a terminal starts.
pub trait TerminalHost: Send + Sync {
    /// `folder` by its real path, when it is a folder that is there.
    fn folder(&self, folder: &Path) -> Option<PathBuf>;
    /// The person's login shell.
    fn login_shell(&self) -> PathBuf;
}
