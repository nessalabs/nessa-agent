use super::helper_process::{HelperChild, HelperSpawn, HelperSpawner, SystemHelper};
use super::ipc::{self, HelperMessage};
use super::{
    EngineCommand, EngineEvents, RunningTerminal, StartSpec, TerminalEngine, TerminalError,
    TerminalSignal, ViewKey,
};
use crate::timer::clock;
use std::collections::{HashMap, VecDeque};
use std::io::BufReader;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;
use tokio::sync::mpsc;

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
    views: HashMap<ViewKey, mpsc::Sender<TerminalSignal>>,
}

struct OpenWait {
    result: Mutex<Option<Result<(), String>>>,
    done: Condvar,
}

impl OpenWait {
    fn wait(&self, limit: Duration) -> Result<(), String> {
        let deadline = clock::os::now() + limit;
        let mut result = self
            .result
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        while result.is_none() {
            let now = clock::os::now();
            if now >= deadline {
                return Err("terminal helper did not open the session".into());
            }
            let (guard, timeout) = self
                .done
                .wait_timeout(result, deadline - now)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            result = guard;
            if timeout.timed_out() && result.is_none() {
                return Err("terminal helper did not open the session".into());
            }
        }
        result
            .clone()
            .unwrap_or(Err("terminal helper did not open the session".into()))
    }

