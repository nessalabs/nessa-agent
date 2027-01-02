use super::batch::BatchSlot;
use super::bell::Bell;
use super::wire::{self, Sent, ServerMessage, StyleTable, VERSION};
use super::{
    EngineCommand, EngineEvents, GridSize, RunningTerminal, StartSpec, TerminalEngine,
    TerminalError, TerminalKind, TerminalSignal, ViewKey,
};
use nessa_timer::clock;
use pty_runtime::{
    ports::{ITerminal, ITerminalFactory, ProcessOperation},
    terminal::{TerminalConfig, TerminalPalette},
    AttachPosition, CommandSpec, EnvironmentPolicy, ExitStatus, OutputEvent, ProcessError,
    ReplayPage, Runtime, RuntimeError, SessionId, SessionOptions, TerminalSize, WriteOutcome,
};
use std::collections::{HashMap, VecDeque};
use std::ffi::OsString;
use std::future::Future;
use std::pin::Pin;
use std::sync::{mpsc as std_mpsc, Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

const FRAME_INTERVAL: Duration = Duration::from_millis(16);
const MESSAGE_BUDGET: usize = 48 * 1024;
const CLOSE_GRACE: Duration = Duration::from_secs(5);
const FULL_VIEW_RETRY: Duration = Duration::from_millis(4);

pub struct GhosttyEngine {
    runtime: Arc<Runtime>,
}

impl GhosttyEngine {
    pub fn new(runtime: Arc<Runtime>) -> Self {
        Self { runtime }
    }
}

pub(crate) enum PumpCommand {
    Attach {
        key: ViewKey,
        slot: Arc<BatchSlot>,
    },
    Detach {
        key: ViewKey,
    },
    Input(Vec<u8>),
    Resize(GridSize),
    History {
        key: ViewKey,
        start: u64,
        count: u16,
    },
    Saturated {
        key: ViewKey,
    },
    Fail,
    #[cfg(test)]
    Fault,
    #[cfg(test)]
    DriveFail,
    Close,
}

pub(crate) struct SessionPump {
    commands: Mutex<Option<std_mpsc::Sender<PumpCommand>>>,
    bell: Arc<Bell>,
}

#[cfg(test)]
static OPEN_RECEIVERS: Mutex<Vec<std_mpsc::Receiver<PumpCommand>>> = Mutex::new(Vec::new());

impl SessionPump {
    #[cfg(test)]
    pub(crate) fn inert() -> Self {
        let (sender, _receiver) = std_mpsc::channel();
        Self {
            commands: Mutex::new(Some(sender)),
            bell: Bell::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn open() -> Self {
        let (sender, receiver) = std_mpsc::channel();
        OPEN_RECEIVERS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(receiver);
        Self {
            commands: Mutex::new(Some(sender)),
            bell: Bell::new(),
        }
    }

    pub(crate) fn send(&self, command: PumpCommand) -> bool {
        let sent = self.commands.lock().is_ok_and(|sender| {
            sender
                .as_ref()
                .is_some_and(|sender| sender.send(command).is_ok())
        });
        self.bell.ring();
        sent
    }
}

impl Drop for SessionPump {
    fn drop(&mut self) {
        drop(
            self.commands
                .get_mut()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .take(),
        );
        self.bell.ring();
    }
}

fn start_failure(error: RuntimeError) -> TerminalError {
    let may_have_run = match error {
        RuntimeError::Process(reason) => !matches!(
            reason,
            ProcessError::NotFound
                | ProcessError::PermissionDenied
                | ProcessError::OutsideRoots
                | ProcessError::InvalidCommand
                | ProcessError::Unsupported
        ),
        other => other == RuntimeError::Internal,
    };
    let reason = format!("{error:?}");
    if may_have_run {
        TerminalError::StartUnsure(reason)
    } else {
        TerminalError::Spawn(reason)
    }
}

impl GhosttyEngine {
    pub(crate) fn spawn_session(
        &self,
        id: &str,
        spec: &StartSpec,
        events: Arc<dyn EngineEvents>,
    ) -> Result<SessionPump, TerminalError> {
        let size = TerminalSize::new(spec.size.cols, spec.size.rows)
            .map_err(|_| TerminalError::Invalid)?;
        let command = build_command_spec(spec)?;
        let session_id = SessionId::new(id.to_owned()).map_err(|_| TerminalError::Invalid)?;
        let mut options = SessionOptions::raw(size);
        options.replay_bytes = 1024 * 1024;
        let input_chunk = options.process.input_chunk;
        let session = self
            .runtime
            .spawn(session_id.clone(), &command, options)
            .map_err(start_failure)?;
        let observer = match session.attach(AttachPosition::Oldest) {
            Ok(observer) => observer,
            Err(error) => {
                let _ = session.cancel();
                return Err(TerminalError::StartUnsure(format!("{error:?}")));
            }
        };
        let resume = match (&spec.resume_token, session.process_id()) {
            (Some(token), Ok(root)) => Some(super::ResumeTracker::new(
                token.clone(),
                root,
                spec.resume.is_some(),
            )),
            _ => None,
        };
        let processes = events.processes();
        let factory = pty_runtime_infrastructure::terminal::GhosttyTerminalFactory;
        let terminal = match factory.create(terminal_config(size)) {
            Ok(terminal) => terminal,
            Err(error) => {
                let _ = session.cancel();
                return Err(TerminalError::StartUnsure(format!("{error:?}")));
            }
        };
        let (sender, commands) = std_mpsc::channel();
        let runtime = Arc::clone(&self.runtime);
        let terminal_id = id.to_owned();
        let unattended = session.clone();
        let bell = Bell::new();
        let pump_bell = Arc::clone(&bell);
        std::thread::Builder::new()
            .name(format!("terminal-{id}"))
            .spawn(move || {
                let mut run = Run {
                    id: terminal_id,
                    terminal,
                    views: HashMap::new(),
                    palette: blank_palette(),
                    exit: None,
                    program_status: super::ProgramStatusTracker::new(),
                    resume,
                    processes,
                };
                let mut transport = LocalPtyTransport {
                    runtime,
                    session_id,
                    terminal_id: run.id.clone(),
                    session,
                    observer,
                    writing: None,
                    resizing: None,
                    input_chunk,
                    arrived: None,
                    waker: pump_bell.waker(),
                    bell: pump_bell,
                };
                {
                    let mut end = ThreadEnd {
                        run: &mut run,
                        session: transport.session.clone(),
                        events: &*events,
                        returned: false,
                    };
                    let events = end.events;
                    end.run.drive(&mut transport, commands, events);
                    end.returned = true;
                }
            })
            .map_err(|error| {
                let _ = unattended.cancel();
                TerminalError::StartUnsure(error.to_string())
            })?;
        Ok(SessionPump {
            commands: Mutex::new(Some(sender)),
            bell,
        })
    }
}

struct DirectTerminal {
    id: String,
    pump: SessionPump,
}

impl RunningTerminal for DirectTerminal {
    fn send(&self, command: EngineCommand) -> Result<(), TerminalError> {
        let command = match command {
            EngineCommand::Attach { key, out } => {
                let slot = bridge_slot(&self.id, &key, out);
                PumpCommand::Attach { key, slot }
            }
            EngineCommand::Detach { key } => PumpCommand::Detach { key },
            EngineCommand::Input(bytes) => PumpCommand::Input(bytes),
            EngineCommand::Resize(size) => PumpCommand::Resize(size),
            EngineCommand::History { key, start, count } => {
                PumpCommand::History { key, start, count }
            }
            EngineCommand::Close => PumpCommand::Close,
            #[cfg(test)]
            EngineCommand::Fault => PumpCommand::Fault,
            #[cfg(test)]
            EngineCommand::Fail => PumpCommand::DriveFail,
        };
        if self.pump.send(command) {
            Ok(())
        } else {
            Err(TerminalError::Unavailable)
        }
    }
}

fn bridge_slot(id: &str, key: &ViewKey, out: super::ViewSender) -> Arc<BatchSlot> {
    let slot = BatchSlot::new();
    let queued = Arc::downgrade(&slot);
    let id = id.to_owned();
    let view = key.view.clone();
    slot.on_push(Arc::new(move || {
        let Some(slot) = queued.upgrade() else {
            return;
        };
        let Some(messages) = slot.take() else {
            return;
        };
        for message in messages {
            let _ = out.try_send(TerminalSignal::Output {
                terminal_id: id.clone(),
                view_id: view.clone(),
                message,
            });
        }
    }));
    slot
}

impl TerminalEngine for GhosttyEngine {
    fn start(
        &self,
        id: &str,
        spec: &StartSpec,
        events: Arc<dyn EngineEvents>,
    ) -> Result<Box<dyn RunningTerminal>, TerminalError> {
        let pump = self.spawn_session(id, spec, events)?;
        Ok(Box::new(DirectTerminal {
            id: id.to_owned(),
            pump,
        }))
    }
}

fn build_command_spec(spec: &StartSpec) -> Result<CommandSpec, TerminalError> {
    let mut environment: Vec<(OsString, OsString)> = vec![
        ("TERM".into(), "xterm-256color".into()),
        ("COLORTERM".into(), "truecolor".into()),
        ("TERM_PROGRAM".into(), "Nessa".into()),
    ];
    let mut arguments: Vec<OsString> = vec!["-l".into()];
    let mut removed: Vec<OsString> = vec!["NO_COLOR".into(), "FORCE_COLOR".into()];
    match &spec.resume_token {
        Some(token) => environment.push((super::TOKEN_VAR.into(), token.into())),
        None => removed.push(super::TOKEN_VAR.into()),
    }
    let mut folder = spec.folder.clone();
    if let Some(resume) = &spec.resume {
        let resumed = resume
            .shell_arguments(&spec.shell)
            .ok_or(TerminalError::Invalid)?;
        arguments = resumed.into_iter().map(OsString::from).collect();
        folder = resume.cwd.clone();
    } else if let TerminalKind::Run { command } = &spec.kind {
        arguments.extend(["-i".into(), "-c".into(), run_script(&spec.shell).into()]);
        environment.push(("NESSA_RUN_COMMAND".into(), command.into()));
    }
    environment.extend(super::system_host::account_environment());
    CommandSpec::new(spec.shell.clone(), folder, arguments)
        .and_then(|command| {
            command.with_environment(EnvironmentPolicy::Inherit, removed, environment)
        })
        .map_err(|error| TerminalError::Spawn(format!("{error:?}")))
}

enum TransportEvent {
    Bytes(Vec<u8>),
    Gap,
    Exited(Option<i32>),
}

struct LocalPtyTransport {
    runtime: Arc<Runtime>,
    session_id: SessionId,
    terminal_id: String,
    session: pty_runtime::Session,
    observer: pty_runtime::Attachment,
    writing: Option<(ProcessOperation<WriteOutcome>, Vec<u8>)>,
    resizing: Option<ProcessOperation<Result<(), pty_runtime::ProcessError>>>,
    input_chunk: usize,
    arrived: Option<Result<OutputEvent, RuntimeError>>,
    waker: Waker,
    bell: Arc<Bell>,
}

impl LocalPtyTransport {
    fn finish(&mut self) {
        let _ = self.session.cancel();
        if let Ok(mut completion) = self.session.wait() {
            let deadline = clock::os::now() + CLOSE_GRACE;
            while clock::os::now() < deadline && poll(&mut completion, Waker::noop()).is_none() {
                clock::os::sleep(Duration::from_millis(5));
            }
        }
        if let Err(pty_runtime::RuntimeError::NotFinished) = self.runtime.forget(&self.session_id) {
            tracing::warn!(
                terminal = %self.terminal_id,
                "session not forgotten; the child had not finished"
            );
        }
    }

    fn pump_io(&mut self, pending_input: &mut VecDeque<u8>, exited: bool) -> bool {
        let finished = match &mut self.writing {
            Some((operation, _)) => poll(operation, &self.waker),
            None => None,
        };
        if let Some(outcome) = finished {
            if let Some((_, chunk)) = self.writing.take() {
                let accepted = outcome.written.min(chunk.len());
                for byte in chunk[accepted..].iter().rev() {
                    pending_input.push_front(*byte);
                }
            }
            if outcome.error.is_some() && !exited {
                pending_input.clear();
            }
        }
        let mut started = false;
        if self.writing.is_none() && !pending_input.is_empty() && !exited {
            let take = pending_input.len().min(self.input_chunk);
            let bytes: Vec<u8> = pending_input.drain(..take).collect();
            if let Ok(operation) = self.session.write(&bytes) {
                self.writing = Some((operation, bytes));
                started = true;
            }
        }
        if let Some(operation) = &mut self.resizing {
            if poll(operation, &self.waker).is_some() {
                self.resizing = None;
            }
        }
        started
    }

    fn rest(&mut self, reading: bool, limit: Option<Duration>) {
        if !reading {
            self.bell.wait(limit);
            return;
        }
        let mut next = self.observer.read_next();
        match poll(&mut next, &self.waker) {
            Some(event) => {
                drop(next);
                self.arrived = Some(event);
            }
            None => self.bell.wait(limit),
        }
    }

    fn resize(&mut self, size: TerminalSize) -> Result<(), &'static str> {
        match self.session.resize(size) {
            Ok(operation) => {
                self.resizing = Some(operation);
                Ok(())
            }
            Err(_) => Err("session resize failed"),
        }
    }

    fn try_next(&mut self) -> Result<Option<TransportEvent>, &'static str> {
        let next = match self.arrived.take() {
            Some(event) => event.map(Some),
            None => self.observer.try_next(),
        };
        match next {
            Ok(Some(OutputEvent::Replay(ReplayPage::Bytes { bytes, .. }))) => {
                Ok(Some(TransportEvent::Bytes(bytes)))
            }
            Ok(Some(OutputEvent::Replay(ReplayPage::Gap { .. }))) => Ok(Some(TransportEvent::Gap)),
            Ok(Some(OutputEvent::Complete(completion))) => {
                let status = match completion.status.exit {
                    Some(ExitStatus::Code(code)) => Some(code),
                    _ => None,
                };
                Ok(Some(TransportEvent::Exited(status)))
            }
            Ok(Some(_)) | Ok(None) => Ok(None),
            Err(_) => Err("terminal output failed"),
        }
    }
}

impl Drop for LocalPtyTransport {
    fn drop(&mut self) {
        self.finish();
    }
}

struct ThreadEnd<'a> {
    run: &'a mut Run,
    session: pty_runtime::Session,
    events: &'a dyn EngineEvents,
    returned: bool,
}

