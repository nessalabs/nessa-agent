mod dispatch;
#[cfg(test)]
#[path = "../../../tests/terminal/helper_life.rs"]
mod life_tests;
mod lifecycle;
mod mailbox;
#[cfg(test)]
mod tests;
mod watch;

use super::infrastructure::{HelperChild, HelperSpawner, KeptHelper, SystemHelper};
use super::ipc::{HelperMessage, InventoryHook, InventorySession};
use super::{EngineEvents, RunningTerminal, StartSpec, TerminalEngine, TerminalError, ViewKey};
use mailbox::{ControlWait, Mailbox, OpenWait, RemoteTerminal};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;
use watch::Watch;

const OPEN_WAIT: Duration = Duration::from_secs(5);
const SHUTDOWN_WAIT: Duration = Duration::from_secs(5);
const LONGEST_EARLY_WAIT: Duration = Duration::from_secs(5);
const KEPT_CONNECT_WAIT: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_millis(20);
const LOOK_EVERY: Duration = Duration::from_millis(250);
const DATA_QUEUE: usize = 256;
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Starting,
    Ready,
    Crashed,
    Restarting,
    Stopping,
    Stopped,
}

struct LiveSession {
    events: Arc<dyn EngineEvents>,
    views: HashMap<ViewKey, super::ViewSender>,
    redraw_pending: HashSet<ViewKey>,
}

#[derive(Clone)]
enum ControlFailure {
    TimedOut,
    Stopped,
    Failed(String),
    BrokeAfterStart(String),
}

fn control_error(failure: ControlFailure) -> TerminalError {
    match failure {
        ControlFailure::Stopped | ControlFailure::TimedOut | ControlFailure::BrokeAfterStart(_) => {
            TerminalError::Unknown
        }
        ControlFailure::Failed(_) => TerminalError::Refused,
    }
}

fn start_error(failure: ControlFailure) -> TerminalError {
    match failure {
        ControlFailure::Failed(reason) => TerminalError::Spawn(reason),
        ControlFailure::BrokeAfterStart(reason) => TerminalError::StartUnsure(reason),
        ControlFailure::TimedOut => TerminalError::StartUnsure("no answer in time".into()),
        ControlFailure::Stopped => TerminalError::Unknown,
    }
}

#[derive(Clone, Copy)]
enum WaitOn {
    Close,
    Rename,
}

struct State {
    phase: Phase,
    generation: u64,
    link: u64,
    protocol: u64,
    reached_ready: bool,
    link_dead: bool,
    watch: Watch,
    delivering: bool,
    pinned: bool,
    replay_attaches: bool,
    inventory_complete: bool,
    writer: Option<Arc<Mailbox>>,
    child: Option<Arc<Mutex<Box<dyn HelperChild>>>>,
    sessions: HashMap<String, LiveSession>,
    pending: HashMap<String, Arc<OpenWait>>,
    closing: HashMap<String, Vec<ControlWait>>,
    forgetting: HashMap<String, Vec<ControlWait>>,
    renaming: HashMap<String, Vec<ControlWait>>,
    retaining: Vec<ControlWait>,
    inventory: Vec<InventorySession>,
    omitted: Vec<String>,
    peer: u32,
}

impl State {
    fn replace_link(&mut self) {
        self.link = self.link.wrapping_add(1);
        self.link_dead = false;
        self.pinned = false;
        self.inventory_complete = false;
        self.delivering = false;
        self.watch.linked();
        self.closing.retain(|_, queued| {
            queued.retain(|entry| entry.wait.is_some());
            !queued.is_empty()
        });
    }

    fn stopping(&self) -> bool {
        matches!(self.phase, Phase::Stopping | Phase::Stopped)
    }

    fn enter(&mut self, phase: Phase) -> bool {
        if self.stopping() {
            return false;
        }
        self.phase = phase;
        true
    }