    fn finish(&self, value: Result<(), String>) {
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

    fn try_push(&self, message: HelperMessage) -> bool {
        let mut queues = self.lock();
        if queues.closed || queues.data.len() >= DATA_QUEUE {
            return false;
        }
        queues.data.push_back(message);
        self.wake.notify_one();
        true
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
    reached_ready: bool,
    link_dead: bool,
    writer: Option<Arc<Mailbox>>,
    child: Option<Arc<Mutex<Box<dyn HelperChild>>>>,
    sessions: HashMap<String, LiveSession>,
    pending: HashMap<String, Arc<OpenWait>>,
}

struct Supervisor {
    spawner: Arc<dyn HelperSpawner>,
    program: PathBuf,
    socket: PathBuf,
    state: Mutex<State>,
    changed: Condvar,
}

pub struct SupervisedEngine {
    supervisor: Arc<Supervisor>,
    steward: Mutex<Option<JoinHandle<()>>>,
}

impl SupervisedEngine {
    pub fn spawn(socket: PathBuf, program: PathBuf) -> Arc<Self> {
        Self::spawn_with(socket, program, Arc::new(SystemHelper))
    }

    pub fn spawn_with(
        socket: PathBuf,
        program: PathBuf,
        spawner: Arc<dyn HelperSpawner>,
    ) -> Arc<Self> {
        let supervisor = Arc::new(Supervisor {
            spawner,
            program,
            socket,
            state: Mutex::new(State {
                phase: Phase::Starting,
                generation: 0,
                reached_ready: false,
                link_dead: false,
                writer: None,
                child: None,
                sessions: HashMap::new(),
                pending: HashMap::new(),
            }),
            changed: Condvar::new(),
        });
        let steward = {
            let supervisor = Arc::clone(&supervisor);
            std::thread::Builder::new()
                .name("terminal-helper".into())
                .spawn(move || supervisor.steward())
                .ok()
        };
        Arc::new(Self {
            supervisor,
            steward: Mutex::new(steward),
        })
    }

    pub fn helper_process_id(&self) -> Option<u32> {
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
        self.supervisor.shutdown();
        if let Some(steward) = self
            .steward
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
        {
            let _ = steward.join();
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
        if !self.supervisor.wait_ready(OPEN_WAIT) {
            return Err(TerminalError::Unavailable);
        }
        let pending = Arc::new(OpenWait {
            result: Mutex::new(None),
            done: Condvar::new(),
        });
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
                },
            );
            state.pending.insert(id.to_owned(), Arc::clone(&pending));
            writer.push_control(HelperMessage::Open {
                id: id.to_owned(),
                spec: spec.clone(),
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
            Err(reason) => {
                {
                    let mut state = self.supervisor.lock();
                    state.sessions.remove(id);
                    state.pending.remove(id);
                }
                if reason.contains("did not open") {
                    self.supervisor
                        .push_control(HelperMessage::Close { id: id.to_owned() });
                }
                Err(TerminalError::Spawn(reason))
            }
        }
    }
}

struct RemoteTerminal {
    id: String,
    supervisor: Arc<Supervisor>,
}

impl RunningTerminal for RemoteTerminal {
    fn send(&self, command: EngineCommand) {
        let message = {
            let mut state = self.supervisor.lock();
            let Some(session) = state.sessions.get_mut(&self.id) else {
                return;
            };
            match command {
                EngineCommand::Attach { key, out } => {
                    let message = HelperMessage::Attach {
                        id: self.id.clone(),
                        connection: key.connection,
                        view: key.view.clone(),
                    };
                    session.views.insert(key, out);
                    message
                }
                EngineCommand::Detach { key } => {
                    session.views.remove(&key);
                    HelperMessage::Detach {
                        id: self.id.clone(),
                        connection: key.connection,
                        view: key.view,
                    }
                }
                EngineCommand::Input(bytes) => HelperMessage::Input {
                    id: self.id.clone(),
                    bytes,
                },
                EngineCommand::Resize(size) => HelperMessage::Resize {
                    id: self.id.clone(),
                    cols: size.cols,
                    rows: size.rows,
                },
                EngineCommand::History { key, start, count } => HelperMessage::History {
                    id: self.id.clone(),
                    connection: key.connection,
                    view: key.view,
                    start,
                    count,
                },
                EngineCommand::Close => HelperMessage::Close {
                    id: self.id.clone(),
                },
            }
        };
        if matches!(message, HelperMessage::Close { .. }) {
            self.supervisor.push_control(message);
        } else {
            let _ = self.supervisor.try_send(message);
        }
    }
}

impl Supervisor {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn steward(self: Arc<Self>) {
        loop {
            if self.lock().phase == Phase::Stopping || self.lock().phase == Phase::Stopped {
                break;
            }
            let generation = {
                let mut state = self.lock();
                state.generation = state.generation.wrapping_add(1);
                state.phase = Phase::Starting;
                state.reached_ready = false;
                state.link_dead = false;
                state.writer = None;
                state.generation
            };
            self.changed.notify_all();
            match self.launch(generation) {
                Ok(child) => self.run_generation(generation, child),
                Err(_) => {
                    self.kill_child();
                    let mut state = self.lock();
                    if state.generation == generation {
                        state.phase = Phase::Crashed;
                        state.child = None;
                    }
                }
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
            self.changed.notify_all();
            if self.lock().phase == Phase::Stopping {
                break;
            }
            {
                let mut state = self.lock();
                state.phase = Phase::Restarting;
            }
            if early {
                clock::os::sleep(EARLY_BACKOFF);
            }
        }
        let mut state = self.lock();
        state.phase = Phase::Stopped;
        state.writer = None;
        state.child = None;
        self.changed.notify_all();
    }

    fn launch(
        self: &Arc<Self>,
        generation: u64,
    ) -> std::io::Result<Arc<Mutex<Box<dyn HelperChild>>>> {
        let _ = std::fs::remove_file(&self.socket);
        let child = self.spawner.spawn(&HelperSpawn {
            program: self.program.clone(),
            socket: self.socket.clone(),
            parent: std::process::id(),
            generation,
        })?;
        let child = Arc::new(Mutex::new(child));
        self.lock().child = Some(Arc::clone(&child));
        let stream = self.connect(child.clone())?;
        let (reader, writer) = split(stream)?;
        let mailbox = Arc::new(Mailbox::new());
        self.lock().writer = Some(Arc::clone(&mailbox));
        self.spawn_writer(generation, writer, mailbox);
        self.spawn_reader(generation, reader);
        Ok(child)
    }

    fn connect(&self, child: Arc<Mutex<Box<dyn HelperChild>>>) -> std::io::Result<UnixStream> {
        let deadline = clock::os::now() + OPEN_WAIT;
        loop {
            if clock::os::now() >= deadline {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "terminal helper did not listen",
                ));
            }
            if child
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

    fn run_generation(&self, generation: u64, child: Arc<Mutex<Box<dyn HelperChild>>>) {
        loop {
            let phase = self.lock().phase;
            if phase == Phase::Stopping || phase == Phase::Stopped {
                self.stop_child(&child);
                return;
            }
            let link_dead = self.lock().link_dead;
            let exited = child
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .try_wait();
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

    fn stop_child(&self, child: &Mutex<Box<dyn HelperChild>>) {
        let stopping = self.lock().phase == Phase::Stopping;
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
            pending.finish(Err("terminal helper stopped".into()));
        }
        let [error, exit] = ipc::ended_messages();
        for (id, session) in sessions {
            session.events.exited(&id, None, None);
            for (key, out) in session.views {
                send_view(
                    &out,
                    TerminalSignal::Output {
                        terminal_id: id.clone(),
                        view_id: key.view.clone(),
                        message: error.clone(),
                    },
                );
                send_view(
                    &out,
                    TerminalSignal::Output {
                        terminal_id: id.clone(),
                        view_id: key.view,
                        message: exit.clone(),
                    },
                );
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

    fn try_send(&self, message: HelperMessage) -> bool {
        self.lock()
            .writer
            .as_ref()
            .is_some_and(|writer| writer.try_push(message))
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
        let _ = self.push_control(HelperMessage::Shutdown);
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

    fn spawn_writer(
        self: &Arc<Self>,
        generation: u64,
        mut writer: UnixStream,
        incoming: Arc<Mailbox>,
    ) {
        let supervisor = Arc::clone(self);
        std::thread::Builder::new()
            .name("terminal-helper-write".into())
            .spawn(move || {
                let _ = writer.set_write_timeout(Some(WRITE_TIMEOUT));
                while let Some(message) = incoming.recv() {
                    if ipc::write_frame(&mut writer, generation, &message).is_err() {
                        supervisor.mark_dead(generation);
                        break;
                    }
                }
            })
            .ok();
    }

    fn spawn_reader(self: &Arc<Self>, generation: u64, reader: UnixStream) {
        let supervisor = Arc::clone(self);
        std::thread::Builder::new()
            .name("terminal-helper-read".into())
            .spawn(move || {
                let mut reader = BufReader::new(reader);
                while let Ok(envelope) = ipc::read_frame(&mut reader) {
                    if envelope.generation != generation {
                        continue;
                    }
                    supervisor.on_message(generation, envelope.message);
                }
                supervisor.mark_dead(generation);
            })
            .ok();
    }

    fn mark_dead(&self, generation: u64) {
        let mut state = self.lock();
        if state.generation == generation {
            state.link_dead = true;
            if state.phase == Phase::Ready || state.phase == Phase::Starting {
                state.phase = Phase::Crashed;
            }
        }
        self.changed.notify_all();
    }

    fn on_message(&self, generation: u64, message: HelperMessage) {
        match message {
            HelperMessage::Ready => {
                let mut state = self.lock();
                if state.generation == generation && state.phase == Phase::Starting {
                    state.phase = Phase::Ready;
                    state.reached_ready = true;
                }
                self.changed.notify_all();
            }
            HelperMessage::Opened { id } => {
                if let Some(pending) = self.lock().pending.remove(&id) {
                    pending.finish(Ok(()));
                }
            }
            HelperMessage::OpenFailed { id, reason } => {
                let pending = {
                    let mut state = self.lock();
                    state.sessions.remove(&id);
                    state.pending.remove(&id)
                };
                if let Some(pending) = pending {
                    pending.finish(Err(reason));
                }
            }
            HelperMessage::Output {
                id,
                connection,
                view,
                messages,
            } => self.deliver_output(generation, id, connection, view, messages),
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
            HelperMessage::Fail { id } => {
                let _ = id;
            }
            _ => {}
        }
    }

    fn deliver_output(
        &self,
        generation: u64,
        id: String,
        connection: u64,
        view: String,
        messages: Vec<serde_json::Value>,
    ) {
        let sender = {
            let state = self.lock();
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
                self.try_send(HelperMessage::Saturated {
                    id,
                    connection,
                    view,
                });
                let _ = generation;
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

fn send_view(out: &mpsc::Sender<TerminalSignal>, signal: TerminalSignal) {
    let _ = out.try_send(signal);
}

fn split(stream: UnixStream) -> std::io::Result<(UnixStream, UnixStream)> {
    let writer = stream.try_clone()?;
    Ok((stream, writer))
}