impl Drop for ThreadEnd<'_> {
    fn drop(&mut self) {
        if !self.returned {
            self.run.seal();
        }
        let _ = self.session.cancel();
        let id = self.run.id.clone();
        self.events.thread_ended(&id);
    }
}

fn poll<F: Future + Unpin>(future: &mut F, waker: &Waker) -> Option<F::Output> {
    match Pin::new(future).poll(&mut Context::from_waker(waker)) {
        Poll::Ready(value) => Some(value),
        Poll::Pending => None,
    }
}

fn terminal_config(size: TerminalSize) -> TerminalConfig {
    TerminalConfig {
        size,
        history_bytes: 16 * 1024 * 1024,
        continuation_bytes: 64 * 1024,
        reply_bytes: 4096,
        checkpoint_bytes: 8 * 1024 * 1024,
        feed_bytes: 4096,
        native_bytes: 32 * 1024 * 1024,
        view_bytes: 1024 * 1024,
    }
}

fn blank_palette() -> TerminalPalette {
    TerminalPalette {
        foreground: None,
        background: None,
        cursor: None,
        indexed: [[0; 3]; 256],
    }
}

struct View {
    slot: Arc<BatchSlot>,
    sent: Sent,
    styles: StyleTable,
    redraw: bool,
    exit_told: bool,
}

