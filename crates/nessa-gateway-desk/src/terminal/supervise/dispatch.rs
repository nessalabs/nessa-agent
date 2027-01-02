use super::mailbox::{ControlWait, OpenWait};
use super::{control_error, ControlFailure, Phase, Supervisor, WaitOn, OPEN_WAIT};
use crate::terminal::ipc::{self, HelperMessage, InventorySession};
use crate::terminal::lane;
use crate::terminal::{TerminalError, TerminalSignal, ViewKey};
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;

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
    pub(super) fn request(
        &self,
        id: &str,
        message: HelperMessage,
        wait: WaitOn,
    ) -> Result<(u64, Option<String>), TerminalError> {
        lane::refuse_wait()?;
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

    pub(super) fn allocate_token(&self) -> u64 {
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

    pub(super) fn fail_waits(&self) {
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

    pub(super) fn accept_frame(&self, epoch: u64, envelope: &ipc::Envelope) -> bool {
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
            state.delivering = true;
            return true;
        }
        let accepted = envelope.generation == state.protocol;
        if accepted {
            state.delivering = true;
            state.watch.answered();
        }
        accepted
    }

    pub(super) fn frame_done(&self, link: u64) {
        let mut state = self.lock();
        if state.link == link {
            state.delivering = false;
        }
    }

    pub(super) fn fail_unencodable(&self, id: &str, close: bool) {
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

    pub(super) fn deliver(&self, link: u64, message: HelperMessage) {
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

    pub(super) fn on_message(&self, link: u64, message: HelperMessage) {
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
                            state.reached_ready = state.enter(Phase::Ready);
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

    pub(super) fn note_saturated(&self, id: String, connection: u64, view: String) {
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

    pub(super) fn deliver_output(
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
