use super::*;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Condvar, Mutex};
use tokio::sync::watch;

mod apply;
mod gate;
mod inventory;
mod lifecycle;
mod resume;
mod views;

#[cfg(test)]
pub(crate) use gate::ResumeHold;
use gate::{Resume, ResumeBody, TerminalGate};
pub use gate::{ResumeParts, ResumeSettingsError, SavedProgram};
pub use views::{TerminalLink, TerminalSignals};

enum Process {
    Starting(Vec<EngineCommand>),
    Started(Box<dyn RunningTerminal>),
}

impl Process {
    fn send(&mut self, command: EngineCommand) -> Result<(), TerminalError> {
        match self {
            Self::Starting(waiting) => {
                waiting.push(command);
                Ok(())
            }
            Self::Started(running) => running.send(command),
        }
    }
}

struct Live {
    owner: TerminalOwner,
    entry: TerminalEntry,
    saved: Option<SavedRecord>,
    running: Process,
    views: HashMap<ViewKey, GridSize>,
    size_owner: Option<ViewKey>,
    size: GridSize,
}

#[derive(Default)]
struct Hub {
    terminals: Vec<Live>,
    links: HashMap<u64, (TerminalOwner, Arc<watch::Sender<u64>>)>,
    closed: bool,
    omitted: HashSet<String>,
    unresolved_resume_clears: HashSet<String>,
    restoring: HashSet<String>,
    deferred: Vec<(String, DeferredDuringRestore)>,
}

#[derive(Clone)]
enum DeferredDuringRestore {
    Resume(ResumeChange),
    ResumeClear {
        epoch: u64,
        token: u64,
    },
    Ended {
        status: Option<i32>,
        program_status: Option<ProgramStatus>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RestoreOpen {
    Started,
    Unavailable,
    Failed,
}

struct Restoration<'a> {
    hub: &'a TerminalHub,
    id: String,
}

impl Drop for Restoration<'_> {
    fn drop(&mut self) {
        let removed = self.hub.lock().restoring.remove(&self.id);
        if removed {
            if let Some(resume) = &self.hub.resume {
                resume.wake.notify_all();
            }
        }
    }
}

struct QueuedOutput {
    bytes: usize,
    saturated: HashSet<ViewKey>,
}

const FIRST_OWN_LINK: u64 = 1 << 63;

pub struct TerminalHub {
    engine: Option<Arc<dyn TerminalEngine>>,
    clock: Arc<dyn TerminalClock>,
    resume: Option<Resume>,
    hub: Mutex<Hub>,
    changes: watch::Sender<u64>,
    own_links: AtomicU64,
    snapshot_applied: AtomicBool,
    adopt_tx: Mutex<()>,
    terminal_gates: Mutex<HashMap<String, Arc<TerminalGate>>>,
    lane_tx: std::sync::mpsc::Sender<super::lane::Job>,
    facts: Option<super::lane::LaneEngine>,
    queued_output: Mutex<HashMap<String, QueuedOutput>>,
    #[cfg(test)]
    before_saved_write: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    #[cfg(test)]
    before_title_reconcile: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    #[cfg(test)]
    title_reconcile: Mutex<Option<std::thread::JoinHandle<()>>>,
    me: std::sync::Weak<TerminalHub>,
}

struct HubEvents(std::sync::Weak<TerminalHub>);

impl EngineEvents for HubEvents {
    fn exited(&self, terminal: &str, status: Option<i32>, program_status: Option<ProgramStatus>) {
        let Some(hub) = self.0.upgrade() else {
            return;
        };
        let terminal = terminal.to_owned();
        hub.post(move |hub| hub.ended(&terminal, status, program_status));
    }

    fn thread_ended(&self, terminal: &str) {
        let Some(hub) = self.0.upgrade() else {
            return;
        };
        let terminal = terminal.to_owned();
        hub.post(move |hub| hub.thread_ended(&terminal));
    }

    fn program_status(&self, terminal: &str, status: Option<ProgramStatus>) {
        let Some(hub) = self.0.upgrade() else {
            return;
        };
        let terminal = terminal.to_owned();
        hub.post(move |hub| hub.program_status_changed(&terminal, status));
    }

    fn resume(&self, terminal: &str, change: ResumeChange) {
        let Some(hub) = self.0.upgrade() else {
            return;
        };
        if hub
            .resume
            .as_ref()
            .is_some_and(|resume| resume.held_by_current_thread())
        {
            hub.resume_changed(terminal, change);
            return;
        }
        let terminal = terminal.to_owned();
        hub.post(move |hub| hub.resume_changed(&terminal, change));
    }

    fn processes(&self) -> Arc<dyn Processes> {
        self.0
            .upgrade()
            .and_then(|hub| hub.resume.as_ref().map(|resume| resume.processes.clone()))
            .unwrap_or_else(|| Arc::new(SystemProcesses))
    }
}