struct Run {
    id: String,
    terminal: Box<dyn ITerminal>,
    views: HashMap<ViewKey, View>,
    palette: TerminalPalette,
    exit: Option<Option<i32>>,
    program_status: super::ProgramStatusTracker,
    resume: Option<super::ResumeTracker>,
    processes: Arc<dyn super::Processes>,
}

impl Run {
    fn drive(
        &mut self,
        transport: &mut LocalPtyTransport,
        commands: std_mpsc::Receiver<PumpCommand>,
        events: &dyn EngineEvents,
    ) {
        let mut pending_input: VecDeque<u8> = VecDeque::new();
        let mut generation = pty_runtime::terminal::ControlGeneration::INITIAL;
        let mut next_frame = clock::os::now();
        let mut dirty = true;
        loop {
            loop {
                match commands.try_recv() {
                    Ok(PumpCommand::Attach { key, slot }) => {
                        self.views.insert(
                            key,
                            View {
                                slot,
                                sent: Sent::default(),
                                styles: StyleTable::default(),
                                redraw: true,
                                exit_told: false,
                            },
                        );
                    }
                    Ok(PumpCommand::Detach { key }) => {
                        self.views.remove(&key);
                    }
                    Ok(PumpCommand::Input(bytes)) => {
                        if self.exit.is_none() {
                            pending_input.extend(bytes);
                        }
                    }
                    Ok(PumpCommand::Saturated { key }) => {
                        if let Some(view) = self.views.get_mut(&key) {
                            view.redraw = true;
                        }
                    }
                    Ok(PumpCommand::Fail) => {
                        return self.fail("a frame did not fit the helper socket", events);
                    }
                    Ok(PumpCommand::Resize(size)) => {
                        let Ok(size) = TerminalSize::new(size.cols, size.rows) else {
                            continue;
                        };
                        let Some(next) = generation.next() else {
                            return self.fail("terminal resized too many times", events);
                        };
                        generation = next;
                        if self.terminal.resize(size, generation).is_err() {
                            return self.fail("terminal resize failed", events);
                        }
                        if self.exit.is_none() {
                            if let Err(reason) = transport.resize(size) {
                                return self.fail(reason, events);
                            }
                        }
                        dirty = true;
                    }
                    Ok(PumpCommand::History { key, start, count }) => {
                        self.history(&key, start, count);
                    }
                    #[cfg(test)]
                    Ok(PumpCommand::Fault) => panic!("terminal drive fault"),
                    #[cfg(test)]
                    Ok(PumpCommand::DriveFail) => {
                        return self.fail("terminal drive fail", events);
                    }
                    Ok(PumpCommand::Close) | Err(std_mpsc::TryRecvError::Disconnected) => {
                        return;
                    }
                    Err(std_mpsc::TryRecvError::Empty) => break,
                }
            }

            let started_write = transport.pump_io(&mut pending_input, self.exit.is_some());

            let mut fed = false;
            if self.exit.is_none() {
                loop {
                    match transport.try_next() {
                        Ok(Some(TransportEvent::Bytes(bytes))) => {
                            let mut status_changed = false;
                            for chunk in bytes.chunks(4096) {
                                let scan = self.program_status.feed(chunk);
                                if !scan.replies.is_empty() {
                                    pending_input.extend(scan.replies);
                                }
                                status_changed |= scan.changed;
                                self.take_resume_reports(scan.resume_reports, events);
                                match self.terminal.feed(chunk) {
                                    Ok(effects) => pending_input.extend(effects.0),
                                    Err(_) => return self.fail("terminal rejected output", events),
                                }
                            }
                            if status_changed {
                                events.program_status(
                                    &self.id,
                                    self.program_status.current().cloned(),
                                );
                            }
                            fed = true;
                        }
                        Ok(Some(TransportEvent::Gap)) => {
                            return self
                                .fail("the screen fell behind the program's output", events);
                        }
                        Ok(Some(TransportEvent::Exited(status))) => {
                            self.program_status.on_exit();
                            self.exit = Some(status);
                            events.exited(&self.id, status, self.program_status.current().cloned());
                            dirty = true;
                            break;
                        }
                        Ok(None) => break,
                        Err(reason) => return self.fail(reason, events),
                    }
                }
            }
            dirty |= fed;
            if self.exit.is_none() {
                self.poll_resume_owner(events);
            }

            let redraw = self.views.values().any(|view| view.redraw);
            let now = clock::os::now();
            if (dirty && now >= next_frame) || redraw || (dirty && self.exit.is_some()) {
                next_frame = now + FRAME_INTERVAL;
                if !self.project(dirty, events) {
                    return;
                }
                dirty = false;
            }

            if !fed && !started_write {
                transport.rest(self.exit.is_none(), self.next_look(dirty, next_frame));
            }
        }
    }