    fn end_session(&mut self, id: &str) -> Option<Arc<dyn EngineEvents>> {
        if let Some(queued) = self.closing.get_mut(id) {
            queued.retain(|entry| entry.wait.is_some());
            if queued.is_empty() {
                self.closing.remove(id);
            }
        }
        self.inventory.retain(|session| session.id != id);
        self.omitted.retain(|held| held != id);
        self.sessions.remove(id).map(|session| session.events)
    }

    fn waits(&mut self, wait: WaitOn) -> &mut HashMap<String, Vec<ControlWait>> {
        match wait {
            WaitOn::Close => &mut self.closing,
            WaitOn::Rename => &mut self.renaming,
        }
    }
}

type FrameHook = std::sync::Arc<dyn Fn(u64, HelperMessage) + Send + Sync>;

struct Supervisor {
    spawner: Arc<dyn HelperSpawner>,
    program: PathBuf,
    socket: PathBuf,
    kept: bool,
    seen: Arc<std::sync::atomic::AtomicU32>,
    state: Mutex<State>,
    changed: Condvar,
    adopt: Mutex<Option<InventoryHook>>,
    frames: Mutex<Option<FrameHook>>,
    next_control: AtomicU64,
    #[cfg(test)]
    entrants: std::sync::atomic::AtomicUsize,
    #[cfg(test)]
    reached_lock: std::sync::atomic::AtomicUsize,
    #[cfg(test)]
    second_gate: Mutex<Option<Arc<Gate>>>,
    #[cfg(test)]
    enqueue_hold: Mutex<Option<EnqueueHold>>,
}

#[cfg(test)]
struct Gate {
    flag: Mutex<bool>,
    wake: Condvar,
}

#[cfg(test)]
struct EnqueueHold {
    entered: Arc<Gate>,
    release: Arc<Gate>,
}

pub struct SupervisedEngine {
    supervisor: Arc<Supervisor>,
    steward: Mutex<Option<JoinHandle<()>>>,
}

impl SupervisedEngine {
    pub fn spawn(socket: PathBuf, program: PathBuf) -> Arc<Self> {
        Self::spawn_with(socket, program, Arc::new(SystemHelper))
    }

    pub fn spawn_kept(socket: PathBuf, program: PathBuf) -> Arc<Self> {
        let seen = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let spawner = Arc::new(KeptHelper::new(Arc::clone(&seen)));
        Self::start_supervisor(socket, program, spawner, true, seen)
    }

    pub fn spawn_with(
        socket: PathBuf,
        program: PathBuf,
        spawner: Arc<dyn HelperSpawner>,
    ) -> Arc<Self> {
        Self::start_supervisor(
            socket,
            program,
            spawner,
            false,
            Arc::new(std::sync::atomic::AtomicU32::new(0)),
        )
    }

    fn start_supervisor(
        socket: PathBuf,
        program: PathBuf,
        spawner: Arc<dyn HelperSpawner>,
        kept: bool,
        seen: Arc<std::sync::atomic::AtomicU32>,
    ) -> Arc<Self> {
        let supervisor = Arc::new(Supervisor {
            spawner,
            program,
            socket,
            kept,
            seen,
            state: Mutex::new(State {
                phase: Phase::Starting,
                generation: 0,
                link: 0,
                protocol: 0,
                reached_ready: false,
                link_dead: false,
                watch: Watch::new(),
                delivering: false,
                pinned: false,
                replay_attaches: false,
                inventory_complete: false,
                writer: None,
                child: None,
                sessions: HashMap::new(),
                pending: HashMap::new(),
                closing: HashMap::new(),
                forgetting: HashMap::new(),
                renaming: HashMap::new(),
                retaining: Vec::new(),
                inventory: Vec::new(),
                omitted: Vec::new(),
                peer: 0,
            }),
            changed: Condvar::new(),
            adopt: Mutex::new(None),
            frames: Mutex::new(None),
            next_control: AtomicU64::new(1),
            #[cfg(test)]
            entrants: std::sync::atomic::AtomicUsize::new(0),
            #[cfg(test)]
            reached_lock: std::sync::atomic::AtomicUsize::new(0),
            #[cfg(test)]
            second_gate: Mutex::new(None),
            #[cfg(test)]
            enqueue_hold: Mutex::new(None),
        });
        Arc::new(Self {
            supervisor,
            steward: Mutex::new(None),
        })
    }