#[derive(Clone, Debug)]
pub struct OpenRequest {
    pub owner: TerminalOwner,
    pub request_id: String,
    pub channel_id: Option<String>,
    pub conversation_id: Option<String>,
    pub folder: PathBuf,
    pub runs_on: String,
    pub kind: TerminalKind,
    pub size: GridSize,
    pub reopen: Option<Reopened>,
}

impl TerminalHub {
    pub fn new(
        engine: Option<Arc<dyn TerminalEngine>>,
        clock: Arc<dyn TerminalClock>,
    ) -> Arc<Self> {
        Self::with_resume(engine, clock, None)
    }

    pub fn with_resume(
        engine: Option<Arc<dyn TerminalEngine>>,
        clock: Arc<dyn TerminalClock>,
        resume: Option<ResumeParts>,
    ) -> Arc<Self> {
        let resume = resume.map(|parts| {
            let initial = parts.store.settings();
            let loaded = parts.store.record();
            let phase = match loaded.phase {
                ResumePhase::Reconciling { .. } => loaded.phase,
                _ => ResumePhase::Starting,
            };
            Resume {
                store: parts.store,
                processes: parts.processes,
                body: Mutex::new(ResumeBody {
                    settings: initial,
                    phase,
                    pending: loaded
                        .pending
                        .into_iter()
                        .map(|entry| (entry.id, entry.pending))
                        .collect(),
                    frozen: false,
                    owner: None,
                    depth: 0,
                }),
                wake: Condvar::new(),
                #[cfg(test)]
                resume_window: Mutex::new(None),
                #[cfg(test)]
                admission_window: Mutex::new(None),
            }
        });
        let hooked = engine.clone();
        let (lane_tx, lane_rx) = std::sync::mpsc::channel();
        let hub = Arc::new_cyclic(|me| Self {
            engine,
            clock,
            resume,
            hub: Mutex::new(Hub::default()),
            changes: watch::channel(0).0,
            own_links: AtomicU64::new(FIRST_OWN_LINK),
            snapshot_applied: AtomicBool::new(false),
            adopt_tx: Mutex::new(()),
            terminal_gates: Mutex::new(HashMap::new()),
            lane_tx,
            facts: hooked
                .as_ref()
                .map(|engine| super::lane::LaneEngine::new(Arc::clone(engine))),
            queued_output: Mutex::new(HashMap::new()),
            #[cfg(test)]
            before_saved_write: Mutex::new(None),
            #[cfg(test)]
            before_title_reconcile: Mutex::new(None),
            #[cfg(test)]
            title_reconcile: Mutex::new(None),
            me: me.clone(),
        });
        let lane_hub = Arc::downgrade(&hub);
        std::thread::Builder::new()
            .name("terminal-lane".into())
            .spawn(move || super::lane::run(lane_hub, lane_rx))
            .expect("terminal lane");
        if let Some(engine) = hooked {
            let weak = Arc::downgrade(&hub);
            engine.on_frames(Arc::new(move |epoch, message| {
                let Some(hub) = weak.upgrade() else {
                    return;
                };
                hub.enqueue_frame(epoch, message);
            }));
            let weak = Arc::downgrade(&hub);
            engine.on_inventory(Arc::new(move |sessions, omitted| {
                let Some(hub) = weak.upgrade() else {
                    return;
                };
                hub.post(move |hub| hub.finish_inventory(sessions, omitted));
            }));
        }
        hub
    }