    fn next_look(&self, dirty: bool, next_frame: Instant) -> Option<Duration> {
        let frame = dirty.then(|| next_frame.saturating_duration_since(clock::os::now()));
        let view = self
            .views
            .values()
            .any(|view| view.redraw)
            .then_some(FULL_VIEW_RETRY);
        let owner = self
            .resume
            .as_ref()
            .filter(|_| self.exit.is_none())
            .and_then(|tracker| tracker.next_poll(wall_ms()));
        [frame, view, owner].into_iter().flatten().min()
    }

    fn project(&mut self, changed: bool, events: &dyn EngineEvents) -> bool {
        let view = match self.terminal.view() {
            Ok(view) => view,
            Err(_) => {
                self.fail("the screen could not be read", events);
                return false;
            }
        };
        self.palette = view.palette.clone();
        let (total, scrollback) = match self.terminal.history(u64::MAX, 0) {
            Ok(counts) => (counts.total, counts.scrollback),
            Err(_) => (0, 0),
        };
        let exit = self.exit;
        for target in self.views.values_mut() {
            if !changed && !target.redraw {
                continue;
            }
            let fresh = std::mem::take(&mut target.redraw);
            if fresh {
                target.sent = Sent::default();
                target.styles = StyleTable::default();
            }
            if fresh {
                target.exit_told = false;
            }
            let mut messages = split(target.sent.diff(
                &view,
                &mut target.styles,
                total,
                scrollback,
            ));
            if let Some(status) = exit {
                if !target.exit_told {
                    messages.push(encode(&ServerMessage::Exit { v: VERSION, status }));
                }
            }
            if deliver(target, messages) {
                target.exit_told |= exit.is_some();
            } else {
                target.redraw = true;
            }
        }
        true
    }

