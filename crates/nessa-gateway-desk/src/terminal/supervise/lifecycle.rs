use super::mailbox::{split, Mailbox, OpenWait, SocketClose};
use super::watch::Look;
use super::{
    ControlFailure, LiveSession, Phase, State, Supervisor, KEPT_CONNECT_WAIT, LONGEST_EARLY_WAIT,
    LOOK_EVERY, OPEN_WAIT, POLL, SHUTDOWN_WAIT, WRITE_TIMEOUT,
};
use crate::terminal::helper_socket;
use crate::terminal::infrastructure::{HelperChild, HelperSpawn};
use crate::terminal::ipc::{self, HelperMessage};
use crate::terminal::lane;
use crate::terminal::{TerminalError, TerminalSignal};
use nessa_timer::again::wait_after;
use nessa_timer::clock;
use std::collections::HashMap;
use std::io::BufReader;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};
use std::time::Duration;

impl Supervisor {
    pub(super) fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(super) fn steward(self: Arc<Self>) {
        let mut early_failures = 0;
        loop {
            let generation = {
                let mut state = self.lock();
                if !state.enter(Phase::Starting) {
                    break;
                }
                state.generation = state.generation.wrapping_add(1);
                state.replace_link();
                state.reached_ready = false;
                state.writer = None;
                state.generation
            };
            self.changed.notify_all();
            match self.launch() {
                Ok(child) => self.run_generation(generation, child),
                Err(reason) => {
                    if !self.kept {
                        self.kill_child();
                    }
                    let mut state = self.lock();
                    if state.enter(Phase::Crashed) {
                        tracing::warn!(%reason, "the terminal helper did not start");
                        if !self.kept {
                            state.child = None;
                        }
                    }
                }
            }
            let (early, sessions, pending, writer) = {
                let mut state = self.lock();
                let early = !state.reached_ready;
                if !state.enter(Phase::Crashed) {
                    break;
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
            {
                let mut state = self.lock();
                if !state.enter(Phase::Restarting) {
                    break;
                }
                state.replay_attaches = false;
            }
            early_failures = if early { early_failures + 1 } else { 0 };
            if early {
                self.rest(wait_after(early_failures).min(LONGEST_EARLY_WAIT));
            }
        }
        let child = self.lock().child.clone();
        if let Some(child) = child {
            self.stop_child(&child);
        }
        self.finish_stopped();
    }

    fn rest(&self, period: Duration) {
        let deadline = clock::os::now() + period;
        let mut state = self.lock();
        while !state.stopping() {
            let left = deadline.saturating_duration_since(clock::os::now());
            if left.is_zero() {
                return;
            }
            state = self
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .0;
        }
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
        if self.lock().stopping() {
            return Err(stopping());
        }
        let child = self.spawner.spawn(&HelperSpawn {
            program: self.program.clone(),
            socket: self.socket.clone(),
        })?;
        let child = Arc::new(Mutex::new(child));
        self.lock().child = Some(Arc::clone(&child));
        let stream = self.connect(child.clone())?;
        let peer = helper_socket::peer_pid(&stream).unwrap_or(0);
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
            KEPT_CONNECT_WAIT
        } else {
            OPEN_WAIT
        };
        let deadline = clock::os::now() + limit;
        let mut last = String::from("nothing was tried");
        loop {
            if self.lock().stopping() {
                return Err(stopping());
            }
            if clock::os::now() >= deadline {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    format!("terminal helper did not listen: {last}"),
                ));
            }
            if child_exited(&child) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::BrokenPipe,
                    "terminal helper exited before it listened",
                ));
            }
            match UnixStream::connect(&self.socket) {
                Ok(stream) if is_awaited(&child, &stream) => return Ok(stream),
                Ok(_) => last = "another helper still listens".into(),
                Err(error) => last = error.to_string(),
            }
            clock::os::sleep(POLL);
        }
    }

    fn run_generation(self: &Arc<Self>, generation: u64, child: Arc<Mutex<Box<dyn HelperChild>>>) {
        loop {
            if self.lock().stopping() {
                return;
            }
            let (link_dead, look) = {
                let mut state = self.lock();
                let reading = !state.delivering;
                (state.link_dead, state.watch.look(clock::os::now(), reading))
            };
            let exited = child
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .try_wait();
            match look {
                Look::Silent if !exited => {
                    tracing::warn!("the terminal helper stopped answering and is replaced");
                    self.stop_child(&child);
                    return;
                }
                Look::Ask => {
                    self.push_control(HelperMessage::Ping);
                }
                Look::Silent | Look::Well => {}
            }
            if link_dead && self.kept && !exited && self.lock().generation == generation {
                match self.reconnect(Arc::clone(&child)) {
                    Ok(()) => continue,
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => return,
                    Err(_) if child_exited(&child) => return,
                    Err(error) if error.kind() == std::io::ErrorKind::TimedOut => {
                        tracing::warn!("the terminal helper took no new link and is replaced");
                        self.stop_child(&child);
                        return;
                    }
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
            if state.stopping() || state.link_dead {
                continue;
            }
            let (_guard, _) = self
                .changed
                .wait_timeout(state, LOOK_EVERY)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }

    pub(super) fn reconnect(
        self: &Arc<Self>,
        child: Arc<Mutex<Box<dyn HelperChild>>>,
    ) -> std::io::Result<()> {
        if let Some(writer) = self.lock().writer.take() {
            writer.close();
        }
        let previous = self.lock().peer;
        let stream = self.connect(Arc::clone(&child))?;
        let peer = helper_socket::peer_pid(&stream).unwrap_or(0);
        if previous != 0 && peer != 0 && peer != previous {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "terminal helper process changed",
            ));
        }
        let link = {
            let mut state = self.lock();
            if !state.enter(Phase::Starting) {
                return Err(stopping());
            }
            state.replace_link();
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

    pub(super) fn finish_sessions(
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

    pub(super) fn wait_ready(&self, limit: Duration) -> bool {
        if lane::refuse_wait().is_err() {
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

    pub(super) fn push_control(&self, message: HelperMessage) -> bool {
        self.lock()
            .writer
            .as_ref()
            .is_some_and(|writer| writer.push_control(message))
    }

    pub(super) fn enqueue_frames(&self, messages: Vec<HelperMessage>) -> Result<(), TerminalError> {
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

    pub(super) fn shutdown(&self) {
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
                lane::enter_reader();
                let mut reader = BufReader::new(SocketClose(reader));
                while let Ok(envelope) = ipc::read_frame(&mut reader) {
                    if !supervisor.accept_frame(link, &envelope) {
                        continue;
                    }
                    supervisor.deliver(link, envelope.message);
                    supervisor.frame_done(link);
                }
                supervisor.mark_dead(link);
            })
            .ok();
    }

    pub(super) fn mark_dead(&self, link: u64) {
        let mut state = self.lock();
        if state.link == link {
            state.link_dead = true;
            if !self.kept && matches!(state.phase, Phase::Ready | Phase::Starting) {
                state.enter(Phase::Crashed);
            }
        }
        self.changed.notify_all();
    }
}

fn stopping() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::Interrupted, "the server is stopping")
}

fn is_awaited(child: &Mutex<Box<dyn HelperChild>>, stream: &UnixStream) -> bool {
    let peer = helper_socket::peer_pid(stream).unwrap_or(0);
    child
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .is_awaited(peer)
}

fn child_exited(child: &Mutex<Box<dyn HelperChild>>) -> bool {
    child
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .try_wait()
}
