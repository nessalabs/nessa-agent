use super::{ControlFailure, Phase, Supervisor, DATA_QUEUE, OPEN_WAIT};
use crate::terminal::ipc::{self, HelperMessage};
use crate::terminal::{EngineCommand, RunningTerminal, TerminalError, ViewKey, ViewSender};
use nessa_timer::clock;
use std::collections::VecDeque;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

pub(super) struct OpenWait {
    result: Mutex<Option<Result<(), ControlFailure>>>,
    title: Mutex<Option<String>>,
    done: Condvar,
}

pub(super) struct ControlWait {
    pub(super) token: u64,
    pub(super) wait: Option<Arc<OpenWait>>,
}

impl OpenWait {
    pub(super) fn new() -> Self {
        Self {
            result: Mutex::new(None),
            title: Mutex::new(None),
            done: Condvar::new(),
        }
    }

    pub(super) fn note_title(&self, title: String) {
        *self
            .title
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(title);
    }

    pub(super) fn title(&self) -> Option<String> {
        self.title
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub(super) fn wait(&self, limit: Duration) -> Result<(), ControlFailure> {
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

    pub(super) fn finish(&self, value: Result<(), ControlFailure>) {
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

pub(super) struct Mailbox {
    queues: Mutex<MailboxQueues>,
    wake: Condvar,
}

pub(super) struct MailboxQueues {
    pub(super) control: VecDeque<HelperMessage>,
    pub(super) data: VecDeque<HelperMessage>,
    pub(super) closed: bool,
}

impl Mailbox {
    pub(super) fn new() -> Self {
        Self {
            queues: Mutex::new(MailboxQueues {
                control: VecDeque::new(),
                data: VecDeque::new(),
                closed: false,
            }),
            wake: Condvar::new(),
        }
    }

    pub(super) fn lock(&self) -> std::sync::MutexGuard<'_, MailboxQueues> {
        self.queues
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(super) fn push_control(&self, message: HelperMessage) -> bool {
        let mut queues = self.lock();
        if queues.closed {
            return false;
        }
        queues.control.push_back(message);
        self.wake.notify_one();
        true
    }

    #[cfg(test)]
    pub(super) fn try_push(&self, message: HelperMessage) -> bool {
        let mut queues = self.lock();
        if queues.closed || queues.data.len() >= DATA_QUEUE {
            return false;
        }
        queues.data.push_back(message);
        self.wake.notify_one();
        true
    }

    pub(super) fn push_inputs(&self, messages: Vec<HelperMessage>, wait: bool) -> bool {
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

    pub(super) fn close(&self) {
        self.lock().closed = true;
        self.wake.notify_all();
    }

    pub(super) fn recv(&self) -> Option<HelperMessage> {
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

pub(super) struct RemoteTerminal {
    pub(super) id: String,
    pub(super) supervisor: Arc<Supervisor>,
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
                key: ViewKey,
                out: ViewSender,
            },
            Detach {
                message: HelperMessage,
                key: ViewKey,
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
                .enqueue_frames(ipc::fit_input(&self.id, bytes)),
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
        key: ViewKey,
        out: ViewSender,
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

pub(super) struct SocketClose(pub(super) UnixStream);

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

pub(super) fn split(stream: UnixStream) -> std::io::Result<(UnixStream, UnixStream)> {
    let writer = stream.try_clone()?;
    Ok((stream, writer))
}