    fn history(&mut self, key: &ViewKey, start: u64, count: u16) {
        let Some(target) = self.views.get_mut(key) else {
            return;
        };
        let mut count = count.min(500);
        let history = loop {
            match self.terminal.history(start, count) {
                Ok(history) => break history,
                Err(_) if count > 1 => count /= 2,
                Err(_) => return,
            }
        };
        let (mut rows, pending, reset) =
            wire::encode_history(&history, &mut target.styles, &self.palette);
        let mut messages = Vec::new();
        if reset {
            messages.push(encode(&ServerMessage::Ready {
                v: VERSION,
                cols: history.cols,
                rows: u16::try_from(history.total.min(u64::from(u16::MAX)))
                    .unwrap_or(0)
                    .max(1),
                palette: wire::WirePalette::from(&self.palette),
            }));
            target.sent = Sent::default();
            target.redraw = true;
        }
        if !pending.is_empty() {
            messages.push(encode(&ServerMessage::Styles {
                v: VERSION,
                styles: pending,
            }));
        }
        loop {
            let message = encode(&ServerMessage::History {
                v: VERSION,
                start: history.start,
                rows: rows.clone(),
                total: history.total,
                scrollback: history.scrollback,
            });
            if message.len() <= MESSAGE_BUDGET || rows.len() <= 1 {
                messages.push(message);
                break;
            }
            let keep = (rows.len() * MESSAGE_BUDGET / message.len()).clamp(1, rows.len() - 1);
            rows.truncate(keep);
        }
        if !deliver(target, messages) {
            target.redraw = true;
        }
    }

