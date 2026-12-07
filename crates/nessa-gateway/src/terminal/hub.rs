//! The person's terminals and the rules for several views of one: who owns
//! the size, which views are attached, and who hears the list.
use super::*;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use tokio::sync::{mpsc, watch};

mod resume;

/// The engine side of a terminal: reserved while its program starts, with
/// what it was asked meanwhile, then running.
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
    /// The OSC 7577 record kept for it, while one is.
    saved: Option<SavedRecord>,
    running: Process,
    /// Each attached view's fit.
    views: HashMap<ViewKey, GridSize>,
    /// The view whose fit the terminal has; `None` once it went.
    size_owner: Option<ViewKey>,
    size: GridSize,
}

#[derive(Default)]
struct Hub {
    terminals: Vec<Live>,
    /// Connections that asked for the list, by connection id, with the
    /// counter that tells each one the list changed.
    links: HashMap<u64, (TerminalOwner, Arc<watch::Sender<u64>>)>,
    /// Set while the box service puts this gateway to sleep: no terminal
    /// opens until it is reopened.
    closed: bool,
    omitted: HashSet<String>,
    /// Restores whose open has not committed. Lane callbacks for these ids
    /// wait here instead of taking the resume lock the open no longer holds.
    restoring: HashSet<String>,
    deferred: Vec<(String, DeferredDuringRestore)>,
}

#[derive(Clone)]
enum DeferredDuringRestore {
    Resume(ResumeChange),
    Ended {
        status: Option<i32>,
        program_status: Option<ProgramStatus>,
    },
}

enum RenamePlan {
    Stored(String),
    Live(String),
}