    fn on_lane<T: Send + 'static>(&self, job: impl FnOnce(&Self) -> T + Send + 'static) -> T {
        if super::lane::on_this_thread() {
            return job(self);
        }
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        self.lane_tx
            .send(Box::new(move |hub| {
                let value = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(hub)));
                super::lane::drain(hub);
                let _ = tx.send(value);
            }))
            .expect("terminal lane stopped");
        match rx
            .recv()
            .unwrap_or_else(|_| panic!("terminal lane stopped"))
        {
            Ok(value) => value,
            Err(payload) => std::panic::resume_unwind(payload),
        }
    }

    fn enqueue_frame(&self, epoch: u64, message: HelperMessage) {
        let HelperMessage::Output {
            id,
            connection,
            view,
            messages,
        } = &message
        else {
            self.post(move |hub| hub.apply_forwarded(epoch, message));
            return;
        };
        let bytes = messages
            .iter()
            .map(|message| message.to_string().len())
            .sum::<usize>();
        let mut queued = self
            .queued_output
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let slot = queued.entry(id.clone()).or_insert(QueuedOutput {
            bytes: 0,
            saturated: HashSet::new(),
        });
        if slot.bytes > 0 && slot.bytes.saturating_add(bytes) > super::lane::QUEUED_OUTPUT_CAP {
            let key = ViewKey {
                connection: *connection,
                view: view.clone(),
            };
            if slot.saturated.insert(key) {
                let id = id.clone();
                let view = view.clone();
                let connection = *connection;
                drop(queued);
                self.post(move |hub| {
                    if let Some(facts) = &hub.facts {
                        facts.mark_saturated(epoch, &id, connection, &view);
                    }
                });
            }
            return;
        }
        slot.bytes = slot.bytes.saturating_add(bytes);
        let release = id.clone();
        drop(queued);
        self.post(move |hub| {
            hub.apply_forwarded(epoch, message);
            hub.release_output(&release, bytes);
        });
    }

    fn apply_forwarded(&self, epoch: u64, message: HelperMessage) {
        if let Some(facts) = &self.facts {
            match message {
                HelperMessage::ResumeClear { id, token } => {
                    self.helper_resume_clear(&id, epoch, token);
                }
                message => facts.apply_frame(epoch, message),
            }
        }
    }

    fn release_output(&self, id: &str, bytes: usize) {
        let mut queued = self
            .queued_output
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(slot) = queued.get_mut(id) else {
            return;
        };
        slot.bytes = slot.bytes.saturating_sub(bytes);
        if slot.bytes == 0 {
            slot.saturated.clear();
        }
    }

    fn post(&self, job: impl FnOnce(&Self) + Send + 'static) {
        if super::lane::on_this_thread() {
            super::lane::defer(Box::new(job));
        } else if super::lane::reader_thread() {
            self.lane_tx
                .send(Box::new(job))
                .expect("terminal lane stopped");
        } else {
            self.on_lane(job);
        }
    }

    fn finish_inventory(
        &self,
        sessions: Vec<crate::terminal::ipc::InventorySession>,
        omitted: Vec<String>,
    ) {
        self.sync_retention_after_inventory(sessions, omitted);
        if let Some(facts) = &self.facts {
            facts.note_inventory_applied();
        }
    }

    #[cfg(test)]
    pub(crate) fn finish_lane(&self) {
        self.on_lane(|_| {});
    }

    #[cfg(test)]
    pub(crate) fn run_on_lane<T: Send + 'static>(
        &self,
        job: impl FnOnce(&Self) -> T + Send + 'static,
    ) -> T {
        self.on_lane(job)
    }

    #[cfg(test)]
    pub(crate) fn arm_before_saved_write(&self, window: impl FnOnce() + Send + 'static) {
        *self
            .before_saved_write
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Box::new(window));
    }

    #[cfg(test)]
    pub(crate) fn probe_resume_unlocked(&self) {
        if let Some(resume) = &self.resume {
            drop(resume.hold());
        }
    }

    #[cfg(test)]
    pub(crate) fn finish_title_reconcile(&self) {
        let handle = self
            .title_reconcile
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(handle) = handle {
            let _ = handle.join();
        }
    }

    #[cfg(test)]
    pub(crate) fn arm_title_reconcile(&self, hook: Box<dyn FnOnce() + Send>) {
        *self
            .before_title_reconcile
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(hook);
    }

    pub fn available(&self) -> bool {
        self.engine.is_some()
    }

    pub fn changes(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Hub> {
        self.hub
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn list(&self, owner: &TerminalOwner) -> Vec<TerminalEntry> {
        self.lock()
            .terminals
            .iter()
            .filter(|live| &live.owner == owner && matches!(live.running, Process::Started(_)))
            .map(|live| live.entry.clone())
            .collect()
    }

    pub fn open_count(&self) -> usize {
        self.lock()
            .terminals
            .iter()
            .filter(|live| live.entry.ended.is_none())
            .count()
    }

    pub fn close_if_idle(&self) -> bool {
        let mut hub = self.lock();
        if hub.terminals.iter().any(|live| live.entry.ended.is_none()) {
            return false;
        }
        hub.closed = true;
        true
    }

    pub fn reopen(&self) {
        self.lock().closed = false;
    }

    fn announce(&self, hub: &mut Hub, owner: &TerminalOwner) {
        self.changes.send_modify(|tick| *tick += 1);
        for (listener, listed) in hub.links.values() {
            if listener == owner {
                listed.send_modify(|tick| *tick = tick.wrapping_add(1));
            }
        }
    }

    fn with_terminal<T>(
        &self,
        owner: &TerminalOwner,
        id: &str,
        act: impl FnOnce(&mut Live) -> Result<T, TerminalError>,
    ) -> Result<T, TerminalError> {
        let mut hub = self.lock();
        let live = hub
            .terminals
            .iter_mut()
            .find(|live| live.entry.id == id && &live.owner == owner)
            .ok_or(TerminalError::NotFound)?;
        act(live)
    }

    fn drop_saved_memory(&self, id: &str) {
        let mut hub = self.lock();
        let Some(live) = hub.terminals.iter_mut().find(|live| live.entry.id == id) else {
            return;
        };
        live.saved = None;
        if live.entry.resume_command.take().is_some() {
            let owner = live.owner.clone();
            self.announce(&mut hub, &owner);
        }
    }

    fn show_title(&self, id: &str, title: String) {
        let mut hub = self.lock();
        let Some(live) = hub.terminals.iter_mut().find(|live| live.entry.id == id) else {
            return;
        };
        if live.entry.title == title {
            return;
        }
        live.entry.title = title;
        let owner = live.owner.clone();
        self.announce(&mut hub, &owner);
    }
}