    fn ensure_started(&self) {
        let mut steward = self
            .steward
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if steward.is_some() {
            return;
        }
        let supervisor = Arc::clone(&self.supervisor);
        *steward = std::thread::Builder::new()
            .name("terminal-helper".into())
            .spawn(move || supervisor.steward())
            .ok();
    }

    pub fn helper_process_id(&self) -> Option<u32> {
        let peer = self.supervisor.lock().peer;
        if peer != 0 {
            return Some(peer);
        }
        let child = self.supervisor.lock().child.clone();
        child.map(|child| {
            child
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .id()
        })
    }
}

impl Drop for SupervisedEngine {
    fn drop(&mut self) {
        let steward = self
            .steward
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(steward) = steward {
            self.supervisor.shutdown();
            let _ = steward.join();
        } else {
            self.supervisor.lock().phase = Phase::Stopped;
        }
    }
}

impl TerminalEngine for SupervisedEngine {
    fn start(
        &self,
        id: &str,
        spec: &StartSpec,
        events: Arc<dyn EngineEvents>,
    ) -> Result<Box<dyn RunningTerminal>, TerminalError> {
        self.ensure_started();
        if !self.supervisor.wait_ready(OPEN_WAIT) {
            return Err(TerminalError::Unavailable);
        }
        let pending = Arc::new(OpenWait::new());
        let queued = {
            let mut state = self.supervisor.lock();
            if state.phase != Phase::Ready {
                return Err(TerminalError::Unavailable);
            }
            let Some(writer) = state.writer.clone() else {
                return Err(TerminalError::Unavailable);
            };
            state.sessions.insert(
                id.to_owned(),
                LiveSession {
                    events,
                    views: HashMap::new(),
                    redraw_pending: HashSet::new(),
                },
            );
            state.pending.insert(id.to_owned(), Arc::clone(&pending));
            writer.push_control(HelperMessage::Open {
                id: id.to_owned(),
                spec: Box::new(spec.clone()),
            })
        };
        if !queued {
            let mut state = self.supervisor.lock();
            state.sessions.remove(id);
            state.pending.remove(id);
            return Err(TerminalError::Unavailable);
        }
        match pending.wait(OPEN_WAIT) {
            Ok(()) => Ok(Box::new(RemoteTerminal {
                id: id.to_owned(),
                supervisor: Arc::clone(&self.supervisor),
            })),
            Err(failure) => {
                {
                    let mut state = self.supervisor.lock();
                    state.sessions.remove(id);
                    state.pending.remove(id);
                }
                if matches!(failure, ControlFailure::TimedOut) {
                    self.supervisor.push_control(HelperMessage::Close {
                        id: id.to_owned(),
                        token: 0,
                    });
                }
                Err(start_error(failure))
            }
        }
    }

    fn inventory(&self) -> Option<Vec<InventorySession>> {
        let state = self.supervisor.lock();
        if state.phase != Phase::Ready {
            return None;
        }
        Some(state.inventory.clone())
    }

    fn omitted(&self) -> Vec<String> {
        let state = self.supervisor.lock();
        if state.phase != Phase::Ready && !state.inventory_complete {
            return Vec::new();
        }
        state.omitted.clone()
    }

    fn wait_ready(&self, limit: Duration) -> bool {
        self.ensure_started();
        self.supervisor.wait_ready(limit)
    }

    fn close_session(&self, id: &str) -> Result<super::SessionClose, TerminalError> {
        self.supervisor.request(
            id,
            HelperMessage::Close {
                id: id.to_owned(),
                token: 0,
            },
            WaitOn::Close,
        )?;
        Ok(super::SessionClose::Confirmed)
    }

    fn prepare_open(&self) -> Result<(), TerminalError> {
        self.ensure_started();
        if self.supervisor.wait_ready(OPEN_WAIT) {
            Ok(())
        } else {
            Err(TerminalError::Unavailable)
        }
    }