impl RenamePlan {
    fn title(&self) -> &str {
        match self {
            Self::Stored(title) | Self::Live(title) => title,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RestoreOpen {
    Started,
    Unavailable,
    Failed,
}

/// Clears a restoration if the open unwinds before its lane job runs, and
/// wakes a settings change that is waiting for that open to finish.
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

/// What keeps programs across restarts (OSC 7577): where records and
/// settings are kept, and what reads the processes a report names.
pub struct ResumeParts {
    pub store: Arc<dyn ResumeStore>,
    pub processes: Arc<dyn Processes>,
}

pub(crate) fn forget_still_applies(file: u64, gap: u64) -> bool {
    file <= gap
}

pub(crate) fn save_still_applies(file: u64, gap: u64) -> bool {
    file < gap
}

struct ResumeBody {
    settings: ResumeSettings,
    phase: ResumePhase,
    pending: HashMap<String, ResumePending>,
    /// Set as the gateway stops. It is not a phase: stopping does not turn
    /// resume off and does not delete files. A transition that has not
    /// entered yet does not forget a record because the process is exiting.
    frozen: bool,
    owner: Option<std::thread::ThreadId>,
    depth: u32,
}

struct Resume {
    store: Arc<dyn ResumeStore>,
    processes: Arc<dyn Processes>,
    /// One lock for the resume record. A second transition waits until this
    /// one commits. The same thread can re-enter.
    body: Mutex<ResumeBody>,
    wake: Condvar,
    /// Runs once after a restore has listed the saved ids and before it
    /// takes the lock, so a test can forget or disable in that gap.
    #[cfg(test)]
    resume_window: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    /// Runs once after a restore has re-read a record and before that
    /// record's command is launched, while the admission still holds the lock.
    #[cfg(test)]
    admission_window: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

/// Held for one resume transition, including a re-entry on the same thread.
pub(crate) struct ResumeHold<'a> {
    resume: &'a Resume,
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
    fn body(&self) -> std::sync::MutexGuard<'_, ResumeBody> {
        self.body
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The one resume lock. A caller that does not already hold it waits.
    fn hold(&self) -> ResumeHold<'_> {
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

    fn settings(&self) -> ResumeSettings {
        self.body().settings.clone()
    }

    fn phase(&self) -> ResumePhase {
        self.body().phase.clone()
    }

    fn frozen(&self) -> bool {
        self.body().frozen
    }

    fn held_by_current_thread(&self) -> bool {
        let body = self.body();
        body.depth > 0 && body.owner == Some(std::thread::current().id())
    }

    fn set_frozen(&self, frozen: bool) {
        self.body().frozen = frozen;
    }

    fn stores_saves(&self) -> bool {
        matches!(self.phase(), ResumePhase::On)
    }

    fn file_generation(&self, id: &str) -> Option<u64> {
        self.store
            .saved()
            .into_iter()
            .find(|saved| saved.id == id)
            .map(|saved| saved.generation)
    }

    fn pending_map(&self) -> HashMap<String, ResumePending> {
        self.body().pending.clone()
    }

    fn pending_of(&self, id: &str) -> Option<ResumePending> {
        self.body().pending.get(id).cloned()
    }

    fn pending_entries(&self) -> Vec<(String, ResumePending)> {
        self.body()
            .pending
            .iter()
            .map(|(id, pending)| (id.clone(), pending.clone()))
            .collect()
    }

    fn pending_list(pending: &HashMap<String, ResumePending>) -> Vec<PendingEntry> {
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

    /// The pending map after a save of `id`. A close stays. A title debt
    /// stays a title debt at `generation`. A save debt is the save landing.
    fn pending_for_save(&self, id: &str, generation: u64, title_commit: bool) -> Vec<PendingEntry> {
        let mut pending = self.pending_map();
        match pending.get(id) {
            Some(ResumePending::Forget { .. }) => {}
            Some(ResumePending::Title { .. }) if title_commit => {
                pending.remove(id);
            }
            Some(ResumePending::Title { .. }) => {
                pending.insert(id.to_owned(), ResumePending::Title { generation });
            }
            Some(ResumePending::Save { .. }) => {
                pending.remove(id);
            }
            None => {}
        }
        Self::pending_list(&pending)
    }

    fn pending_cleared(&self, id: &str) -> Vec<PendingEntry> {
        let mut pending = self.pending_map();
        pending.remove(id);
        Self::pending_list(&pending)
    }

    /// `None` when `next` would replace a close. A close is not rewritten.
    fn pending_set(&self, id: &str, next: ResumePending) -> Option<Vec<PendingEntry>> {
        let mut pending = self.pending_map();
        if matches!(pending.get(id), Some(ResumePending::Forget { .. })) {
            return None;
        }
        pending.insert(id.to_owned(), next);
        Some(Self::pending_list(&pending))
    }

    /// Phase, pending, files, and audits move together. A failed commit
    /// leaves the in-memory record where it was; the store rolls the files back.
    fn commit(&self, write: ResumeWrite) -> Result<(), String> {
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

    fn forget_generation(
        &self,
        id: &str,
        generation: u64,
        audit: ResumeAudit,
    ) -> Result<(), String> {
        if let Some(file) = self.file_generation(id) {
            if !forget_still_applies(file, generation) {
                let stale = matches!(
                    self.pending_of(id),
                    Some(ResumePending::Forget {
                        generation: owed, ..
                    }) if owed == generation
                );
                if stale {
                    let pending = self.pending_cleared(id);
                    let _ = self.commit(ResumeWrite {
                        settings: None,
                        phase: None,
                        pending: Some(pending),
                        save: Vec::new(),
                        remove: Vec::new(),
                        audits: Vec::new(),
                    });
                }
                return Ok(());
            }
        }
        let pending = self.pending_cleared(id);
        let result = self.commit(ResumeWrite {
            settings: None,
            phase: None,
            pending: Some(pending),
            save: Vec::new(),
            remove: vec![id.to_owned()],
            audits: vec![audit],
        });
        if let Err(error) = &result {
            tracing::warn!(target: "nessa::terminal", terminal = %id, %error, "resume record not forgotten");
        }
        result
    }

    fn forget(&self, id: &str, audit: ResumeAudit) -> Result<(), String> {
        let Some(generation) = self.file_generation(id) else {
            if self.pending_of(id).is_none() {
                return Ok(());
            }
            let pending = self.pending_cleared(id);
            return self.commit(ResumeWrite {
                settings: None,
                phase: None,
                pending: Some(pending),
                save: Vec::new(),
                remove: Vec::new(),
                audits: Vec::new(),
            });
        };
        self.forget_generation(id, generation, audit)
    }
}

/// One terminal's transactions. The same thread may re-enter: a start can
/// observe a close on its own stack. Every other thread waits.
struct TerminalGate {
    state: Mutex<GateState>,
    wake: Condvar,
}

struct GateState {
    owner: Option<std::thread::ThreadId>,
    depth: u32,
    /// Lookups that have not released the gate. A waiter counts from the
    /// moment it finds the gate, so a finished transaction cannot remove it
    /// out from under someone about to enter.
    users: u32,
}

struct GateGuard<'a> {
    gate: &'a TerminalGate,
}

impl TerminalGate {
    fn new() -> Self {
        Self {
            state: Mutex::new(GateState {
                owner: None,
                depth: 0,
                users: 0,
            }),
            wake: Condvar::new(),
        }
    }

    fn lock(&self) -> GateGuard<'_> {
        self.enter(true)
            .expect("waiting for a terminal transaction does not give up")
    }

    fn try_lock(&self) -> Result<GateGuard<'_>, ()> {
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

struct GateLease {
    id: String,
    gate: Arc<TerminalGate>,
    hub: std::sync::Weak<TerminalHub>,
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

/// One kept program, as Settings lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedProgram {
    pub terminal_id: String,
    pub title: String,
    /// The command, escaped for display.
    pub command: String,
    pub folder: Option<String>,
    pub saved_at_ms: u64,
    /// Whether the next restart starts it, under the settings as they are.
    pub comes_back: bool,
    /// Whether its terminal is open now.
    pub open: bool,
}

/// Why resume settings were not kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResumeSettingsError {
    /// This gateway keeps no records.
    Unavailable,
    Invalid(RuleError),
    Storage(String),
    /// The helper refused the change. The stored settings are unchanged.
    Rejected,
    /// The helper went away. The stored settings are unchanged, and retention is reconciled on the next inventory.
    Unknown,
}

/// The person's terminals on this gateway.
pub struct TerminalHub {
    engine: Option<Arc<dyn TerminalEngine>>,
    clock: Arc<dyn TerminalClock>,
    resume: Option<Resume>,
    hub: Mutex<Hub>,
    next_connection: AtomicU64,
    /// Ticks whenever any list changes, for tests and diagnostics.
    changes: watch::Sender<u64>,
    snapshot_applied: AtomicBool,
    /// Inventory adoption. Held for the whole adopt, which does not wait on the helper.
    adopt_tx: Mutex<()>,
    /// One transaction at a time for each terminal's helper-facing changes.
    terminal_gates: Mutex<HashMap<String, Arc<TerminalGate>>>,
    /// Inputs for the one writer. The helper reader only enqueues.
    lane_tx: std::sync::mpsc::Sender<super::lane::Job>,
    /// What a lane job may call. It cannot open, close, or rename.
    facts: Option<super::lane::LaneEngine>,
    /// Output bytes queued on the lane, per session.
    queued_output: Mutex<HashMap<String, QueuedOutput>>,
    #[cfg(test)]
    before_saved_write: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    /// A test pause before a dirty title is read inside its transaction.
    #[cfg(test)]
    before_title_reconcile: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    /// The title tell started from the lane, so a test can wait for it.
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

    fn resume(&self, terminal: &str, change: ResumeChange, revision: u64) {
        let Some(hub) = self.0.upgrade() else {
            return;
        };
        if hub
            .resume
            .as_ref()
            .is_some_and(|resume| resume.held_by_current_thread())
        {
            hub.resume_changed(terminal, change, revision);
            return;
        }
        let terminal = terminal.to_owned();
        hub.post(move |hub| hub.resume_changed(&terminal, change, revision));
    }

    fn processes(&self) -> Arc<dyn Processes> {
        self.0
            .upgrade()
            .and_then(|hub| hub.resume.as_ref().map(|resume| resume.processes.clone()))
            .unwrap_or_else(|| Arc::new(SystemProcesses))
    }
}

/// What `open` is asked for, once the caller's place is resolved.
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
    /// Set when a restart opens a kept terminal again.
    pub reopen: Option<Reopened>,
}

enum Reserved {
    Existing(TerminalEntry),
    New {
        entry: TerminalEntry,
        engine: Arc<dyn TerminalEngine>,
    },
}

impl TerminalHub {
    /// A hub that starts terminals with `engine`; `None` refuses every open.
    pub fn new(
        engine: Option<Arc<dyn TerminalEngine>>,
        clock: Arc<dyn TerminalClock>,
    ) -> Arc<Self> {
        Self::with_resume(engine, clock, None)
    }

    /// A hub that also keeps programs across restarts, in `resume`.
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
            next_connection: AtomicU64::new(1),
            changes: watch::channel(0).0,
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

    /// Run `job` on the lane and wait until it, and anything it deferred, has
    /// finished. A call from the lane itself runs inline, as part of the
    /// current input.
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

    /// One forwarded frame. Output beyond [`super::lane::QUEUED_OUTPUT_CAP`]
    /// for its session is dropped, and each view that lost output is marked
    /// once until those bytes drain. Every other frame is queued, in arrival
    /// order.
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
            facts.apply_frame(epoch, message);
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

    /// One input. The reader enqueues it and keeps reading. The lane defers it
    /// until the current input returns. Any other caller waits for it.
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

    /// Whether this build can start a terminal at all.
    pub fn available(&self) -> bool {
        self.engine.is_some()
    }

    /// A change counter, bumped on every list change.
    pub fn changes(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    /// A place for one connection: what its views are sent through.
    pub fn connect(&self, owner: TerminalOwner) -> (TerminalLink, TerminalSignals) {
        let (out, output) = mpsc::channel(CONNECTION_QUEUE);
        let (listed, list_changes) = watch::channel(0);
        let link = TerminalLink {
            hub: self.me.clone(),
            connection: self.next_connection.fetch_add(1, Ordering::Relaxed),
            owner,
            out,
            listed: Arc::new(listed),
            listening: AtomicBool::new(false),
        };
        (
            link,
            TerminalSignals {
                output,
                listed: Some(list_changes),
            },
        )
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Hub> {
        self.hub
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn terminal_gate(&self, id: &str) -> GateLease {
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

    fn release_terminal_gate(&self, id: &str, gate: &Arc<TerminalGate>) {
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

    /// Runs `body` only after every other transaction on `id` has committed.
    /// The thread that holds it may enter again. The gate goes away once
    /// nobody is using it.
    fn with_terminal_tx<T>(&self, id: &str, body: impl FnOnce() -> T) -> T {
        let lease = self.terminal_gate(id);
        let _held = lease.gate.lock();
        body()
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

    #[cfg(test)]
    pub(crate) fn gate_count(&self) -> usize {
        self.terminal_gates
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len()
    }

    /// The owner's terminals, oldest first; one still starting is not one
    /// yet.
    pub fn list(&self, owner: &TerminalOwner) -> Vec<TerminalEntry> {
        self.lock()
            .terminals
            .iter()
            .filter(|live| &live.owner == owner && matches!(live.running, Process::Started(_)))
            .map(|live| live.entry.clone())
            .collect()
    }

    /// How many terminals are open on this gateway, whoever opened them:
    /// one still starting counts, one whose program ended does not. Read by
    /// `server.activity`, which answers for the whole gateway.
    pub fn open_count(&self) -> usize {
        self.lock()
            .terminals
            .iter()
            .filter(|live| live.entry.ended.is_none())
            .count()
    }

    /// Close to new terminals when none is open, in the same step that
    /// counts them, for a cloud box going to sleep (`server.drain`).
    pub fn close_if_idle(&self) -> bool {
        let mut hub = self.lock();
        if hub.terminals.iter().any(|live| live.entry.ended.is_none()) {
            return false;
        }
        hub.closed = true;
        true
    }

    /// Take new terminals again (`server.reopen`).
    pub fn reopen(&self) {
        self.lock().closed = false;
    }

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
            // Installed before the engine starts, so a report the program
            // makes at once is never overwritten by this older record.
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
                // A retry may have been answered with this reservation; it
                // goes, and that retry's terminal is not found from now on.
                if let Some(index) = index {
                    hub.terminals.remove(index);
                }
                return Err(error);
            }
        };
        let Some(index) = index else {
            // Closed while it started: it is not one of theirs any more.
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
        Ok(entry)
    }

    /// Start a local terminal, or answer the one `request.request_id` started.
    ///
    /// The request is reserved, under the lock, before its program starts:
    /// a retry that races it answers the same terminal and starts nothing,
    /// and the limit counts it. What its views ask, and an exit the engine
    /// reports, while it starts are kept on the reservation. A close of this
    /// id waits until the start has committed, unless it is the start's own
    /// thread observing that close.
    pub fn open(
        &self,
        request: OpenRequest,
        shell: PathBuf,
    ) -> Result<TerminalEntry, TerminalError> {
        if super::lane::on_this_thread() {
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
            identity: Some(super::SessionIdentity {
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
            identity: Some(super::SessionIdentity {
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
        // A start that fails or panics takes its reservation with it.
        let reservation = Reservation {
            hub: self,
            id: &entry.id,
        };
        let started = engine.start(&entry.id, &spec, events);
        std::mem::forget(reservation);
        self.commit(&request.owner, &entry.id, started)
    }

    /// Rows the helper still had when this server connected. A running row is
    /// the same shell. An exited row drops its resume record on the next
    /// `resume_saved` and is not started again. `false` when the helper has
    /// not answered yet: that is not an empty list. A snapshot the inventory
    /// hook already applied is not read again.
    pub fn restore(&self) -> bool {
        if !super::lane::on_this_thread() {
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
        self.adopt(sessions, omitted, false);
        self.snapshot_applied.store(true, Ordering::Release);
        true
    }

    fn adopt(&self, sessions: Vec<ipc::InventorySession>, omitted: Vec<String>, reconcile: bool) {
        self.adopt_sessions(sessions, omitted, reconcile, true);
    }

    /// Register inventory rows without applying their resume records. The
    /// reader does this before it handles a later exit. Resume applies after
    /// retention, and does not mark a row running again once an exit landed.
    fn bind_inventory_rows(&self, sessions: &[ipc::InventorySession], omitted: &[String]) {
        self.adopt_sessions(sessions.to_vec(), omitted.to_vec(), true, false);
    }

    fn adopt_sessions(
        &self,
        sessions: Vec<ipc::InventorySession>,
        omitted: Vec<String>,
        reconcile: bool,
        apply_resume: bool,
    ) {
        let _adopt = self
            .adopt_tx
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        {
            let mut hub = self.lock();
            hub.omitted = omitted.into_iter().collect();
        }
        let Some(facts) = self.facts.clone() else {
            return;
        };
        let events: Arc<dyn EngineEvents> = Arc::new(HubEvents(self.me.clone()));
        for session in &sessions {
            let Some(identity) = session.spec.identity.clone() else {
                continue;
            };
            if self
                .lock()
                .terminals
                .iter()
                .any(|live| live.entry.id == session.id)
            {
                if reconcile && apply_resume {
                    self.reconcile_session(session);
                }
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
            let kept = self.resume.as_ref().and_then(|resume| {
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
            let owes_title = kept
                .as_ref()
                .is_some_and(|saved| saved.title != identity.title);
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
            if owes_title {
                if let Some(resume) = &self.resume {
                    let _hold = resume.hold();
                    let retained =
                        resume.settings().enabled && !matches!(resume.phase(), ResumePhase::Off);
                    let current = if retained {
                        resume
                            .store
                            .saved()
                            .into_iter()
                            .find(|saved| saved.id == id && saved.title != identity.title)
                    } else {
                        None
                    };
                    if let Some(saved) = current {
                        if resume.pending_of(&id).is_none() {
                            if let Some(pending) = resume.pending_set(
                                &id,
                                ResumePending::Title {
                                    generation: saved.generation,
                                },
                            ) {
                                let _ = resume.commit(ResumeWrite {
                                    settings: None,
                                    phase: None,
                                    pending: Some(pending),
                                    save: Vec::new(),
                                    remove: Vec::new(),
                                    audits: Vec::new(),
                                });
                            }
                        }
                    }
                }
            }
            if apply_resume {
                self.apply_resume(&id, session);
            }
        }
        if !reconcile {
            return;
        }
        let stale: Vec<String> = {
            let hub = self.lock();
            hub.terminals
                .iter()
                .filter(|live| {
                    matches!(live.running, Process::Started(_))
                        && !hub.omitted.contains(&live.entry.id)
                        && !sessions.iter().any(|session| session.id == live.entry.id)
                })
                .map(|live| live.entry.id.clone())
                .collect()
        };
        for id in stale {
            if self.take_running(&id, None).is_some() {
                let _ = self.discharge_close(&id);
            }
        }
    }

    fn reconcile_session(&self, session: &ipc::InventorySession) {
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
        let committed = self.resume.as_ref().and_then(|resume| {
            resume
                .store
                .saved()
                .into_iter()
                .find(|saved| saved.id == session.id)
                .map(|saved| saved.title)
        });
        let lease = self.terminal_gate(&session.id);
        let Ok(_held) = lease.gate.try_lock() else {
            return;
        };
        let mut hub = self.lock();
        let Some(live) = hub
            .terminals
            .iter_mut()
            .find(|live| live.entry.id == session.id)
        else {
            return;
        };
        live.size = session.spec.size;
        let Some(identity) = &session.spec.identity else {
            return;
        };
        let dirty = self.resume.as_ref().is_some_and(|resume| {
            matches!(
                resume.pending_of(&session.id),
                Some(ResumePending::Title { .. })
            )
        });
        if dirty || live.entry.title == identity.title {
            return;
        }
        if committed.as_ref() == Some(&live.entry.title) {
            return;
        }
        live.entry.title = identity.title.clone();
        let owner = live.owner.clone();
        let listed = matches!(live.running, Process::Started(_));
        if listed {
            self.announce(&mut hub, &owner);
        }
    }

    fn apply_resume(&self, id: &str, session: &ipc::InventorySession) {
        if matches!(session.life, ipc::SessionLife::Exited { .. })
            && self.discharge_close(id).unwrap_or(false)
        {
            self.drop_saved_memory(id);
        }
    }

    /// `true` once the helper has answered, or `false` if it has not within
    /// `limit`. The inventory hook has already adopted that answer. This
    /// does not adopt it again. An engine that never calls the hook is
    /// adopted here, once.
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

    fn ended(&self, terminal: &str, status: Option<i32>, program_status: Option<ProgramStatus>) {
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
        if self.discharge_close(terminal).unwrap_or(false) {
            self.drop_saved_memory(terminal);
        }
    }

    fn program_status_changed(&self, terminal: &str, status: Option<ProgramStatus>) {
        let updated_at_ms = self.clock.now_ms();
        let mut hub = self.lock();
        let Some(live) = hub
            .terminals
            .iter_mut()
            .find(|live| live.entry.id == terminal)
        else {
            return;
        };
        // An exited terminal can never take a live (working/blocked) status.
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

    /// Tell each listening connection of `owner` that the list changed.
    fn announce(&self, hub: &mut Hub, owner: &TerminalOwner) {
        self.changes.send_modify(|tick| *tick += 1);
        for (listener, listed) in hub.links.values() {
            if listener == owner {
                // A counter, not a queue: busy output never crowds it out.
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

    fn attach(
        &self,
        link: &TerminalLink,
        id: &str,
        view: &str,
        fit: GridSize,
    ) -> Result<(), TerminalError> {
        self.with_terminal_tx(id, || self.attach_in(link, id, view, fit))
    }

    fn attach_in(
        &self,
        link: &TerminalLink,
        id: &str,
        view: &str,
        fit: GridSize,
    ) -> Result<(), TerminalError> {
        let key = link.key(view);
        self.with_terminal(&link.owner, id, |live| {
            if !live.views.contains_key(&key) && live.views.len() >= MAX_VIEWS_PER_TERMINAL {
                return Err(TerminalError::Limit);
            }
            live.running.send(EngineCommand::Attach {
                key: key.clone(),
                out: link.out.clone(),
            })?;
            live.views.insert(key.clone(), fit);
            // Nobody sizes it (its owner closed, or it was never focused):
            // this view does, so a pane that comes back after its old view
            // went is not left showing a grid sized for a box that is gone.
            if live.size_owner.is_none() {
                Self::take_size(live, key, fit)?;
            }
            Ok(())
        })
    }

    /// The view becomes the size owner; the terminal takes its fit.
    fn focus(
        &self,
        link: &TerminalLink,
        id: &str,
        view: &str,
        fit: GridSize,
    ) -> Result<(), TerminalError> {
        self.with_terminal_tx(id, || self.focus_in(link, id, view, fit))
    }

    fn focus_in(
        &self,
        link: &TerminalLink,
        id: &str,
        view: &str,
        fit: GridSize,
    ) -> Result<(), TerminalError> {
        let key = link.key(view);
        self.with_terminal(&link.owner, id, |live| {
            if !live.views.contains_key(&key) {
                return Err(TerminalError::NotFound);
            }
            live.views.insert(key.clone(), fit);
            Self::take_size(live, key, fit)?;
            Ok(())
        })
    }

    /// `key` owns the size from now on; the terminal takes its fit.
    fn take_size(live: &mut Live, key: ViewKey, fit: GridSize) -> Result<(), TerminalError> {
        if live.size != fit {
            live.running.send(EngineCommand::Resize(fit))?;
            live.size = fit;
        }
        live.size_owner = Some(key);
        Ok(())
    }

    /// The view's box changed. The size owner's change resizes; an unowned
    /// terminal is taken by the view whose box changed.
    fn fit(
        &self,
        link: &TerminalLink,
        id: &str,
        view: &str,
        fit: GridSize,
    ) -> Result<(), TerminalError> {
        self.with_terminal_tx(id, || self.fit_in(link, id, view, fit))
    }

    fn fit_in(
        &self,
        link: &TerminalLink,
        id: &str,
        view: &str,
        fit: GridSize,
    ) -> Result<(), TerminalError> {
        let key = link.key(view);
        self.with_terminal(&link.owner, id, |live| {
            if !live.views.contains_key(&key) {
                return Err(TerminalError::NotFound);
            }
            live.views.insert(key.clone(), fit);
            match &live.size_owner {
                Some(owner) if owner != &key => {}
                _ => Self::take_size(live, key, fit)?,
            }
            Ok(())
        })
    }

    fn detach_key(live: &mut Live, key: &ViewKey) -> Result<(), TerminalError> {
        if !live.views.contains_key(key) {
            return Ok(());
        }
        live.running
            .send(EngineCommand::Detach { key: key.clone() })?;
        Self::forget_view(live, key);
        Ok(())
    }

    fn forget_view(live: &mut Live, key: &ViewKey) {
        live.views.remove(key);
        if live.size_owner.as_ref() == Some(key) {
            live.size_owner = None;
        }
    }

    fn detach(&self, link: &TerminalLink, id: &str, view: &str) -> Result<(), TerminalError> {
        self.with_terminal_tx(id, || {
            let key = link.key(view);
            self.with_terminal(&link.owner, id, |live| Self::detach_key(live, &key))
        })
    }

    fn input(&self, owner: &TerminalOwner, id: &str, bytes: Vec<u8>) -> Result<(), TerminalError> {
        self.with_terminal(owner, id, |live| {
            if live.entry.ended.is_some() {
                return Err(TerminalError::NotFound);
            }
            live.running.send(EngineCommand::Input(bytes))
        })
    }

    fn history(
        &self,
        link: &TerminalLink,
        id: &str,
        view: &str,
        start: u64,
        count: u16,
    ) -> Result<(), TerminalError> {
        let key = link.key(view);
        self.with_terminal(&link.owner, id, |live| {
            if !live.views.contains_key(&key) {
                return Err(TerminalError::NotFound);
            }
            live.running
                .send(EngineCommand::History { key, start, count })
        })
    }

    /// End `id` and take it off the list.
    ///
    /// The helper acknowledgement is a lane input, so this wait never runs
    /// on the lane. A caller that is already the lane hands the close to
    /// `terminal-close` and returns. That thread writes the forget, drops
    /// the resume lock, and posts the result back here.
    pub fn close(&self, owner: &TerminalOwner, id: &str) -> Result<(), TerminalError> {
        if super::lane::on_this_thread() {
            let Some(me) = self.me.upgrade() else {
                return Ok(());
            };
            let owner = owner.clone();
            let id = id.to_owned();
            let _started = std::thread::Builder::new()
                .name("terminal-close".into())
                .spawn(move || {
                    let key = id.clone();
                    let _ = me.with_terminal_tx(&key, || me.close_in(&owner, &id));
                });
            return Ok(());
        }
        let owner = owner.clone();
        let id = id.to_owned();
        let key = id.clone();
        self.with_terminal_tx(&key, || self.close_in(&owner, &id))
    }

    /// The close intent and the saved-file removal, before the shell is killed.
    fn arm_close(&self, owner: &TerminalOwner, id: &str) -> Result<(), TerminalError> {
        let owned = self
            .lock()
            .terminals
            .iter()
            .any(|live| live.entry.id == id && &live.owner == owner);
        if !owned {
            return Err(TerminalError::NotFound);
        }
        self.keep_close_initiator(id, &resume::actor(owner))
    }

    fn finish_close(
        &self,
        owner: &TerminalOwner,
        id: &str,
        outcome: Result<super::SessionClose, TerminalError>,
    ) -> Result<(), TerminalError> {
        let initiator = resume::actor(owner);
        let confirmed = match outcome {
            Ok(close) => matches!(close, super::SessionClose::Confirmed),
            Err(error) => {
                if matches!(error, TerminalError::Refused) {
                    self.clear_refused_close(id, &initiator)?;
                }
                return Err(error);
            }
        };
        let Some(mut running) = self.take_running(id, Some(owner)) else {
            if confirmed {
                self.discharge_close(id)?;
                return Ok(());
            }
            return Err(TerminalError::NotFound);
        };
        if !confirmed {
            let _ = running.send(EngineCommand::Close);
        }
        self.discharge_close(id)?;
        Ok(())
    }

    /// Write the forget under the resume lock, drop that lock, ask the
    /// helper to end the session, then remove the row on the lane. The
    /// helper call is not a lane job: its acknowledgement is a lane input.
    fn close_in(&self, owner: &TerminalOwner, id: &str) -> Result<(), TerminalError> {
        self.arm_close(owner, id)?;
        let outcome = match &self.engine {
            Some(engine) => engine.close_session(id),
            None => Ok(super::SessionClose::Local),
        };
        let owner = owner.clone();
        let id = id.to_owned();
        self.on_lane(move |hub| hub.finish_close(&owner, &id, outcome))
    }

    /// Clear a pending close. Callers are termination: an exit frame, an
    /// exited inventory row, a running row the inventory dropped, a thread
    /// end, or a close success. A resume clear does not call this.
    fn discharge_close(&self, id: &str) -> Result<bool, TerminalError> {
        let Some(resume) = &self.resume else {
            return Ok(false);
        };
        let _hold = resume.hold();
        let person = match resume.pending_of(id) {
            Some(ResumePending::Forget {
                cause: ResumeCause::Person,
                initiator,
                ..
            }) => Some(initiator),
            _ => None,
        };
        if person.is_none() && resume.frozen() {
            return Ok(false);
        }
        let (cause, initiator) = match &person {
            Some(initiator) => (ResumeCause::Person, initiator.clone()),
            None => (ResumeCause::Helper, "gateway".to_owned()),
        };
        if resume.file_generation(id).is_none() {
            if person.is_none() {
                if resume.pending_of(id).is_none() {
                    return Ok(false);
                }
                let pending = resume.pending_cleared(id);
                resume
                    .commit(ResumeWrite {
                        settings: None,
                        phase: None,
                        pending: Some(pending),
                        save: Vec::new(),
                        remove: Vec::new(),
                        audits: Vec::new(),
                    })
                    .map_err(TerminalError::Storage)?;
                return Ok(true);
            }
            let pending = resume.pending_cleared(id);
            resume
                .commit(ResumeWrite {
                    settings: None,
                    phase: None,
                    pending: Some(pending),
                    save: Vec::new(),
                    remove: Vec::new(),
                    audits: vec![resume::evidence(
                        self.clock.now_ms(),
                        ResumeFact::Forget,
                        id,
                        "saved",
                        "gone",
                        cause,
                        &initiator,
                    )],
                })
                .map_err(TerminalError::Storage)?;
            return Ok(true);
        }
        resume
            .forget(
                id,
                resume::evidence(
                    self.clock.now_ms(),
                    ResumeFact::Forget,
                    id,
                    "saved",
                    "gone",
                    cause,
                    &initiator,
                ),
            )
            .map_err(TerminalError::Storage)?;
        Ok(true)
    }

    /// Remove the saved command and leave a pending close where it is.
    /// A resume clear may do this. It is not evidence that the close ended.
    fn drop_saved_command(
        &self,
        id: &str,
        cause: ResumeCause,
        initiator: &str,
    ) -> Result<bool, TerminalError> {
        let Some(resume) = &self.resume else {
            return Ok(false);
        };
        let _hold = resume.hold();
        if resume.file_generation(id).is_none() {
            return Ok(false);
        }
        resume
            .commit(ResumeWrite {
                settings: None,
                phase: None,
                pending: None,
                save: Vec::new(),
                remove: vec![id.to_owned()],
                audits: vec![resume::evidence(
                    self.clock.now_ms(),
                    ResumeFact::Forget,
                    id,
                    "saved",
                    "gone",
                    cause,
                    initiator,
                )],
            })
            .map_err(TerminalError::Storage)?;
        Ok(true)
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

    /// The close's helper outcome is unknown. The person's forget pending is
    /// the only record of who closed it, until that close is discharged or
    /// refused. A resume clear may remove the file and leave this intent.
    fn keep_close_initiator(&self, id: &str, initiator: &str) -> Result<(), TerminalError> {
        let Some(resume) = &self.resume else {
            return Ok(());
        };
        let _hold = resume.hold();
        let generation = resume.file_generation(id).unwrap_or(0);
        let Some(pending) = resume.pending_set(
            id,
            ResumePending::Forget {
                generation,
                cause: ResumeCause::Person,
                initiator: initiator.to_owned(),
            },
        ) else {
            return Ok(());
        };
        resume
            .commit(ResumeWrite {
                settings: None,
                phase: None,
                pending: Some(pending),
                save: Vec::new(),
                remove: Vec::new(),
                audits: Vec::new(),
            })
            .map_err(TerminalError::Storage)
    }

    /// A confirmed refusal drops the close's pending entry and leaves the file.
    fn clear_refused_close(&self, id: &str, initiator: &str) -> Result<(), TerminalError> {
        let Some(resume) = &self.resume else {
            return Ok(());
        };
        let _hold = resume.hold();
        let matches = matches!(
            resume.pending_of(id),
            Some(ResumePending::Forget {
                cause: ResumeCause::Person,
                initiator: held,
                ..
            }) if held == initiator
        );
        if !matches {
            return Ok(());
        }
        let pending = resume.pending_cleared(id);
        resume
            .commit(ResumeWrite {
                settings: None,
                phase: None,
                pending: Some(pending),
                save: Vec::new(),
                remove: Vec::new(),
                audits: Vec::new(),
            })
            .map_err(TerminalError::Storage)
    }

    fn thread_ended(&self, id: &str) {
        if self.take_running(id, None).is_none() {
            return;
        }
        let _ = self.discharge_close(id);
    }

    fn take_running(&self, id: &str, owner: Option<&TerminalOwner>) -> Option<Process> {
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
    pub(super) fn fault(&self, owner: &TerminalOwner, id: &str) -> Result<(), TerminalError> {
        self.with_terminal(owner, id, |live| {
            let _ = live.running.send(EngineCommand::Fault);
            Ok(())
        })
    }

    #[cfg(all(test, unix, feature = "terminal-engine"))]
    pub(super) fn fail_drive(&self, owner: &TerminalOwner, id: &str) -> Result<(), TerminalError> {
        self.with_terminal(owner, id, |live| {
            let _ = live.running.send(EngineCommand::Fail);
            Ok(())
        })
    }

    /// The person's own name for `id`; every list shows it from now on.
    ///
    /// A saved title is committed, with its audit and its intent, before the
    /// helper is told. The helper answer is not a lane input. An unknown
    /// answer leaves the intent; the next inventory tells the helper the
    /// committed title. An unsaved title is shown only after the helper
    /// accepts it. A refusal leaves the title the row already has.
    pub fn rename(
        &self,
        owner: &TerminalOwner,
        id: &str,
        title: String,
    ) -> Result<(), TerminalError> {
        if super::lane::on_this_thread() {
            let plan = self.write_rename_intent(owner, id, title)?;
            let Some(plan) = plan else {
                return Ok(());
            };
            let Some(me) = self.me.upgrade() else {
                return Ok(());
            };
            let id = id.to_owned();
            let _started = std::thread::Builder::new()
                .name("terminal-rename".into())
                .spawn(move || {
                    let key = id.clone();
                    me.with_terminal_tx(&key, || {
                        let _ = me.complete_rename(id, plan);
                    });
                });
            return Ok(());
        }
        let owner = owner.clone();
        let id = id.to_owned();
        let key = id.clone();
        self.with_terminal_tx(&key, || {
            let plan = self.on_lane({
                let owner = owner.clone();
                let id = id.clone();
                let title = title.clone();
                move |hub| hub.write_rename_intent(&owner, &id, title)
            })?;
            let Some(plan) = plan else {
                return Ok(());
            };
            self.complete_rename(id, plan)
        })
    }

    fn complete_rename(&self, id: String, plan: RenamePlan) -> Result<(), TerminalError> {
        let title = plan.title().to_owned();
        let recorded = if let Some(engine) = &self.engine {
            engine.rename_session(&id, &title)
        } else {
            Ok(None)
        };
        match recorded {
            Ok(recorded) => {
                let accepted = recorded
                    .as_ref()
                    .map(|recorded| recorded.title == title)
                    .unwrap_or(true);
                if !accepted {
                    return Ok(());
                }
                match plan {
                    RenamePlan::Stored(_) => {
                        self.on_lane(move |hub| hub.clear_title_intent(&id))?;
                    }
                    RenamePlan::Live(_) => {
                        self.on_lane(move |hub| hub.show_title(&id, title));
                    }
                }
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    /// Commit the target title before any helper effect. `None` means the
    /// row already has it. A failed commit names no helper.
    fn write_rename_intent(
        &self,
        owner: &TerminalOwner,
        id: &str,
        title: String,
    ) -> Result<Option<RenamePlan>, TerminalError> {
        let known = {
            let hub = self.lock();
            let live = hub
                .terminals
                .iter()
                .find(|live| live.entry.id == id && &live.owner == owner)
                .ok_or(TerminalError::NotFound)?;
            (live.entry.title.clone(), live.saved.is_some())
        };
        if known.0 == title {
            return Ok(None);
        }
        let Some(resume) = &self.resume else {
            return Ok(Some(RenamePlan::Live(title)));
        };
        #[cfg(test)]
        if let Some(window) = self
            .before_saved_write
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
        {
            window();
        }
        let _hold = resume.hold();
        if matches!(resume.pending_of(id), Some(ResumePending::Forget { .. })) {
            return Err(TerminalError::Closing);
        }
        let retained = resume.settings().enabled && !matches!(resume.phase(), ResumePhase::Off);
        if !known.1 || !retained {
            return Ok(Some(RenamePlan::Live(title)));
        }
        let Some(mut saved) = resume
            .store
            .saved()
            .into_iter()
            .find(|saved| saved.id == id)
        else {
            return Ok(Some(RenamePlan::Live(title)));
        };
        let before = saved.title.clone();
        if before == title {
            self.show_title(id, title);
            return Ok(None);
        }
        let generation = saved.generation;
        saved.title = title.clone();
        let Some(pending) = resume.pending_set(id, ResumePending::Title { generation }) else {
            return Err(TerminalError::Closing);
        };
        resume
            .commit(ResumeWrite {
                settings: None,
                phase: None,
                pending: Some(pending),
                save: vec![saved],
                remove: Vec::new(),
                audits: vec![ResumeAudit {
                    at_ms: self.clock.now_ms(),
                    fact: ResumeFact::Title,
                    target: id.to_owned(),
                    before,
                    after: title.clone(),
                    cause: ResumeCause::Person,
                    initiator: resume::actor(owner),
                }],
            })
            .map_err(TerminalError::Storage)?;
        self.show_title(id, title.clone());
        Ok(Some(RenamePlan::Stored(title)))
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

    fn clear_title_intent(&self, id: &str) -> Result<(), TerminalError> {
        let Some(resume) = &self.resume else {
            return Ok(());
        };
        let _hold = resume.hold();
        if !matches!(resume.pending_of(id), Some(ResumePending::Title { .. })) {
            return Ok(());
        }
        let pending = resume.pending_cleared(id);
        resume
            .commit(ResumeWrite {
                settings: None,
                phase: None,
                pending: Some(pending),
                save: Vec::new(),
                remove: Vec::new(),
                audits: Vec::new(),
            })
            .map_err(TerminalError::Storage)
    }

    fn finish_restore(&self, id: &str, outcome: RestoreOpen) {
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
            if let Some(resume) = &self.resume {
                let _hold = resume.hold();
                let person = matches!(
                    resume.pending_of(id),
                    Some(ResumePending::Forget {
                        cause: ResumeCause::Person,
                        ..
                    })
                );
                if person {
                    let _ = self.drop_saved_command(id, ResumeCause::Reconnect, "gateway");
                } else {
                    let _ = resume.forget(
                        id,
                        resume::evidence(
                            self.clock.now_ms(),
                            ResumeFact::Forget,
                            id,
                            "saved",
                            "gone",
                            ResumeCause::Reconnect,
                            "gateway",
                        ),
                    );
                }
            }
        }
        for event in deferred {
            match event {
                DeferredDuringRestore::Resume(change) => self.resume_changed(id, change, 0),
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

    /// The resume lock, once no restoration open is in flight. The lock is
    /// not held while this waits, so the open can finish and release it.
    fn hold_outside_restoration<'a>(&self, resume: &'a Resume) -> ResumeHold<'a> {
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

    /// A connection went: every view it had goes with it.
    fn disconnect(&self, connection: u64) {
        let mut hub = self.lock();
        hub.links.remove(&connection);
        for live in &mut hub.terminals {
            let keys: Vec<ViewKey> = live
                .views
                .keys()
                .filter(|key| key.connection == connection)
                .cloned()
                .collect();
            for key in keys {
                let _ = live
                    .running
                    .send(EngineCommand::Detach { key: key.clone() });
                Self::forget_view(live, &key);
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn resize_for_test(
        &self,
        owner: &TerminalOwner,
        id: &str,
        fit: GridSize,
    ) -> Result<(), TerminalError> {
        self.with_terminal_tx(id, || {
            self.with_terminal(owner, id, |live| {
                live.running.send(EngineCommand::Resize(fit))?;
                live.size = fit;
                Ok(())
            })
        })
    }

    #[cfg(test)]
    pub(crate) fn attach_for_test(
        &self,
        owner: &TerminalOwner,
        id: &str,
        view: &str,
    ) -> Result<(), TerminalError> {
        self.with_terminal_tx(id, || {
            let (out, _output) = mpsc::channel(1);
            self.with_terminal(owner, id, |live| {
                let key = ViewKey {
                    connection: 1,
                    view: view.to_owned(),
                };
                live.running.send(EngineCommand::Attach {
                    key: key.clone(),
                    out,
                })?;
                live.views.insert(key, GridSize { cols: 80, rows: 24 });
                Ok(())
            })
        })
    }

    /// The size owner and size of `id`, for tests and diagnostics.
    pub fn size_of(&self, owner: &TerminalOwner, id: &str) -> Option<(Option<ViewKey>, GridSize)> {
        self.with_terminal(owner, id, |live| Ok((live.size_owner.clone(), live.size)))
            .ok()
    }
}

/// One connection's place in the hub. Dropped with the socket, it takes
/// every view of that connection with it.
pub struct TerminalLink {
    hub: std::sync::Weak<TerminalHub>,
    connection: u64,
    owner: TerminalOwner,
    out: mpsc::Sender<TerminalSignal>,
    listed: Arc<watch::Sender<u64>>,
    listening: AtomicBool,
}

impl TerminalLink {
    fn key(&self, view: &str) -> ViewKey {
        ViewKey {
            connection: self.connection,
            view: view.to_owned(),
        }
    }

    pub fn hub(&self) -> Result<Arc<TerminalHub>, TerminalError> {
        self.hub.upgrade().ok_or(TerminalError::Unavailable)
    }

    pub fn owner(&self) -> &TerminalOwner {
        &self.owner
    }

    /// The owner's terminals; from now on this connection is told of changes.
    pub fn list(&self) -> Result<Vec<TerminalEntry>, TerminalError> {
        let hub = self.hub()?;
        if !self.listening.swap(true, Ordering::AcqRel) {
            hub.lock().links.insert(
                self.connection,
                (self.owner.clone(), Arc::clone(&self.listed)),
            );
        }
        Ok(hub.list(&self.owner))
    }

    pub fn open(
        &self,
        request: OpenRequest,
        shell: PathBuf,
    ) -> Result<TerminalEntry, TerminalError> {
        self.hub()?.open(request, shell)
    }

    pub fn attach(&self, id: &str, view: &str, fit: GridSize) -> Result<(), TerminalError> {
        self.hub()?.attach(self, id, view, fit)
    }

    pub fn focus(&self, id: &str, view: &str, fit: GridSize) -> Result<(), TerminalError> {
        self.hub()?.focus(self, id, view, fit)
    }

    pub fn fit(&self, id: &str, view: &str, fit: GridSize) -> Result<(), TerminalError> {
        self.hub()?.fit(self, id, view, fit)
    }

    pub fn detach(&self, id: &str, view: &str) -> Result<(), TerminalError> {
        self.hub()?.detach(self, id, view)
    }

    pub fn input(&self, id: &str, bytes: Vec<u8>) -> Result<(), TerminalError> {
        self.hub()?.input(&self.owner, id, bytes)
    }

    pub fn history(
        &self,
        id: &str,
        view: &str,
        start: u64,
        count: u16,
    ) -> Result<(), TerminalError> {
        self.hub()?.history(self, id, view, start, count)
    }

    pub fn close(&self, id: &str) -> Result<(), TerminalError> {
        self.hub()?.close(&self.owner, id)
    }

    pub fn rename(&self, id: &str, title: String) -> Result<(), TerminalError> {
        self.hub()?.rename(&self.owner, id, title)
    }
}

impl Drop for TerminalLink {
    fn drop(&mut self) {
        if let Some(hub) = self.hub.upgrade() {
            hub.disconnect(self.connection);
        }
    }
}

/// A reservation `open` holds while the engine starts its program. Dropped
/// by a panicking start, it removes the reservation so it neither counts
/// toward the limit nor answers a retry forever.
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

/// What one connection is sent: its views' output, in order, and word that
/// the owner's list changed. Several changes while nobody reads are one.
pub struct TerminalSignals {
    output: mpsc::Receiver<TerminalSignal>,
    /// `None` once the link went.
    listed: Option<watch::Receiver<u64>>,
}

impl TerminalSignals {
    /// The next signal; `None` once the connection's link went.
    pub async fn recv(&mut self) -> Option<TerminalSignal> {
        loop {
            let Some(listed) = self.listed.as_mut() else {
                return self.output.recv().await;
            };
            tokio::select! {
                biased;
                changed = listed.changed() => match changed {
                    Ok(()) => return Some(TerminalSignal::Listed),
                    Err(_) => self.listed = None,
                },
                signal = self.output.recv() => return signal,
            }
        }
    }

    /// The next signal waiting now, if any.
    pub fn try_recv(&mut self) -> Option<TerminalSignal> {
        if let Some(listed) = self.listed.as_mut() {
            if listed.has_changed().unwrap_or(false) {
                listed.borrow_and_update();
                return Some(TerminalSignal::Listed);
            }
        }
        self.output.try_recv().ok()
    }
}
