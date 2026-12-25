use super::infrastructure::{HelperChild, HelperSpawn, HelperSpawner, KeptHelper, SystemHelper};
use super::ipc::{self, HelperMessage, InventoryHook, InventorySession};
use super::{
    EngineCommand, EngineEvents, RunningTerminal, StartSpec, TerminalEngine, TerminalError,
    TerminalSignal, ViewKey,
};
use nessa_timer::clock;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::BufReader;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

const OPEN_WAIT: Duration = Duration::from_secs(5);
const SHUTDOWN_WAIT: Duration = Duration::from_secs(5);
const EARLY_BACKOFF: Duration = Duration::from_millis(200);
const POLL: Duration = Duration::from_millis(20);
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

struct OpenWait {
    result: Mutex<Option<Result<(), ControlFailure>>>,
    title: Mutex<Option<String>>,
    done: Condvar,
}

struct ControlWait {
    token: u64,
    wait: Option<Arc<OpenWait>>,
}

impl OpenWait {
    fn new() -> Self {
        Self {
            result: Mutex::new(None),
            title: Mutex::new(None),
            done: Condvar::new(),
        }
    }

    fn note_title(&self, title: String) {
        *self
            .title
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(title);
    }

    fn title(&self) -> Option<String> {
        self.title
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn wait(&self, limit: Duration) -> Result<(), ControlFailure> {
        let deadline = clock::os::now() + limit;
        let mut result = self
            .result
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        while result.is_none() {
            let now = clock::os::now();
            if now >= deadline {
                return Err(ControlFailure::TimedOut);
            }
            let (guard, timeout) = self
                .done
                .wait_timeout(result, deadline - now)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            result = guard;
            if timeout.timed_out() && result.is_none() {
                return Err(ControlFailure::TimedOut);
            }
        }
        result.clone().unwrap_or(Err(ControlFailure::TimedOut))
    }

    fn finish(&self, value: Result<(), ControlFailure>) {
        let mut result = self
            .result
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if result.is_none() {
            *result = Some(value);
            self.done.notify_all();
        }
    }
}

struct Mailbox {
    queues: Mutex<MailboxQueues>,
    wake: Condvar,
}

struct MailboxQueues {
    control: VecDeque<HelperMessage>,
    data: VecDeque<HelperMessage>,
    closed: bool,
}

impl Mailbox {
    fn new() -> Self {
        Self {
            queues: Mutex::new(MailboxQueues {
                control: VecDeque::new(),
                data: VecDeque::new(),
                closed: false,
            }),
            wake: Condvar::new(),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, MailboxQueues> {
        self.queues
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn push_control(&self, message: HelperMessage) -> bool {
        let mut queues = self.lock();
        if queues.closed {
            return false;
        }
        queues.control.push_back(message);
        self.wake.notify_one();
        true
    }

    #[cfg(test)]
    fn try_push(&self, message: HelperMessage) -> bool {
        let mut queues = self.lock();
        if queues.closed || queues.data.len() >= DATA_QUEUE {
            return false;
        }
        queues.data.push_back(message);
        self.wake.notify_one();
        true
    }

    fn push_inputs(&self, messages: Vec<HelperMessage>, wait: bool) -> bool {
        if messages.is_empty() {
            return !self.lock().closed;
        }
        if messages.len() <= DATA_QUEUE {
            return self.push_inputs_together(messages, wait);
        }
        let mut pending = messages;
        while !pending.is_empty() {
            let end = DATA_QUEUE.min(pending.len());
            let next = pending.drain(..end).collect();
            if !self.push_inputs_together(next, wait) {
                return false;
            }
        }
        true
    }

    fn push_inputs_together(&self, messages: Vec<HelperMessage>, wait: bool) -> bool {
        let need = messages.len();
        let deadline = clock::os::now() + OPEN_WAIT;
        let mut queues = self.lock();
        loop {
            if queues.closed {
                return false;
            }
            if queues.data.len() + need <= DATA_QUEUE {
                queues.data.extend(messages);
                self.wake.notify_one();
                return true;
            }
            if !wait {
                return false;
            }
            let now = clock::os::now();
            if now >= deadline {
                return false;
            }
            let (guard, _) = self
                .wake
                .wait_timeout(queues, deadline - now)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            queues = guard;
        }
    }

    fn close(&self) {
        self.lock().closed = true;
        self.wake.notify_all();
    }

    fn recv(&self) -> Option<HelperMessage> {
        let mut queues = self.lock();
        loop {
            if let Some(message) = queues.control.pop_front() {
                return Some(message);
            }
            if let Some(message) = queues.data.pop_front() {
                self.wake.notify_all();
                return Some(message);
            }
            if queues.closed {
                return None;
            }
            queues = self
                .wake
                .wait(queues)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }
}

struct State {
    phase: Phase,
    generation: u64,
    link: u64,
    protocol: u64,
    reached_ready: bool,
    link_dead: bool,
    wedged: bool,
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

type FrameHook = std::sync::Arc<dyn Fn(u64, HelperMessage) + Send + Sync>;

struct Supervisor {
    spawner: Arc<dyn HelperSpawner>,
    program: PathBuf,
    socket: PathBuf,
    /// Shepherd owns the process. A dropped server leaves it running.
    kept: bool,
    seen: Arc<std::sync::atomic::AtomicU32>,
    state: Mutex<State>,
    changed: Condvar,
    adopt: Mutex<Option<InventoryHook>>,
    /// The hub's lane. The reader forwards each frame here and does nothing else.
    frames: Mutex<Option<FrameHook>>,
    /// Advanced only while `state` is held, in the same step that pushes
    /// the message. A caller that queues later gets a higher token, which
    /// is the order the helper applies one control frame at a time.
    next_control: AtomicU64,
    /// Calls that have entered a control request.
    #[cfg(test)]
    entrants: std::sync::atomic::AtomicUsize,
    /// Calls that have reached `state` and not yet taken it.
    #[cfg(test)]
    reached_lock: std::sync::atomic::AtomicUsize,
    /// Parks every caller after the first, before `state` is taken.
    #[cfg(test)]
    second_gate: Mutex<Option<Arc<Gate>>>,
    /// Held across the gap between taking a token and pushing it, so a
    /// test can show a second caller does not take a token in that gap.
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
                wedged: false,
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

fn start_error(failure: ControlFailure) -> TerminalError {
    match failure {
        ControlFailure::Failed(reason) => TerminalError::Spawn(reason),
        ControlFailure::BrokeAfterStart(reason) => TerminalError::StartUnsure(reason),
        ControlFailure::TimedOut => TerminalError::StartUnsure("no answer in time".into()),
        ControlFailure::Stopped => TerminalError::Unknown,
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
                state.phase = Phase::Ready;
                state.reached_ready = true;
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

struct RemoteTerminal {
    id: String,
    supervisor: Arc<Supervisor>,
}

impl RunningTerminal for RemoteTerminal {
    fn send(&self, command: EngineCommand) -> Result<(), TerminalError> {
        enum Outgoing {
            None,
            Close(HelperMessage),
            Data(HelperMessage),
            Input(Vec<u8>),
            Attach {
                message: HelperMessage,
                key: super::ViewKey,
                out: super::ViewSender,
            },
            Detach {
                message: HelperMessage,
                key: super::ViewKey,
            },
        }
        let outgoing = {
            let mut state = self.supervisor.lock();
            let defer = state.replay_attaches && state.phase == Phase::Starting;
            let Some(session) = state.sessions.get_mut(&self.id) else {
                return Err(TerminalError::Unavailable);
            };
            match command {
                EngineCommand::Attach { key, out } => {
                    let message = HelperMessage::Attach {
                        id: self.id.clone(),
                        connection: key.connection,
                        view: key.view.clone(),
                    };
                    if defer {
                        session.views.insert(key, out);
                        Outgoing::None
                    } else {
                        Outgoing::Attach { message, key, out }
                    }
                }
                #[cfg(test)]
                EngineCommand::Fault | EngineCommand::Fail => Outgoing::None,
                EngineCommand::Detach { key } => Outgoing::Detach {
                    message: HelperMessage::Detach {
                        id: self.id.clone(),
                        connection: key.connection,
                        view: key.view.clone(),
                    },
                    key,
                },
                EngineCommand::Input(bytes) => Outgoing::Input(bytes),
                EngineCommand::Resize(size) => Outgoing::Data(HelperMessage::Resize {
                    id: self.id.clone(),
                    cols: size.cols,
                    rows: size.rows,
                }),
                EngineCommand::History { key, start, count } => {
                    Outgoing::Data(HelperMessage::History {
                        id: self.id.clone(),
                        connection: key.connection,
                        view: key.view,
                        start,
                        count,
                    })
                }
                EngineCommand::Close => Outgoing::Close(HelperMessage::Close {
                    id: self.id.clone(),
                    token: 0,
                }),
            }
        };
        match outgoing {
            Outgoing::None => Ok(()),
            Outgoing::Input(bytes) => self
                .supervisor
                .enqueue_frames(super::ipc::fit_input(&self.id, bytes)),
            Outgoing::Close(message) => {
                self.supervisor.push_control(message);
                Ok(())
            }
            Outgoing::Data(message) => self.supervisor.enqueue_frames(vec![message]),
            Outgoing::Attach { message, key, out } => self.register_attach(message, key, out),
            Outgoing::Detach { message, key } => {
                let queued = self.supervisor.enqueue_frames(vec![message]);
                let mut state = self.supervisor.lock();
                if let Some(session) = state.sessions.get_mut(&self.id) {
                    session.views.remove(&key);
                    session.redraw_pending.remove(&key);
                }
                queued
            }
        }
    }
}

impl RemoteTerminal {
    fn register_attach(
        &self,
        message: HelperMessage,
        key: super::ViewKey,
        out: super::ViewSender,
    ) -> Result<(), TerminalError> {
        {
            let mut state = self.supervisor.lock();
            let Some(session) = state.sessions.get_mut(&self.id) else {
                return Err(TerminalError::Unavailable);
            };
            session.views.insert(key.clone(), out.clone());
        }
        if let Err(error) = self.supervisor.enqueue_frames(vec![message]) {
            let mut state = self.supervisor.lock();
            if let Some(session) = state.sessions.get_mut(&self.id) {
                if session
                    .views
                    .get(&key)
                    .is_some_and(|held| held.same_channel(&out))
                {
                    session.views.remove(&key);
                }
            }
            return Err(error);
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum WaitOn {
    Close,
    Rename,
}

impl State {
    fn replace_link(&mut self) {
        self.link = self.link.wrapping_add(1);
        self.closing.retain(|_, queued| {
            queued.retain(|entry| entry.wait.is_some());
            !queued.is_empty()
        });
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

fn take_control(pending: &mut Vec<ControlWait>, token: u64) -> Option<ControlWait> {
    let index = pending.iter().position(|held| held.token == token)?;
    Some(pending.remove(index))
}

fn take_session(
    pending: &mut HashMap<String, Vec<ControlWait>>,
    id: &str,
    token: u64,
) -> Option<ControlWait> {
    let taken = {
        let queued = pending.get_mut(id)?;
        take_control(queued, token)?
    };
    if pending.get(id).is_some_and(|queued| queued.is_empty()) {
        pending.remove(id);
    }
    Some(taken)
}

fn stamp(message: HelperMessage, token: u64) -> HelperMessage {
    match message {
        HelperMessage::Close { id, .. } => HelperMessage::Close { id, token },
        HelperMessage::Rename { id, title, .. } => HelperMessage::Rename { id, title, token },
        other => other,
    }
}

impl Supervisor {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn request(
        &self,
        id: &str,
        message: HelperMessage,
        wait: WaitOn,
    ) -> Result<(u64, Option<String>), TerminalError> {
        super::lane::refuse_wait()?;
        #[cfg(test)]
        self.enter_control();
        let pending = Arc::new(OpenWait::new());
        let queued = {
            let mut state = self.lock();
            let Some(writer) = state.writer.clone() else {
                return Err(TerminalError::Unavailable);
            };
            let token = self.allocate_token();
            state
                .waits(wait)
                .entry(id.to_owned())
                .or_default()
                .push(ControlWait {
                    token,
                    wait: Some(Arc::clone(&pending)),
                });
            (token, writer.push_control(stamp(message, token)))
        };
        let (token, queued) = queued;
        if !queued {
            self.drop_control(id, wait, token);
            return Err(TerminalError::Refused);
        }
        if let Err(failure) = pending.wait(OPEN_WAIT) {
            self.drop_control(id, wait, token);
            return Err(control_error(failure));
        }
        Ok((token, pending.title()))
    }

    #[cfg(test)]
    fn enter_control(&self) {
        let arrived = self
            .entrants
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            + 1;
        if arrived > 1 {
            let gate = self
                .second_gate
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone();
            if let Some(gate) = gate {
                let mut go = gate
                    .flag
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                while !*go {
                    go = gate
                        .wake
                        .wait(go)
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                }
            }
        }
        self.reached_lock
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    /// The next token. The caller holds `state`, and the push that uses
    /// this token happens before that guard is dropped.
    fn allocate_token(&self) -> u64 {
        let token = self.next_control.fetch_add(1, Ordering::Relaxed);
        #[cfg(test)]
        self.pause_enqueue();
        token
    }

    #[cfg(test)]
    fn pause_enqueue(&self) {
        let hold = self
            .enqueue_hold
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        let Some(hold) = hold else {
            return;
        };
        {
            let mut entered = hold
                .entered
                .flag
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *entered = true;
            hold.entered.wake.notify_all();
        }
        let mut release = hold
            .release
            .flag
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        while !*release {
            release = hold
                .release
                .wake
                .wait(release)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }

    fn drop_control(&self, id: &str, wait: WaitOn, token: u64) {
        let mut state = self.lock();
        let empty = {
            let Some(pending) = state.waits(wait).get_mut(id) else {
                return;
            };
            pending.retain(|held| held.token != token);
            pending.is_empty()
        };
        if empty {
            state.waits(wait).remove(id);
        }
    }

    fn settle_closing(&self, sessions: &[InventorySession], omitted: &[String]) {
        let gone = {
            let mut state = self.lock();
            let gone = |id: &String| {
                !omitted.contains(id) && !sessions.iter().any(|session| &session.id == id)
            };
            let ids: Vec<String> = state
                .closing
                .keys()
                .filter(|id| gone(id))
                .cloned()
                .collect();
            ids.into_iter()
                .filter_map(|id| state.closing.remove(&id))
                .collect::<Vec<_>>()
        };
        for waiter in gone.into_iter().flatten() {
            if let Some(wait) = waiter.wait {
                wait.finish(Ok(()));
            }
        }
    }

    fn fail_waits(&self) {
        let (closing, forgetting, renaming, retaining) = {
            let mut state = self.lock();
            (
                std::mem::take(&mut state.closing),
                std::mem::take(&mut state.forgetting),
                std::mem::take(&mut state.renaming),
                std::mem::take(&mut state.retaining),
            )
        };
        for waiter in closing
            .into_values()
            .flatten()
            .chain(forgetting.into_values().flatten())
            .chain(renaming.into_values().flatten())
            .chain(retaining)
        {
            if let Some(wait) = waiter.wait {
                wait.finish(Err(ControlFailure::Stopped));
            }
        }
    }

    fn steward(self: Arc<Self>) {
        loop {
            if self.lock().phase == Phase::Stopping || self.lock().phase == Phase::Stopped {
                break;
            }
            let generation = {
                let mut state = self.lock();
                state.generation = state.generation.wrapping_add(1);
                state.replace_link();
                state.phase = Phase::Starting;
                state.reached_ready = false;
                state.link_dead = false;
                state.wedged = false;
                state.pinned = false;
                state.inventory_complete = false;
                state.writer = None;
                state.generation
            };
            self.changed.notify_all();
            match self.launch() {
                Ok(child) => self.run_generation(generation, child),
                Err(_) => {
                    if !self.kept {
                        self.kill_child();
                    }
                    let mut state = self.lock();
                    if state.generation == generation {
                        state.phase = Phase::Crashed;
                        state.child = None;
                    }
                }
            }
            if self.lock().phase == Phase::Stopping {
                break;
            }
            let (early, sessions, pending, writer) = {
                let mut state = self.lock();
                let early = !state.reached_ready;
                if state.generation == generation && state.phase != Phase::Stopping {
                    state.phase = Phase::Crashed;
                }
                (
                    early,
                    std::mem::take(&mut state.sessions),
                    std::mem::take(&mut state.pending),
                    state.writer.take(),
                )
            };
            if let Some(writer) = writer {
                writer.close();
            }
            self.finish_sessions(sessions, pending);
            self.fail_waits();
            self.changed.notify_all();
            if self.lock().phase == Phase::Stopping {
                break;
            }
            {
                let mut state = self.lock();
                state.phase = Phase::Restarting;
                state.replay_attaches = false;
            }
            if early {
                clock::os::sleep(EARLY_BACKOFF);
            }
        }
        self.finish_stopped();
    }

    fn finish_stopped(&self) {
        let writer = {
            let mut state = self.lock();
            state.child = None;
            state.writer.take()
        };
        if let Some(writer) = writer {
            writer.close();
        }
        self.lock().phase = Phase::Stopped;
        self.changed.notify_all();
    }

    fn launch(self: &Arc<Self>) -> std::io::Result<Arc<Mutex<Box<dyn HelperChild>>>> {
        if !self.kept {
            let _ = std::fs::remove_file(&self.socket);
        }
        let child = self.spawner.spawn(&HelperSpawn {
            program: self.program.clone(),
            socket: self.socket.clone(),
        })?;
        let child = Arc::new(Mutex::new(child));
        self.lock().child = Some(Arc::clone(&child));
        let stream = self.connect(child.clone())?;
        let peer = super::helper_socket::peer_pid(&stream).unwrap_or(0);
        self.lock().peer = peer;
        {
            let mut child = child
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            child.attached(peer);
        }
        let (reader, writer) = split(stream)?;
        let mailbox = Arc::new(Mailbox::new());
        self.lock().writer = Some(Arc::clone(&mailbox));
        let link = self.lock().link;
        self.spawn_writer(link, writer, mailbox);
        self.spawn_reader(link, reader);
        Ok(child)
    }

    fn connect(&self, child: Arc<Mutex<Box<dyn HelperChild>>>) -> std::io::Result<UnixStream> {
        let limit = if self.kept {
            Duration::from_secs(30)
        } else {
            OPEN_WAIT
        };
        let deadline = clock::os::now() + limit;
        loop {
            if clock::os::now() >= deadline {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "terminal helper did not listen",
                ));
            }
            if !self.kept
                && child
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .try_wait()
            {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::BrokenPipe,
                    "terminal helper exited before it listened",
                ));
            }
            match UnixStream::connect(&self.socket) {
                Ok(stream) => return Ok(stream),
                Err(_) => clock::os::sleep(POLL),
            }
        }
    }

    fn run_generation(self: &Arc<Self>, generation: u64, child: Arc<Mutex<Box<dyn HelperChild>>>) {
        loop {
            let phase = self.lock().phase;
            if phase == Phase::Stopping || phase == Phase::Stopped {
                self.stop_child(&child);
                return;
            }
            let (link_dead, wedged) = {
                let state = self.lock();
                (state.link_dead, state.wedged)
            };
            let exited = child
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .try_wait();
            if wedged && self.lock().generation == generation {
                self.stop_child(&child);
                return;
            }
            if link_dead && self.kept && !exited && self.lock().generation == generation {
                match self.reconnect(Arc::clone(&child)) {
                    Ok(()) => continue,
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => return,
                    Err(_) if child_exited(&child) => return,
                    Err(_) => {
                        clock::os::sleep(POLL);
                        continue;
                    }
                }
            }
            if (link_dead || exited) && self.lock().generation == generation {
                self.stop_child(&child);
                return;
            }
            let state = self.lock();
            let (_guard, _) = self
                .changed
                .wait_timeout(state, POLL)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }

    fn reconnect(self: &Arc<Self>, child: Arc<Mutex<Box<dyn HelperChild>>>) -> std::io::Result<()> {
        if let Some(writer) = self.lock().writer.take() {
            writer.close();
        }
        let previous = self.lock().peer;
        let stream = self.connect(Arc::clone(&child))?;
        let peer = super::helper_socket::peer_pid(&stream).unwrap_or(0);
        if previous != 0 && peer != 0 && peer != previous {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "terminal helper process changed",
            ));
        }
        let link = {
            let mut state = self.lock();
            state.replace_link();
            state.link_dead = false;
            state.pinned = false;
            state.phase = Phase::Starting;
            state.inventory_complete = false;
            state.replay_attaches = true;
            state.peer = peer;
            state.link
        };
        {
            let mut held = child
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            held.attached(peer);
        }
        let (reader, writer) = split(stream)?;
        let mailbox = Arc::new(Mailbox::new());
        self.lock().writer = Some(Arc::clone(&mailbox));
        self.spawn_writer(link, writer, mailbox);
        self.spawn_reader(link, reader);
        Ok(())
    }

    fn stop_child(&self, child: &Mutex<Box<dyn HelperChild>>) {
        let stopping = self.lock().phase == Phase::Stopping;
        if stopping && self.kept {
            child
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .release();
            return;
        }
        if stopping && !child_exited(child) {
            let _ = self.push_control(HelperMessage::Shutdown);
            let deadline = clock::os::now() + SHUTDOWN_WAIT;
            while clock::os::now() < deadline && !child_exited(child) {
                clock::os::sleep(POLL);
            }
        }
        let mut child = child
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !child.try_wait() {
            child.kill();
        }
        child.wait();
    }

    fn finish_sessions(
        &self,
        sessions: HashMap<String, LiveSession>,
        pending: HashMap<String, Arc<OpenWait>>,
    ) {
        for (_, pending) in pending {
            pending.finish(Err(ControlFailure::Stopped));
        }
        let [error, exit] = ipc::ended_messages();
        for (id, session) in sessions {
            session.events.exited(&id, None, None);
            for (key, out) in session.views {
                let said = |message: &String| TerminalSignal::Output {
                    terminal_id: id.clone(),
                    view_id: key.view.clone(),
                    message: message.clone(),
                };
                out.end(vec![said(&error), said(&exit)]);
            }
        }
    }

    fn kill_child(&self) {
        let child = self.lock().child.clone();
        if let Some(child) = child {
            let mut child = child
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if !child.try_wait() {
                child.kill();
            }
            child.wait();
        }
    }

    fn wait_ready(&self, limit: Duration) -> bool {
        if super::lane::refuse_wait().is_err() {
            return false;
        }
        let deadline = clock::os::now() + limit;
        let mut state = self.lock();
        loop {
            if state.phase == Phase::Ready {
                return true;
            }
            if matches!(state.phase, Phase::Stopping | Phase::Stopped) {
                return false;
            }
            let now = clock::os::now();
            if now >= deadline {
                return false;
            }
            let (guard, timeout) = self
                .changed
                .wait_timeout(state, deadline - now)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state = guard;
            if timeout.timed_out() && state.phase != Phase::Ready {
                return false;
            }
        }
    }

    fn push_control(&self, message: HelperMessage) -> bool {
        self.lock()
            .writer
            .as_ref()
            .is_some_and(|writer| writer.push_control(message))
    }

    fn enqueue_frames(&self, messages: Vec<HelperMessage>) -> Result<(), TerminalError> {
        let Some(writer) = self.lock().writer.clone() else {
            return Err(TerminalError::Unavailable);
        };
        let queued = match tokio::runtime::Handle::try_current() {
            Ok(handle) if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread => {
                tokio::task::block_in_place(|| writer.push_inputs(messages, true))
            }
            Ok(_) => writer.push_inputs(messages, false),
            Err(_) => writer.push_inputs(messages, true),
        };
        if queued {
            Ok(())
        } else {
            Err(TerminalError::Unavailable)
        }
    }

    fn shutdown(&self) {
        {
            let mut state = self.lock();
            if matches!(state.phase, Phase::Stopping | Phase::Stopped) {
                return;
            }
            state.phase = Phase::Stopping;
        }
        self.changed.notify_all();
        if self.kept {
            if let Some(writer) = self.lock().writer.clone() {
                writer.close();
            }
        } else {
            let _ = self.push_control(HelperMessage::Shutdown);
        }
        let deadline = clock::os::now() + SHUTDOWN_WAIT + Duration::from_secs(1);
        let mut state = self.lock();
        while state.phase != Phase::Stopped && clock::os::now() < deadline {
            let now = clock::os::now();
            if now >= deadline {
                break;
            }
            let (guard, _) = self
                .changed
                .wait_timeout(state, deadline - now)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state = guard;
        }
    }

    fn spawn_writer(self: &Arc<Self>, link: u64, writer: UnixStream, incoming: Arc<Mailbox>) {
        let supervisor = Arc::clone(self);
        std::thread::Builder::new()
            .name("terminal-helper-write".into())
            .spawn(move || {
                let _ = writer.set_write_timeout(Some(WRITE_TIMEOUT));
                let mut writer = SocketClose(writer);
                while let Some(message) = incoming.recv() {
                    let (epoch, protocol) = {
                        let state = supervisor.lock();
                        (state.link, state.protocol)
                    };
                    if epoch != link {
                        break;
                    }
                    match ipc::write_frame(&mut writer, protocol, &message) {
                        Ok(()) => {}
                        Err(error) if error.kind() == std::io::ErrorKind::TimedOut => {
                            supervisor.mark_wedged(link);
                            break;
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::InvalidData => {
                            match ipc::session_id(&message) {
                                Some(id) => {
                                    let id = id.to_owned();
                                    let close = !matches!(message, HelperMessage::Close { .. });
                                    supervisor.fail_unencodable(&id, close);
                                }
                                None => {
                                    supervisor.mark_dead(link);
                                    break;
                                }
                            }
                        }
                        Err(_) => {
                            supervisor.mark_dead(link);
                            break;
                        }
                    }
                }
            })
            .ok();
    }

    fn spawn_reader(self: &Arc<Self>, link: u64, reader: UnixStream) {
        let supervisor = Arc::clone(self);
        std::thread::Builder::new()
            .name("terminal-helper-read".into())
            .spawn(move || {
                super::lane::enter_reader();
                let mut reader = BufReader::new(SocketClose(reader));
                while let Ok(envelope) = ipc::read_frame(&mut reader) {
                    if !supervisor.accept_frame(link, &envelope) {
                        continue;
                    }
                    supervisor.deliver(link, envelope.message);
                }
                supervisor.mark_dead(link);
            })
            .ok();
    }

    fn accept_frame(&self, epoch: u64, envelope: &ipc::Envelope) -> bool {
        let mut state = self.lock();
        if state.link != epoch {
            return false;
        }
        if !state.pinned {
            if !matches!(envelope.message, HelperMessage::Ready) {
                return false;
            }
            state.protocol = envelope.generation;
            state.pinned = true;
            return true;
        }
        envelope.generation == state.protocol
    }

    fn mark_dead(&self, link: u64) {
        let mut state = self.lock();
        if state.link == link {
            state.link_dead = true;
            if !self.kept && matches!(state.phase, Phase::Ready | Phase::Starting) {
                state.phase = Phase::Crashed;
            }
        }
        self.changed.notify_all();
    }

    fn fail_unencodable(&self, id: &str, close: bool) {
        let events = self
            .lock()
            .sessions
            .get(id)
            .map(|session| Arc::clone(&session.events));
        if let Some(events) = events {
            events.exited(id, None, None);
        }
        if close {
            self.push_control(HelperMessage::Close {
                id: id.to_owned(),
                token: 0,
            });
        }
    }

    fn mark_wedged(&self, link: u64) {
        let mut state = self.lock();
        if state.link == link {
            state.link_dead = true;
            state.wedged = true;
            if matches!(state.phase, Phase::Ready | Phase::Starting) {
                state.phase = Phase::Crashed;
            }
        }
        self.changed.notify_all();
    }

    fn deliver(&self, link: u64, message: HelperMessage) {
        let hook = self
            .frames
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        if let Some(hook) = hook {
            hook(link, message);
        } else {
            self.on_message(link, message);
        }
    }

    fn on_message(&self, link: u64, message: HelperMessage) {
        if self.lock().link != link {
            return;
        }
        match message {
            HelperMessage::Ready => {
                let peer = self.lock().peer;
                if peer != 0 {
                    self.seen.store(peer, std::sync::atomic::Ordering::Release);
                }
                self.changed.notify_all();
            }
            HelperMessage::Inventory {
                sessions,
                omitted,
                page,
                done,
            } => {
                let (replay, described, held) = {
                    let mut state = self.lock();
                    let mut inventory = std::mem::take(&mut state.inventory);
                    let mut omitted_ids = std::mem::take(&mut state.omitted);
                    let finished = ipc::extend_inventory(
                        &mut inventory,
                        &mut omitted_ids,
                        page,
                        sessions,
                        omitted,
                        done,
                    );
                    state.inventory = inventory;
                    state.omitted = omitted_ids;
                    let finished = finished
                        && state.link == link
                        && state.phase == Phase::Starting
                        && state.pinned;
                    if !finished {
                        (Vec::new(), None, Vec::new())
                    } else {
                        state.inventory_complete = true;
                        let replay = if state.replay_attaches {
                            state.replay_attaches = false;
                            state
                                .sessions
                                .iter()
                                .flat_map(|(id, session)| {
                                    session.views.keys().map(|key| HelperMessage::Attach {
                                        id: id.clone(),
                                        connection: key.connection,
                                        view: key.view.clone(),
                                    })
                                })
                                .collect()
                        } else {
                            Vec::new()
                        };
                        (replay, Some(state.inventory.clone()), state.omitted.clone())
                    }
                };
                for message in replay {
                    self.push_control(message);
                }
                self.flush_redraws();
                if let Some(described) = described {
                    let hook = self
                        .adopt
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .clone();
                    let hooked = hook.is_some();
                    if let Some(hook) = hook {
                        hook(described.clone(), held.clone());
                    }
                    self.settle_closing(&described, &held);
                    if !hooked {
                        let mut state = self.lock();
                        if state.link == link && state.phase == Phase::Starting && state.pinned {
                            state.phase = Phase::Ready;
                            state.reached_ready = true;
                        }
                    }
                }
                self.changed.notify_all();
            }
            HelperMessage::Opened { id } => {
                if let Some(pending) = self.lock().pending.remove(&id) {
                    pending.finish(Ok(()));
                }
            }
            HelperMessage::OpenFailed {
                id,
                reason,
                may_have_run,
            } => {
                let pending = {
                    let mut state = self.lock();
                    state.sessions.remove(&id);
                    state.pending.remove(&id)
                };
                if let Some(pending) = pending {
                    let failure = if may_have_run {
                        ControlFailure::BrokeAfterStart(reason)
                    } else {
                        ControlFailure::Failed(reason)
                    };
                    pending.finish(Err(failure));
                }
            }
            HelperMessage::Output {
                id,
                connection,
                view,
                messages,
            } => self.deliver_output(link, id, connection, view, messages),
            HelperMessage::Exited {
                id,
                status,
                program_status,
            } => {
                let events = self
                    .lock()
                    .sessions
                    .get(&id)
                    .map(|session| Arc::clone(&session.events));
                if let Some(events) = events {
                    events.exited(&id, status, program_status);
                }
            }
            HelperMessage::ProgramStatus { id, status } => {
                let events = self
                    .lock()
                    .sessions
                    .get(&id)
                    .map(|session| Arc::clone(&session.events));
                if let Some(events) = events {
                    events.program_status(&id, status);
                }
            }
            HelperMessage::Resume { id, change } => {
                let events = self
                    .lock()
                    .sessions
                    .get(&id)
                    .map(|session| Arc::clone(&session.events));
                if let Some(events) = events {
                    events.resume(&id, change);
                }
            }
            HelperMessage::Closed { id, token } => {
                let (wait, events) = {
                    let mut state = self.lock();
                    if state.link != link {
                        return;
                    }
                    match take_session(&mut state.closing, &id, token) {
                        Some(ControlWait {
                            wait: Some(wait), ..
                        }) => (Some(wait), None),
                        Some(ControlWait { wait: None, .. }) => (None, state.end_session(&id)),
                        None => (None, None),
                    }
                };
                if let Some(wait) = wait {
                    wait.finish(Ok(()));
                }
                if let Some(events) = events {
                    events.thread_ended(&id);
                }
            }
            HelperMessage::Renamed { id, token, title } => {
                let waiter = {
                    let mut state = self.lock();
                    if state.link != link {
                        return;
                    }
                    take_session(&mut state.renaming, &id, token)
                };
                if let Some(wait) = waiter.and_then(|waiter| waiter.wait) {
                    wait.note_title(title);
                    wait.finish(Ok(()));
                }
            }
            HelperMessage::Fail { id } => {
                let _ = id;
            }
            HelperMessage::ThreadEnded { id } => {
                let events = {
                    let mut state = self.lock();
                    if state.link != link {
                        return;
                    }
                    state.end_session(&id)
                };
                if let Some(events) = events {
                    events.thread_ended(&id);
                }
            }
            _ => {}
        }
    }

    fn note_saturated(&self, id: String, connection: u64, view: String) {
        let key = ViewKey { connection, view };
        let message = HelperMessage::Saturated {
            id: id.clone(),
            connection: key.connection,
            view: key.view.clone(),
        };
        if self.push_control(message) {
            let mut state = self.lock();
            if let Some(session) = state.sessions.get_mut(&id) {
                session.redraw_pending.remove(&key);
            }
            return;
        }
        let mut state = self.lock();
        if let Some(session) = state.sessions.get_mut(&id) {
            session.redraw_pending.insert(key);
        }
    }

    fn flush_redraws(&self) {
        let pending: Vec<HelperMessage> = {
            let mut state = self.lock();
            let mut messages = Vec::new();
            for (id, session) in &mut state.sessions {
                for key in session.redraw_pending.drain() {
                    messages.push(HelperMessage::Saturated {
                        id: id.clone(),
                        connection: key.connection,
                        view: key.view,
                    });
                }
            }
            messages
        };
        let mut failed = Vec::new();
        for message in pending {
            if !self.push_control(message.clone()) {
                failed.push(message);
            }
        }
        if failed.is_empty() {
            return;
        }
        let mut state = self.lock();
        for message in failed {
            let HelperMessage::Saturated {
                id,
                connection,
                view,
            } = message
            else {
                continue;
            };
            if let Some(session) = state.sessions.get_mut(&id) {
                session.redraw_pending.insert(ViewKey { connection, view });
            }
        }
    }

    fn deliver_output(
        &self,
        link: u64,
        id: String,
        connection: u64,
        view: String,
        messages: Vec<serde_json::Value>,
    ) {
        let sender = {
            let state = self.lock();
            if state.link != link {
                return;
            }
            let key = ViewKey {
                connection,
                view: view.clone(),
            };
            state
                .sessions
                .get(&id)
                .and_then(|session| session.views.get(&key).cloned())
        };
        let Some(sender) = sender else {
            return;
        };
        for message in messages {
            let signal = TerminalSignal::Output {
                terminal_id: id.clone(),
                view_id: view.clone(),
                message: serde_json::to_string(&message).unwrap_or_default(),
            };
            if sender.try_send(signal).is_err() {
                self.note_saturated(id, connection, view);
                return;
            }
        }
    }
}

fn child_exited(child: &Mutex<Box<dyn HelperChild>>) -> bool {
    child
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .try_wait()
}

struct SocketClose(UnixStream);

impl Drop for SocketClose {
    fn drop(&mut self) {
        let _ = self.0.shutdown(std::net::Shutdown::Both);
    }
}

impl std::io::Read for SocketClose {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        std::io::Read::read(&mut self.0, buffer)
    }
}

impl std::io::Write for SocketClose {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        std::io::Write::write(&mut self.0, buffer)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        std::io::Write::flush(&mut self.0)
    }
}

fn split(stream: UnixStream) -> std::io::Result<(UnixStream, UnixStream)> {
    let writer = stream.try_clone()?;
    Ok((stream, writer))
}

#[cfg(test)]
mod input_queue {
    use super::{Mailbox, DATA_QUEUE};
    use crate::terminal::ipc::HelperMessage;

    fn input(bytes: &[u8]) -> HelperMessage {
        HelperMessage::Input {
            id: "t".into(),
            bytes: bytes.to_vec(),
        }
    }

    fn queued_bytes(mailbox: &Mailbox) -> Vec<Vec<u8>> {
        mailbox
            .lock()
            .data
            .iter()
            .filter_map(|message| match message {
                HelperMessage::Input { bytes, .. } => Some(bytes.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_full_data_queue_delivers_a_paste_in_order_or_rejects_it() {
        let mailbox = Mailbox::new();
        for _ in 0..DATA_QUEUE - 1 {
            assert!(mailbox.try_push(input(b"pad")));
        }
        let paste = vec![input(b"one"), input(b"two")];
        assert!(!mailbox.push_inputs(paste.clone(), false));
        let held = queued_bytes(&mailbox);
        assert_eq!(held.len(), DATA_QUEUE - 1);
        assert!(held.iter().all(|bytes| bytes == b"pad"));

        let mailbox = std::sync::Arc::new(mailbox);
        assert!(mailbox.try_push(input(b"pad")));
        let reading = std::sync::Arc::clone(&mailbox);
        let reader = std::thread::spawn(move || {
            let mut got = Vec::new();
            while got.len() < DATA_QUEUE + 2 {
                match reading.recv() {
                    Some(message) => got.push(message),
                    None => break,
                }
            }
            got
        });
        assert!(mailbox.push_inputs(paste, true));
        let got = reader.join().unwrap();
        let bytes = got
            .iter()
            .filter_map(|message| match message {
                HelperMessage::Input { bytes, .. } => Some(bytes.clone()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert!(bytes
            .windows(2)
            .any(|pair| pair == [b"one".to_vec(), b"two".to_vec()]));
        assert!(!bytes
            .windows(2)
            .any(|pair| pair == [b"two".to_vec(), b"one".to_vec()]));
        mailbox.close();
        assert!(!mailbox.push_inputs(vec![input(b"one"), input(b"two")], true));
    }

    fn attach() -> HelperMessage {
        HelperMessage::Attach {
            id: "t".into(),
            connection: 1,
            view: "a".into(),
        }
    }

    fn resize() -> HelperMessage {
        HelperMessage::Resize {
            id: "t".into(),
            cols: 120,
            rows: 40,
        }
    }

    #[test]
    fn a_full_data_queue_delivers_attach_and_resize_or_rejects_them() {
        let mailbox = Mailbox::new();
        for _ in 0..DATA_QUEUE {
            assert!(mailbox.try_push(input(b"pad")));
        }
        assert!(!mailbox.push_inputs(vec![attach(), resize()], false));
        assert_eq!(queued_bytes(&mailbox).len(), DATA_QUEUE);
        assert!(mailbox
            .lock()
            .data
            .iter()
            .all(|message| matches!(message, HelperMessage::Input { .. })));

        let mailbox = std::sync::Arc::new(mailbox);
        let reading = std::sync::Arc::clone(&mailbox);
        let reader = std::thread::spawn(move || {
            let mut got = Vec::new();
            while got.len() < DATA_QUEUE + 2 {
                match reading.recv() {
                    Some(message) => got.push(message),
                    None => break,
                }
            }
            got
        });
        assert!(mailbox.push_inputs(vec![attach(), resize()], true));
        let got = reader.join().unwrap();
        let kinds = got
            .iter()
            .map(|message| match message {
                HelperMessage::Input { .. } => "input",
                HelperMessage::Attach { .. } => "attach",
                HelperMessage::Resize { .. } => "resize",
                _ => "other",
            })
            .collect::<Vec<_>>();
        assert!(kinds.windows(2).any(|pair| pair == ["attach", "resize"]));
        let attach_at = kinds.iter().position(|kind| *kind == "attach").unwrap();
        assert!(kinds[..attach_at].iter().all(|kind| *kind == "input"));
        mailbox.close();
        assert!(!mailbox.push_inputs(vec![attach(), resize()], true));
    }
}

#[cfg(test)]
mod delivery {
    use super::{
        EngineCommand, EngineEvents, HelperMessage, LiveSession, Mailbox, Phase, RemoteTerminal,
        RunningTerminal, SupervisedEngine, Supervisor, SystemHelper, TerminalEngine, TerminalError,
        TerminalSignal, ViewKey, DATA_QUEUE,
    };
    use crate::terminal::ProgramStatus;
    use nessa_timer::clock;
    use std::collections::{HashMap, HashSet};
    use std::path::PathBuf;
    use std::sync::atomic::AtomicU32;
    use std::sync::{Arc, Condvar, Mutex};
    use std::time::Duration;

    struct Idle;

    struct RelockingEvents(Arc<Supervisor>);

    impl EngineEvents for RelockingEvents {
        fn exited(&self, _: &str, _: Option<i32>, _: Option<ProgramStatus>) {}
        fn thread_ended(&self, _: &str) {}
        fn program_status(&self, _: &str, _: Option<ProgramStatus>) {}
        fn resume(&self, _: &str, _: crate::terminal::ResumeChange) {
            let _held = self.0.lock();
        }
    }

    impl EngineEvents for Idle {
        fn exited(&self, _: &str, _: Option<i32>, _: Option<ProgramStatus>) {}
        fn thread_ended(&self, _: &str) {}
        fn program_status(&self, _: &str, _: Option<ProgramStatus>) {}
    }

    fn ready_session() -> (Arc<SupervisedEngine>, Arc<Mailbox>) {
        let engine = SupervisedEngine::start_supervisor(
            PathBuf::from("/tmp/nessa-terminal-delivery"),
            PathBuf::from("/tmp/nessa-terminal-helper"),
            Arc::new(SystemHelper),
            false,
            Arc::new(AtomicU32::new(0)),
        );
        let mailbox = Arc::new(Mailbox::new());
        {
            let mut state = engine.supervisor.lock();
            state.phase = Phase::Ready;
            state.writer = Some(Arc::clone(&mailbox));
            state.sessions.insert(
                "t".into(),
                LiveSession {
                    events: Arc::new(Idle),
                    views: HashMap::new(),
                    redraw_pending: HashSet::new(),
                },
            );
        }
        (engine, mailbox)
    }

    #[test]
    fn a_retried_close_uses_one_token_and_confirms_only_on_its_link() {
        let (engine, mailbox) = ready_session();
        engine.retry_close("t");
        engine.retry_close("t");
        let HelperMessage::Close { id, token } = mailbox.recv().unwrap() else {
            panic!("expected close");
        };
        let outstanding = engine.supervisor.lock().closing.get(&id).map(Vec::len);
        assert_eq!(outstanding, Some(1));
        engine.supervisor.on_message(
            1,
            HelperMessage::Closed {
                id: id.clone(),
                token,
            },
        );
        assert!(engine.supervisor.lock().sessions.contains_key(&id));
        engine.supervisor.on_message(
            0,
            HelperMessage::Closed {
                id: id.clone(),
                token,
            },
        );
        assert!(!engine.supervisor.lock().sessions.contains_key(&id));
        assert!(!engine.supervisor.lock().closing.contains_key(&id));
    }

    #[test]
    fn a_retry_left_on_the_old_link_does_not_block_the_replacement() {
        let (engine, previous) = ready_session();
        engine.retry_close("t");
        let HelperMessage::Close { token: old, .. } = previous.recv().unwrap() else {
            panic!("expected close");
        };
        let replacement = Arc::new(Mailbox::new());
        {
            let mut state = engine.supervisor.lock();
            state.replace_link();
            state.writer = Some(replacement.clone());
        }
        engine.retry_close("t");
        let new = engine.supervisor.lock().closing.get("t").unwrap()[0].token;
        assert_ne!(old, new);
        engine.supervisor.on_message(
            0,
            HelperMessage::Closed {
                id: "t".into(),
                token: old,
            },
        );
        assert!(engine.supervisor.lock().sessions.contains_key("t"));
        engine.supervisor.on_message(
            1,
            HelperMessage::Closed {
                id: "t".into(),
                token: new,
            },
        );
        assert!(!engine.supervisor.lock().sessions.contains_key("t"));
    }

    #[test]
    fn a_detach_with_no_writer_drops_the_view() {
        let (engine, _mailbox) = ready_session();
        let key = ViewKey {
            connection: 7,
            view: "pane".into(),
        };
        let (out, _incoming) = crate::terminal::view_queue(1);
        {
            let mut state = engine.supervisor.lock();
            state.writer = None;
            state
                .sessions
                .get_mut("t")
                .unwrap()
                .views
                .insert(key.clone(), out);
            state
                .sessions
                .get_mut("t")
                .unwrap()
                .redraw_pending
                .insert(key.clone());
        }
        let remote = RemoteTerminal {
            id: "t".into(),
            supervisor: Arc::clone(&engine.supervisor),
        };
        let error = remote.send(EngineCommand::Detach { key: key.clone() });
        assert!(matches!(error, Err(TerminalError::Unavailable)));
        let state = engine.supervisor.lock();
        let session = state.sessions.get("t").unwrap();
        assert!(!session.views.contains_key(&key));
        assert!(!session.redraw_pending.contains(&key));
    }

    #[test]
    fn a_frame_is_applied_on_the_link_it_arrived_on() {
        let (engine, _mailbox) = ready_session();
        {
            let mut state = engine.supervisor.lock();
            state.link = 1;
        }
        {
            let mut state = engine.supervisor.lock();
            state.link = 2;
        }
        engine.apply_frame(1, HelperMessage::ThreadEnded { id: "t".into() });
        assert!(engine.supervisor.lock().sessions.contains_key("t"));
        engine.apply_frame(2, HelperMessage::ThreadEnded { id: "t".into() });
        assert!(!engine.supervisor.lock().sessions.contains_key("t"));
    }

    #[test]
    fn a_link_opened_after_shutdown_looked_is_closed_when_the_steward_ends() {
        struct IdleChild;
        impl crate::terminal::HelperChild for IdleChild {
            fn id(&self) -> u32 {
                7
            }
            fn try_wait(&mut self) -> bool {
                false
            }
            fn kill(&mut self) {}
            fn wait(&mut self) {}
        }
        struct GatedSpawner {
            entered: std::sync::mpsc::SyncSender<()>,
            gate: Arc<(Mutex<bool>, Condvar)>,
        }
        impl crate::terminal::HelperSpawner for GatedSpawner {
            fn spawn(
                &self,
                _spec: &crate::terminal::HelperSpawn,
            ) -> std::io::Result<Box<dyn crate::terminal::HelperChild>> {
                let _ = self.entered.send(());
                let (lock, wake) = &*self.gate;
                let mut open = lock.lock().unwrap();
                while !*open {
                    open = wake.wait(open).unwrap();
                }
                Ok(Box::new(IdleChild))
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("helper.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let (entered, launching) = std::sync::mpsc::sync_channel(1);
        let engine = SupervisedEngine::start_supervisor(
            path,
            PathBuf::from("/tmp/nessa-terminal-helper"),
            Arc::new(GatedSpawner {
                entered,
                gate: Arc::clone(&gate),
            }),
            true,
            Arc::new(AtomicU32::new(0)),
        );
        engine.ensure_started();
        launching.recv_timeout(Duration::from_secs(5)).unwrap();
        let supervisor = Arc::clone(&engine.supervisor);
        let leaving = std::thread::spawn(move || drop(engine));
        let deadline = clock::os::now() + Duration::from_secs(5);
        while supervisor.lock().phase != Phase::Stopping && clock::os::now() < deadline {
            clock::os::sleep(Duration::from_millis(5));
        }
        assert_eq!(supervisor.lock().phase, Phase::Stopping);
        *gate.0.lock().unwrap() = true;
        gate.1.notify_all();

        let (mut stream, _) = listener.accept().unwrap();
        if stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .is_err()
        {
            stream.set_nonblocking(true).unwrap();
        }
        let mut rest = Vec::new();
        let read = std::io::Read::read_to_end(&mut stream, &mut rest);
        assert!(
            read.is_ok(),
            "the link stayed open after the steward ended: {read:?}"
        );
        leaving.join().unwrap();
        assert_eq!(supervisor.lock().phase, Phase::Stopped);
    }

    #[test]
    fn a_replacement_socket_ignores_the_previous_socket() {
        struct IdleChild;
        impl crate::terminal::HelperChild for IdleChild {
            fn id(&self) -> u32 {
                7
            }
            fn try_wait(&mut self) -> bool {
                false
            }
            fn kill(&mut self) {}
            fn wait(&mut self) {}
        }

        let path = std::env::temp_dir().join(format!("nessa-link-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        listener.set_nonblocking(true).unwrap();
        let release = Arc::new((Mutex::new(false), Condvar::new()));
        let waiting = Arc::clone(&release);
        let accepted = std::thread::spawn(move || {
            let stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break Some(stream),
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        if *waiting.0.lock().unwrap() {
                            break None;
                        }
                        clock::os::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("accept failed: {error}"),
                }
            };
            let Some(stream) = stream else {
                return;
            };
            let (lock, wake) = &*waiting;
            let mut go = lock.lock().unwrap();
            while !*go {
                go = wake.wait(go).unwrap();
            }
            drop(stream);
        });
        struct StopListening(Arc<(Mutex<bool>, Condvar)>);
        impl Drop for StopListening {
            fn drop(&mut self) {
                *self.0 .0.lock().unwrap() = true;
                self.0 .1.notify_all();
            }
        }
        let _stop = StopListening(Arc::clone(&release));

        let engine = SupervisedEngine::start_supervisor(
            path.clone(),
            PathBuf::from("/tmp/nessa-terminal-helper"),
            Arc::new(SystemHelper),
            true,
            Arc::new(AtomicU32::new(0)),
        );
        let (out, mut incoming) = crate::terminal::view_queue(1);
        let key = ViewKey {
            connection: 7,
            view: "pane".into(),
        };
        {
            let mut state = engine.supervisor.lock();
            state.generation = 1;
            state.link = 1;
            state.link_dead = true;
            state.phase = Phase::Ready;
            state.sessions.insert(
                "t".into(),
                LiveSession {
                    events: Arc::new(Idle),
                    views: HashMap::from([(key, out)]),
                    redraw_pending: HashSet::new(),
                },
            );
        }
        let child: Arc<Mutex<Box<dyn crate::terminal::HelperChild>>> =
            Arc::new(Mutex::new(Box::new(IdleChild)));
        engine.supervisor.reconnect(child).unwrap();
        engine.supervisor.mark_dead(1);
        {
            let state = engine.supervisor.lock();
            assert!(!state.link_dead);
            assert_eq!(state.link, 2);
        }
        engine
            .supervisor
            .on_message(1, HelperMessage::ThreadEnded { id: "t".into() });
        assert!(engine.supervisor.lock().sessions.contains_key("t"));
        assert!(!engine.supervisor.accept_frame(
            1,
            &crate::terminal::ipc::Envelope {
                generation: 4,
                message: HelperMessage::Ready,
            },
        ));
        engine.supervisor.deliver_output(
            1,
            "t".into(),
            7,
            "pane".into(),
            vec![serde_json::json!({"seq": 1})],
        );
        assert!(incoming.try_recv().is_none());
        engine.supervisor.deliver_output(
            2,
            "t".into(),
            7,
            "pane".into(),
            vec![serde_json::json!({"seq": 2})],
        );
        match incoming.try_recv() {
            Some(TerminalSignal::Output { message, .. }) => assert!(message.contains('2')),
            other => panic!("replacement socket did not deliver: {other:?}"),
        }
        let _ = std::fs::remove_file(&path);
        {
            let (lock, wake) = &*release;
            *lock.lock().unwrap() = true;
            wake.notify_all();
        }
        accepted.join().unwrap();
        let writer = engine.supervisor.lock().writer.take();
        if let Some(writer) = writer {
            writer.close();
        }
    }

    fn pad() -> HelperMessage {
        HelperMessage::Input {
            id: "t".into(),
            bytes: b"pad".to_vec(),
        }
    }

    #[test]
    fn an_attach_whose_initial_output_arrives_before_the_caller_continues_still_reaches_the_view() {
        let (engine, mailbox) = ready_session();
        for _ in 0..DATA_QUEUE {
            assert!(mailbox.try_push(pad()));
        }
        let (out, mut incoming) = crate::terminal::view_queue(4);
        let key = ViewKey {
            connection: 7,
            view: "pane".into(),
        };
        let watching = Arc::clone(&engine.supervisor);
        let freeing = Arc::clone(&mailbox);
        let waiter = std::thread::spawn(move || {
            let deadline = clock::os::now() + Duration::from_secs(2);
            loop {
                let registered = watching.lock().sessions.get("t").is_some_and(|session| {
                    session.views.contains_key(&ViewKey {
                        connection: 7,
                        view: "pane".into(),
                    })
                });
                if registered {
                    break;
                }
                assert!(
                    clock::os::now() < deadline,
                    "destination was not registered"
                );
                std::thread::yield_now();
            }
            watching.deliver_output(
                0,
                "t".into(),
                7,
                "pane".into(),
                vec![serde_json::json!({"seq": 1})],
            );
            assert!(freeing.recv().is_some());
        });
        let remote = RemoteTerminal {
            id: "t".into(),
            supervisor: Arc::clone(&engine.supervisor),
        };
        remote
            .send(EngineCommand::Attach {
                key: key.clone(),
                out,
            })
            .unwrap();
        waiter.join().unwrap();
        match incoming.try_recv() {
            Some(TerminalSignal::Output {
                view_id, message, ..
            }) => {
                assert_eq!(view_id, "pane");
                assert!(message.contains("seq"));
            }
            other => panic!("initial frame was dropped: {other:?}"),
        }
        assert!(engine
            .supervisor
            .lock()
            .sessions
            .get("t")
            .unwrap()
            .views
            .contains_key(&key));
    }

    #[test]
    fn a_rejected_attach_enqueue_does_not_leave_that_view_registered() {
        let (engine, mailbox) = ready_session();
        mailbox.close();
        let (out, _incoming) = crate::terminal::view_queue(1);
        let key = ViewKey {
            connection: 7,
            view: "pane".into(),
        };
        let remote = RemoteTerminal {
            id: "t".into(),
            supervisor: Arc::clone(&engine.supervisor),
        };
        assert!(matches!(
            remote.send(EngineCommand::Attach {
                key: key.clone(),
                out
            }),
            Err(TerminalError::Unavailable)
        ));
        assert!(!engine
            .supervisor
            .lock()
            .sessions
            .get("t")
            .unwrap()
            .views
            .contains_key(&key));
    }

    #[test]
    fn a_window_with_no_room_still_hears_that_the_helper_ended() {
        let (engine, _mailbox) = ready_session();
        let (out, mut incoming) = crate::terminal::view_queue(1);
        out.try_send(TerminalSignal::Listed).unwrap();
        let sessions = {
            let mut state = engine.supervisor.lock();
            let key = ViewKey {
                connection: 7,
                view: "pane".into(),
            };
            state.sessions.get_mut("t").unwrap().views.insert(key, out);
            std::mem::take(&mut state.sessions)
        };
        engine
            .supervisor
            .finish_sessions(sessions, std::collections::HashMap::new());
        assert_eq!(incoming.try_recv(), Some(TerminalSignal::Listed));
        for message in crate::terminal::ended_messages() {
            assert_eq!(
                incoming.try_recv(),
                Some(TerminalSignal::Output {
                    terminal_id: "t".into(),
                    view_id: "pane".into(),
                    message,
                })
            );
        }
        assert_eq!(incoming.try_recv(), None);
    }

    #[test]
    fn a_saturated_redraw_is_not_lost_when_the_data_queue_is_full() {
        let (engine, mailbox) = ready_session();
        let (out, _incoming) = crate::terminal::view_queue(1);
        assert!(out.try_send(TerminalSignal::Listed).is_ok());
        let key = ViewKey {
            connection: 7,
            view: "pane".into(),
        };
        engine
            .supervisor
            .lock()
            .sessions
            .get_mut("t")
            .unwrap()
            .views
            .insert(key, out);
        for _ in 0..DATA_QUEUE {
            assert!(mailbox.try_push(pad()));
        }
        engine.supervisor.deliver_output(
            0,
            "t".into(),
            7,
            "pane".into(),
            vec![serde_json::json!({"seq": 2})],
        );
        assert!(mailbox.lock().control.iter().any(|message| matches!(
            message,
            HelperMessage::Saturated { view, .. } if view == "pane"
        )));
        assert!(mailbox
            .lock()
            .data
            .iter()
            .all(|message| matches!(message, HelperMessage::Input { .. })));
        assert!(engine
            .supervisor
            .lock()
            .sessions
            .get("t")
            .unwrap()
            .redraw_pending
            .is_empty());
    }

    fn hold_steward(engine: &SupervisedEngine) {
        let supervisor = Arc::clone(&engine.supervisor);
        let thread = std::thread::Builder::new()
            .name("terminal-helper-test".into())
            .spawn(move || {
                let mut state = supervisor.lock();
                while !matches!(state.phase, Phase::Stopping | Phase::Stopped) {
                    state = supervisor
                        .changed
                        .wait(state)
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                }
                state.phase = Phase::Stopped;
                supervisor.changed.notify_all();
            })
            .unwrap();
        *engine
            .steward
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(thread);
    }

    fn cached_session() -> super::InventorySession {
        super::InventorySession {
            id: "t".into(),
            spec: super::StartSpec {
                folder: PathBuf::from("/tmp"),
                shell: PathBuf::from("/bin/sh"),
                kind: crate::terminal::TerminalKind::Shell,
                size: crate::terminal::GridSize { cols: 80, rows: 24 },
                resume_token: None,
                resume: None,
                identity: None,
            },
            life: super::ipc::SessionLife::Running,
            program_status: None,
        }
    }

    #[test]
    fn bind_does_not_register_a_session_a_completed_inventory_dropped() {
        let engine = SupervisedEngine::start_supervisor(
            PathBuf::from("/tmp/nessa-terminal-delivery"),
            PathBuf::from("/tmp/nessa-terminal-helper"),
            Arc::new(SystemHelper),
            false,
            Arc::new(AtomicU32::new(0)),
        );
        hold_steward(&engine);
        {
            let mut state = engine.supervisor.lock();
            state.phase = Phase::Ready;
            state.inventory_complete = true;
            state.inventory = vec![cached_session()];
            state.omitted = vec!["t".into()];
        }
        assert!(engine.bind("t", Arc::new(Idle)).is_ok());
        engine
            .supervisor
            .on_message(0, HelperMessage::ThreadEnded { id: "t".into() });
        let state = engine.supervisor.lock();
        assert!(state.inventory.is_empty());
        assert!(state.omitted.is_empty());
        assert!(!state.sessions.contains_key("t"));
        drop(state);
        assert!(matches!(
            engine.bind("t", Arc::new(Idle)),
            Err(TerminalError::NotFound)
        ));
        assert!(!engine.supervisor.lock().sessions.contains_key("t"));
        assert!(engine
            .inventory()
            .is_some_and(|sessions| sessions.is_empty()));
    }

    #[test]
    fn a_rename_acknowledgement_completes_only_the_request_it_names() {
        let (engine, mailbox) = ready_session();
        let first = Arc::clone(&engine);
        let first_call = std::thread::spawn(move || first.rename_session("t", "logs"));
        let HelperMessage::Rename {
            token: first_token,
            title,
            ..
        } = mailbox.recv().expect("first rename")
        else {
            panic!("first rename was not queued");
        };
        assert_eq!(title, "logs");
        let second = Arc::clone(&engine);
        let second_call = std::thread::spawn(move || second.rename_session("t", "build"));
        let HelperMessage::Rename {
            token: second_token,
            title,
            ..
        } = mailbox.recv().expect("second rename")
        else {
            panic!("second rename was not queued");
        };
        assert_eq!(title, "build");
        assert_ne!(first_token, second_token);
        engine.supervisor.on_message(
            0,
            HelperMessage::Renamed {
                id: "t".into(),
                token: first_token,
                title: "logs".into(),
            },
        );
        let recorded = first_call.join().unwrap().unwrap().unwrap();
        assert_eq!(recorded.token, first_token);
        assert_eq!(recorded.title, "logs");
        let waiting = engine
            .supervisor
            .lock()
            .renaming
            .get("t")
            .map(|pending| pending.iter().map(|held| held.token).collect::<Vec<_>>())
            .unwrap_or_default();
        assert_eq!(waiting, vec![second_token]);
        engine.supervisor.on_message(
            0,
            HelperMessage::Renamed {
                id: "t".into(),
                token: 0,
                title: "other".into(),
            },
        );
        assert_eq!(
            engine
                .supervisor
                .lock()
                .renaming
                .get("t")
                .map(|pending| pending.len()),
            Some(1)
        );
        engine.supervisor.on_message(
            0,
            HelperMessage::Renamed {
                id: "t".into(),
                token: second_token,
                title: "build".into(),
            },
        );
        let recorded = second_call.join().unwrap().unwrap().unwrap();
        assert_eq!(recorded.token, second_token);
        assert_eq!(recorded.title, "build");
        assert!(first_token < second_token);
        assert!(engine.supervisor.lock().renaming.is_empty());
    }

    #[test]
    fn a_second_rename_does_not_take_a_token_before_the_first_is_queued() {
        let (engine, mailbox) = ready_session();
        let entered = Arc::new(super::Gate {
            flag: Mutex::new(false),
            wake: Condvar::new(),
        });
        let release = Arc::new(super::Gate {
            flag: Mutex::new(false),
            wake: Condvar::new(),
        });
        let second_gate = Arc::new(super::Gate {
            flag: Mutex::new(false),
            wake: Condvar::new(),
        });
        {
            let supervisor = &engine.supervisor;
            *supervisor.enqueue_hold.lock().unwrap() = Some(super::EnqueueHold {
                entered: Arc::clone(&entered),
                release: Arc::clone(&release),
            });
            *supervisor.second_gate.lock().unwrap() = Some(Arc::clone(&second_gate));
        }
        let first = Arc::clone(&engine);
        let first_call = std::thread::spawn(move || first.rename_session("t", "logs"));
        {
            let mut seen = entered.flag.lock().unwrap();
            let deadline = clock::os::now() + Duration::from_secs(2);
            while !*seen {
                let now = clock::os::now();
                assert!(now < deadline, "first rename did not reach the enqueue");
                let (guard, timeout) = entered
                    .wake
                    .wait_timeout(seen, deadline - now)
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                seen = guard;
                if timeout.timed_out() && !*seen {
                    panic!("first rename did not reach the enqueue");
                }
            }
        }
        let second = Arc::clone(&engine);
        let second_call = std::thread::spawn(move || second.rename_session("t", "build"));
        let deadline = clock::os::now() + Duration::from_secs(2);
        while engine
            .supervisor
            .entrants
            .load(std::sync::atomic::Ordering::Relaxed)
            < 2
        {
            assert!(clock::os::now() < deadline, "second rename did not enter");
            std::thread::yield_now();
        }
        assert_eq!(
            engine
                .supervisor
                .next_control
                .load(std::sync::atomic::Ordering::Relaxed),
            2
        );
        assert!(mailbox.lock().control.is_empty());
        {
            *second_gate.flag.lock().unwrap() = true;
            second_gate.wake.notify_all();
        }
        let deadline = clock::os::now() + Duration::from_secs(2);
        while engine
            .supervisor
            .reached_lock
            .load(std::sync::atomic::Ordering::Relaxed)
            < 2
        {
            assert!(
                clock::os::now() < deadline,
                "second rename did not reach the lock"
            );
            std::thread::yield_now();
        }
        assert_eq!(
            engine
                .supervisor
                .next_control
                .load(std::sync::atomic::Ordering::Relaxed),
            2
        );
        {
            *release.flag.lock().unwrap() = true;
            release.wake.notify_all();
        }
        let HelperMessage::Rename {
            token: first_token,
            title,
            ..
        } = mailbox.recv().expect("first rename")
        else {
            panic!("first rename was not queued");
        };
        assert_eq!(title, "logs");
        let HelperMessage::Rename {
            token: second_token,
            title,
            ..
        } = mailbox.recv().expect("second rename")
        else {
            panic!("second rename was not queued");
        };
        assert_eq!(title, "build");
        assert!(first_token < second_token);
        engine.supervisor.on_message(
            0,
            HelperMessage::Renamed {
                id: "t".into(),
                token: first_token,
                title: "logs".into(),
            },
        );
        engine.supervisor.on_message(
            0,
            HelperMessage::Renamed {
                id: "t".into(),
                token: second_token,
                title: "build".into(),
            },
        );
        assert!(first_call.join().unwrap().is_ok());
        assert!(second_call.join().unwrap().is_ok());
    }

    #[test]
    fn a_close_acknowledgement_completes_only_the_request_it_names() {
        let (engine, mailbox) = ready_session();
        let first = Arc::clone(&engine);
        let first_call = std::thread::spawn(move || first.close_session("t"));
        let HelperMessage::Close {
            token: first_token, ..
        } = mailbox.recv().expect("first close")
        else {
            panic!("first close was not queued");
        };
        let second = Arc::clone(&engine);
        let second_call = std::thread::spawn(move || second.close_session("t"));
        let HelperMessage::Close {
            token: second_token,
            ..
        } = mailbox.recv().expect("second close")
        else {
            panic!("second close was not queued");
        };
        assert_ne!(first_token, second_token);
        engine.supervisor.on_message(
            0,
            HelperMessage::Closed {
                id: "t".into(),
                token: first_token,
            },
        );
        assert!(matches!(
            first_call.join().unwrap().unwrap(),
            crate::terminal::SessionClose::Confirmed
        ));
        assert_eq!(
            engine
                .supervisor
                .lock()
                .closing
                .get("t")
                .map(|pending| pending.len()),
            Some(1)
        );
        engine.supervisor.on_message(
            0,
            HelperMessage::Closed {
                id: "t".into(),
                token: second_token,
            },
        );
        assert!(matches!(
            second_call.join().unwrap().unwrap(),
            crate::terminal::SessionClose::Confirmed
        ));
        assert!(engine.supervisor.lock().closing.is_empty());
    }

    #[test]
    fn an_exit_after_inventory_is_applied_in_order() {
        let (engine, _mailbox) = ready_session();
        let order = Arc::new(Mutex::new(Vec::new()));
        let recorded = Arc::clone(&order);
        engine.on_frames(Arc::new(move |_epoch, message| {
            let name = match &message {
                HelperMessage::Inventory { .. } => "inventory",
                HelperMessage::Exited { .. } => "exited",
                _ => "other",
            };
            recorded.lock().unwrap().push(name);
        }));
        let link = engine.supervisor.lock().link;
        engine.supervisor.deliver(
            link,
            HelperMessage::Inventory {
                sessions: Vec::new(),
                omitted: Vec::new(),
                page: 0,
                done: true,
            },
        );
        engine.supervisor.deliver(
            link,
            HelperMessage::Exited {
                id: "missing".into(),
                status: Some(0),
                program_status: None,
            },
        );
        assert_eq!(order.lock().unwrap().as_slice(), ["inventory", "exited"]);
    }

    #[test]
    fn a_resume_report_does_not_hold_the_supervisor_lock() {
        let (engine, _mailbox) = ready_session();
        engine
            .supervisor
            .lock()
            .sessions
            .get_mut("t")
            .unwrap()
            .events = Arc::new(RelockingEvents(Arc::clone(&engine.supervisor)));
        let reporting = Arc::clone(&engine);
        let call = std::thread::spawn(move || {
            reporting.supervisor.on_message(
                0,
                HelperMessage::Resume {
                    id: "t".into(),
                    change: crate::terminal::ResumeChange::Forget,
                },
            );
        });
        let deadline = clock::os::now() + Duration::from_secs(2);
        while !call.is_finished() {
            assert!(
                clock::os::now() < deadline,
                "resume report held the supervisor lock"
            );
            std::thread::yield_now();
        }
        call.join().unwrap();
    }

    #[test]
    fn a_start_that_was_asked_says_nothing_happened_only_when_the_helper_does() {
        for (failure, error) in [
            (
                super::ControlFailure::Failed("no such shell".into()),
                TerminalError::Spawn("no such shell".into()),
            ),
            (
                super::ControlFailure::TimedOut,
                TerminalError::StartUnsure("no answer in time".into()),
            ),
            (
                super::ControlFailure::BrokeAfterStart("no screen".into()),
                TerminalError::StartUnsure("no screen".into()),
            ),
            (super::ControlFailure::Stopped, TerminalError::Unknown),
        ] {
            assert_eq!(super::start_error(failure), error);
        }
    }

    #[test]
    fn a_control_acknowledgement_that_does_not_arrive_is_unknown() {
        let pending = super::OpenWait::new();
        let failure = pending
            .wait(Duration::from_millis(20))
            .expect_err("the acknowledgement does not arrive");
        assert!(matches!(failure, super::ControlFailure::TimedOut));
        assert_eq!(super::control_error(failure), TerminalError::Unknown);
        assert_eq!(
            super::control_error(super::ControlFailure::Failed("rejected".into())),
            TerminalError::Refused
        );
    }
}