    fn take_resume_reports(&mut self, reports: Vec<String>, events: &dyn EngineEvents) {
        let Some(tracker) = self.resume.as_mut() else {
            return;
        };
        for body in reports {
            if let Some(change) = tracker.report(&body, wall_ms(), &*self.processes) {
                events.resume(&self.id, change);
            }
        }
    }

    fn poll_resume_owner(&mut self, events: &dyn EngineEvents) {
        let Some(tracker) = self.resume.as_mut() else {
            return;
        };
        if let Some(change) = tracker.poll(wall_ms(), &*self.processes) {
            events.resume(&self.id, change);
        }
    }

    fn seal(&mut self) {
        let text = encode(&ServerMessage::Exit {
            v: VERSION,
            status: None,
        });
        for target in self.views.values_mut() {
            if target.exit_told {
                continue;
            }
            if deliver(target, vec![text.clone()]) {
                target.exit_told = true;
            }
        }
    }

    fn clear_live_status(&mut self, events: &dyn EngineEvents) {
        if self.program_status.on_exit() {
            events.program_status(&self.id, self.program_status.current().cloned());
        }
    }

    fn fail(&mut self, message: &str, events: &dyn EngineEvents) {
        self.clear_live_status(events);
        let text = encode(&ServerMessage::Error {
            v: VERSION,
            message: message.to_owned(),
        });
        for target in self.views.values_mut() {
            let _ = deliver(target, vec![text.clone()]);
        }
        tracing::warn!(terminal = %self.id, reason = message, "terminal ended");
    }
}