    fn on_frames(&self, hook: std::sync::Arc<dyn Fn(u64, HelperMessage) + Send + Sync>) {
        *self
            .supervisor
            .frames
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(hook);
    }

    fn is_current_frame(&self, epoch: u64) -> bool {
        self.supervisor.lock().link == epoch
    }

    fn acknowledge_resume_clear(&self, epoch: u64, id: String, token: u64) {
        let state = self.supervisor.lock();
        if state.link == epoch {
            if let Some(writer) = &state.writer {
                writer.push_control(HelperMessage::ResumeCleared { id, token });
            }
        }
    }

    fn apply_frame(&self, epoch: u64, message: HelperMessage) {
        self.supervisor.on_message(epoch, message);
    }

    fn mark_saturated(&self, epoch: u64, id: &str, connection: u64, view: &str) {
        if self.supervisor.lock().link != epoch {
            return;
        }
        self.supervisor
            .note_saturated(id.to_owned(), connection, view.to_owned());
    }

    fn retry_close(&self, id: &str) {
        let mut state = self.supervisor.lock();
        let Some(writer) = state.writer.clone() else {
            return;
        };
        if state
            .closing
            .get(id)
            .is_some_and(|pending| pending.iter().any(|entry| entry.wait.is_none()))
        {
            return;
        }
        let token = self.supervisor.allocate_token();
        if writer.push_control(HelperMessage::Close {
            id: id.to_owned(),
            token,
        }) {
            state
                .closing
                .entry(id.to_owned())
                .or_default()
                .push(ControlWait { token, wait: None });
        }
    }

    fn note_inventory_applied(&self) {
        {
            let mut state = self.supervisor.lock();
            if state.phase == Phase::Starting && state.pinned && state.inventory_complete {
                state.reached_ready = state.enter(Phase::Ready);
            }
        }
        self.supervisor.changed.notify_all();
    }

    fn rename_session(
        &self,
        id: &str,
        title: &str,
    ) -> Result<Option<super::RecordedRename>, TerminalError> {
        let (token, recorded) = self.supervisor.request(
            id,
            HelperMessage::Rename {
                id: id.to_owned(),
                title: title.to_owned(),
                token: 0,
            },
            WaitOn::Rename,
        )?;
        let Some(title) = recorded else {
            return Err(TerminalError::Unavailable);
        };
        Ok(Some(super::RecordedRename { token, title }))
    }

    fn on_inventory(&self, hook: InventoryHook) {
        *self
            .supervisor
            .adopt
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(hook);
        self.ensure_started();
    }

    fn bind(
        &self,
        id: &str,
        events: Arc<dyn EngineEvents>,
    ) -> Result<Box<dyn RunningTerminal>, TerminalError> {
        self.ensure_started();
        let admitted = {
            let state = self.supervisor.lock();
            state.phase == Phase::Ready || state.inventory_complete
        };
        if !admitted {
            if super::lane::on_this_thread() {
                return Err(TerminalError::Unavailable);
            }
            if !self.supervisor.wait_ready(OPEN_WAIT) {
                return Err(TerminalError::Unavailable);
            }
        }
        let mut state = self.supervisor.lock();
        if state.phase != Phase::Ready && !state.inventory_complete {
            return Err(TerminalError::Unavailable);
        }
        if state.sessions.contains_key(id) {
            return Ok(Box::new(RemoteTerminal {
                id: id.to_owned(),
                supervisor: Arc::clone(&self.supervisor),
            }));
        }
        if state.inventory_complete && !state.inventory.iter().any(|session| session.id == id) {
            return Err(TerminalError::NotFound);
        }
        state.sessions.insert(
            id.to_owned(),
            LiveSession {
                events,
                views: HashMap::new(),
                redraw_pending: HashSet::new(),
            },
        );
        Ok(Box::new(RemoteTerminal {
            id: id.to_owned(),
            supervisor: Arc::clone(&self.supervisor),
        }))
    }
}