fn wall_ms() -> u64 {
    clock::wall_now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

fn encode(message: &ServerMessage) -> String {
    serde_json::to_string(message).unwrap_or_else(|_| "{}".to_owned())
}

fn split(messages: Vec<ServerMessage>) -> Vec<String> {
    let mut out = Vec::with_capacity(messages.len());
    for message in messages {
        let text = encode(&message);
        if text.len() <= MESSAGE_BUDGET {
            out.push(text);
            continue;
        }
        let ServerMessage::Frame {
            v,
            seq,
            cursor,
            rows,
            total,
            scrollback,
        } = message
        else {
            out.push(text);
            continue;
        };
        let mut part = Vec::new();
        let mut part_bytes = 0usize;
        for row in rows {
            let row_bytes = serde_json::to_string(&row).map(|s| s.len()).unwrap_or(0) + 1;
            if !part.is_empty() && part_bytes + row_bytes > MESSAGE_BUDGET - 256 {
                out.push(encode(&ServerMessage::Frame {
                    v,
                    seq,
                    cursor: cursor.clone(),
                    rows: std::mem::take(&mut part),
                    total,
                    scrollback,
                }));
                part_bytes = 0;
            }
            part_bytes += row_bytes;
            part.push(row);
        }
        out.push(encode(&ServerMessage::Frame {
            v,
            seq,
            cursor,
            rows: part,
            total,
            scrollback,
        }));
    }
    out
}

fn deliver(target: &mut View, messages: Vec<String>) -> bool {
    if messages.is_empty() {
        return true;
    }
    target.slot.try_push(messages)
}

fn run_script(shell: &std::path::Path) -> &'static str {
    match shell.file_name().and_then(|name| name.to_str()) {
        Some("zsh") => {
            r#"print -rn -- "${(%)PROMPT}"; print -r -- "$NESSA_RUN_COMMAND"; eval "$NESSA_RUN_COMMAND""#
        }
        Some("bash") => {
            r#"if [ "${BASH_VERSINFO[0]}${BASH_VERSINFO[1]}" -ge 44 ] 2>/dev/null; then printf '%s' "${PS1@P}"; else printf '$ '; fi; printf '%s\n' "$NESSA_RUN_COMMAND"; eval "$NESSA_RUN_COMMAND""#
        }
        _ => r#"printf '$ %s\n' "$NESSA_RUN_COMMAND"; eval "$NESSA_RUN_COMMAND""#,
    }
}

#[cfg(test)]
#[path = "../../tests/terminal/engine.rs"]
mod tests;
