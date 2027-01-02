use super::desk::DocOwner;
use nessa_auth_ports::domain::{AppNamespace, OrganizationId, PrincipalId};
use nessa_docs::{
    application::{LiveDocs, LiveEvent, LiveEvents, LiveId, Piece},
    domain::{Author, AuthorKind, Caller, ConnectionEnd, DocId, DocRefusal, PersonId, WriterId},
};
use nessa_docs_core::{
    admission::MAX_JOINED,
    binary_sync::{FrameError, SyncEndReason, SyncErrorCode, SyncFrame, SyncMessage},
};
use std::{
    collections::{HashMap, HashSet},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, PoisonError,
    },
};
use tokio::{sync::mpsc, task::JoinHandle};

const BINARY_LANE: usize = 256;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct BinaryLiveKey {
    organization: OrganizationId,
    principal: PrincipalId,
    app: AppNamespace,
    doc_id: Box<str>,
}

#[derive(Default)]
pub(super) struct BinaryLives(Mutex<HashMap<BinaryLiveKey, Vec<LiveId>>>);

impl BinaryLives {
    fn register(self: &Arc<Self>, owner: &DocOwner, doc_id: &str, live: LiveId) -> BinaryLiveGuard {
        let key = BinaryLiveKey {
            organization: owner.organization.clone(),
            principal: owner.principal.clone(),
            app: owner.app.clone(),
            doc_id: doc_id.into(),
        };
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(key.clone())
            .or_default()
            .push(live.clone());
        BinaryLiveGuard {
            lives: self.clone(),
            key,
            live,
        }
    }

    pub(super) fn latest(&self, owner: &DocOwner, doc_id: &str) -> Option<LiveId> {
        let key = BinaryLiveKey {
            organization: owner.organization.clone(),
            principal: owner.principal.clone(),
            app: owner.app.clone(),
            doc_id: doc_id.into(),
        };
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .and_then(|entries| entries.last().cloned())
    }
}

struct BinaryLiveGuard {
    lives: Arc<BinaryLives>,
    key: BinaryLiveKey,
    live: LiveId,
}

impl Drop for BinaryLiveGuard {
    fn drop(&mut self) {
        let mut map = self.lives.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(entries) = map.get_mut(&self.key) {
            if let Some(pos) = entries.iter().position(|one| one == &self.live) {
                entries.remove(pos);
            }
            if entries.is_empty() {
                map.remove(&self.key);
            }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BinarySyncError {
    Frame(FrameError),
    Closed,
    UnexpectedMessage,
}

impl From<FrameError> for BinarySyncError {
    fn from(error: FrameError) -> Self {
        Self::Frame(error)
    }
}

fn error_code_for_refusal(refusal: DocRefusal) -> SyncErrorCode {
    match refusal {
        DocRefusal::NotFound => SyncErrorCode::NotFound,
        DocRefusal::NotADocument => SyncErrorCode::NotADocument,
        DocRefusal::ReadOnly => SyncErrorCode::ReadOnly,
        DocRefusal::InvalidChange => SyncErrorCode::InvalidChange,
        DocRefusal::MissingChanges => SyncErrorCode::MissingChanges,
        DocRefusal::TooLarge => SyncErrorCode::TooLarge,
        DocRefusal::Full => SyncErrorCode::Full,
        DocRefusal::Ended => SyncErrorCode::Ended,
        DocRefusal::NoRoom(_)
        | DocRefusal::SavedWithoutVersion
        | DocRefusal::Edit(_)
        | DocRefusal::Stale
        | DocRefusal::ReplaceRequired
        | DocRefusal::RequestConflict
        | DocRefusal::ThreadGone
        | DocRefusal::Unavailable => SyncErrorCode::Unavailable,
    }
}

fn end_reason_for(reason: ConnectionEnd) -> Option<SyncEndReason> {
    match reason {
        ConnectionEnd::AccessEnded => Some(SyncEndReason::AccessEnded),
        ConnectionEnd::Removed => Some(SyncEndReason::Removed),
        ConnectionEnd::Behind => Some(SyncEndReason::Behind),
        ConnectionEnd::Reload | ConnectionEnd::Idle => Some(SyncEndReason::Reload),
        ConnectionEnd::Left => None,
    }
}

fn error_frame(doc_id: &str, code: SyncErrorCode) -> Result<Vec<u8>, BinarySyncError> {
    Ok(SyncFrame::new(doc_id, SyncMessage::error(code))?.encode())
}

struct ActiveDoc {
    live: LiveId,
    head: u64,
    cancelled: Arc<AtomicBool>,
    forwarder: JoinHandle<()>,
    _registration: BinaryLiveGuard,
}

struct OutboundFrame {
    cancelled: Arc<AtomicBool>,
    bytes: Vec<u8>,
}

#[derive(Default)]
struct SessionState {
    closed: bool,
    docs: HashMap<Box<str>, ActiveDoc>,
}

pub struct BinaryOutbound {
    rx: mpsc::Receiver<OutboundFrame>,
    state: Arc<Mutex<SessionState>>,
}

impl BinaryOutbound {
    pub async fn recv(&mut self) -> Option<Vec<u8>> {
        loop {
            let frame = self.rx.recv().await?;
            if frame.cancelled.load(Ordering::Acquire) {
                continue;
            }
            let closed = self
                .state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .closed;
            if !closed {
                return Some(frame.bytes);
            }
        }
    }
}

pub struct BinarySyncSession {
    docs: Arc<LiveDocs>,
    owner: DocOwner,
    lives: Arc<BinaryLives>,
    state: Arc<Mutex<SessionState>>,
    outbound: mpsc::Sender<OutboundFrame>,
}

impl BinarySyncSession {
    pub fn connect(docs: Arc<LiveDocs>, owner: DocOwner) -> (Self, BinaryOutbound) {
        Self::connect_with_lives(docs, owner, Arc::default())
    }

    pub(super) fn connect_with_lives(
        docs: Arc<LiveDocs>,
        owner: DocOwner,
        lives: Arc<BinaryLives>,
    ) -> (Self, BinaryOutbound) {
        let (outbound, rx) = mpsc::channel(BINARY_LANE);
        let state = Arc::new(Mutex::new(SessionState::default()));
        let session = Self {
            docs,
            owner,
            lives,
            state: state.clone(),
            outbound,
        };
        (session, BinaryOutbound { rx, state })
    }

    fn caller(&self) -> Caller {
        Caller {
            author: Author {
                kind: AuthorKind::Person,
                person: PersonId::new(self.owner.principal.as_str()),
                surface: self.owner.surface.clone(),
            },
            organization: self.owner.organization.clone(),
            app: self.owner.app.clone(),
        }
    }

    fn active_for(&self, doc_id: &str) -> Result<Option<(LiveId, u64)>, BinarySyncError> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.closed {
            return Err(BinarySyncError::Closed);
        }
        Ok(state
            .docs
            .get(doc_id)
            .map(|active| (active.live.clone(), active.head)))
    }

    pub fn writer_for(&self, doc_id: &str) -> Option<WriterId> {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .docs
            .get(doc_id)
            .map(|active| active.live.writer)
    }

    pub async fn handle_bytes(&self, raw: &[u8]) -> Result<Option<Vec<u8>>, BinarySyncError> {
        let frame = SyncFrame::decode(raw)?;
        self.handle_frame(&frame).await
    }

    pub async fn handle_frame(
        &self,
        frame: &SyncFrame,
    ) -> Result<Option<Vec<u8>>, BinarySyncError> {
        let doc_id = frame.doc_id();
        match frame.message() {
            SyncMessage::SyncStep1(have) => {
                {
                    let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
                    if state.closed {
                        return Err(BinarySyncError::Closed);
                    }
                }
                let have_bytes = (!have.as_bytes().is_empty()).then_some(have.as_bytes());
                let joined = match self
                    .docs
                    .join(&DocId::new(doc_id), self.caller(), have_bytes)
                    .await
                {
                    Ok(joined) => joined,
                    Err(refusal) => {
                        return Ok(Some(error_frame(doc_id, error_code_for_refusal(refusal))?));
                    }
                };
                let reply = match SyncMessage::sync_step_2(
                    joined.live.writer.get(),
                    joined.can_write,
                    joined.head,
                    joined.change,
                )
                .and_then(|msg| SyncFrame::new(doc_id, msg))
                {
                    Ok(frame) => frame.encode(),
                    Err(error) => {
                        self.docs.leave(&joined.live).await;
                        return Err(error.into());
                    }
                };
                let doc_key: Box<str> = doc_id.into();
                let live_id = joined.live.clone();
                let head = joined.head;
                let state_ref = self.state.clone();
                let outbound = self.outbound.clone();
                let outcome = {
                    let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
                    if state.closed {
                        Err(None)
                    } else if !state.docs.contains_key(doc_id) && state.docs.len() >= MAX_JOINED {
                        Err(Some(SyncErrorCode::Full))
                    } else {
                        let cancelled = Arc::new(AtomicBool::new(false));
                        let forwarder = tokio::spawn(forward_binary(
                            doc_key.clone(),
                            live_id.clone(),
                            cancelled.clone(),
                            joined.events,
                            state_ref,
                            outbound,
                        ));
                        let registration =
                            self.lives.register(&self.owner, doc_id, live_id.clone());
                        let prev = state.docs.insert(
                            doc_key,
                            ActiveDoc {
                                live: live_id,
                                head,
                                cancelled,
                                forwarder,
                                _registration: registration,
                            },
                        );
                        if let Some(prev) = &prev {
                            prev.cancelled.store(true, Ordering::Release);
                        }
                        Ok(prev)
                    }
                };
                match outcome {
                    Ok(Some(prev)) => {
                        prev.forwarder.abort();
                        self.docs.leave(&prev.live).await;
                        Ok(Some(reply))
                    }
                    Ok(None) => Ok(Some(reply)),
                    Err(Some(code)) => {
                        self.docs.leave(&joined.live).await;
                        Ok(Some(error_frame(doc_id, code)?))
                    }
                    Err(None) => {
                        self.docs.leave(&joined.live).await;
                        Err(BinarySyncError::Closed)
                    }
                }
            }
            SyncMessage::Update { data, .. } => {
                let Some((live, current_head)) = self.active_for(doc_id)? else {
                    return Ok(Some(error_frame(doc_id, SyncErrorCode::NotJoined)?));
                };
                let piece = Piece {
                    at: 0,
                    data: data.as_bytes(),
                    more: false,
                };
                match self.docs.change(&live, piece).await {
                    Ok(Some(seq)) => {
                        update_head(&self.state, doc_id, &live, seq);
                        Ok(Some(
                            SyncFrame::new(doc_id, SyncMessage::ack(seq))?.encode(),
                        ))
                    }
                    Ok(None) => Ok(Some(
                        SyncFrame::new(doc_id, SyncMessage::ack(current_head))?.encode(),
                    )),
                    Err(refusal) => Ok(Some(error_frame(doc_id, error_code_for_refusal(refusal))?)),
                }
            }
            SyncMessage::Awareness { data, .. } => {
                let Some((live, _)) = self.active_for(doc_id)? else {
                    return Ok(None);
                };
                let payload = (!data.as_bytes().is_empty()).then(|| data.as_bytes().to_vec());
                let _ = self.docs.presence(&live, payload).await;
                Ok(None)
            }
            SyncMessage::Leave => {
                let removed = {
                    let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
                    if state.closed {
                        return Err(BinarySyncError::Closed);
                    }
                    let removed = state.docs.remove(doc_id);
                    if let Some(entry) = &removed {
                        entry.cancelled.store(true, Ordering::Release);
                    }
                    removed
                };
                if let Some(entry) = removed {
                    entry.forwarder.abort();
                    self.docs.leave(&entry.live).await;
                }
                Ok(None)
            }
            SyncMessage::SyncStep2 { .. }
            | SyncMessage::Ack { .. }
            | SyncMessage::PresenceLeft { .. }
            | SyncMessage::Ended { .. }
            | SyncMessage::Error { .. } => Err(BinarySyncError::UnexpectedMessage),
        }
    }

    pub async fn close(&self) {
        let active: Vec<ActiveDoc> = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.closed = true;
            state
                .docs
                .drain()
                .map(|(_, entry)| {
                    entry.cancelled.store(true, Ordering::Release);
                    entry
                })
                .collect()
        };
        for entry in active {
            entry.forwarder.abort();
            self.docs.leave(&entry.live).await;
        }
    }
}

impl Drop for BinarySyncSession {
    fn drop(&mut self) {
        let active: Vec<ActiveDoc> = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.closed = true;
            state
                .docs
                .drain()
                .map(|(_, entry)| {
                    entry.cancelled.store(true, Ordering::Release);
                    entry
                })
                .collect()
        };
        if active.is_empty() {
            return;
        }
        let mut lives = Vec::with_capacity(active.len());
        for entry in active {
            entry.forwarder.abort();
            lives.push(entry.live);
        }
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            let docs = self.docs.clone();
            handle.spawn(async move {
                for live in lives {
                    docs.leave(&live).await;
                }
            });
        }
    }
}

fn update_head(state: &Mutex<SessionState>, doc_id: &str, live_id: &LiveId, seq: u64) {
    let mut guard = state.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(entry) = guard.docs.get_mut(doc_id) {
        if entry.live == *live_id && seq > entry.head {
            entry.head = seq;
        }
    }
}

fn is_still_active(
    state: &Mutex<SessionState>,
    doc_id: &str,
    live_id: &LiveId,
    cancelled: &AtomicBool,
) -> bool {
    if cancelled.load(Ordering::Acquire) {
        return false;
    }
    let guard = state.lock().unwrap_or_else(PoisonError::into_inner);
    !guard.closed
        && guard
            .docs
            .get(doc_id)
            .is_some_and(|entry| entry.live == *live_id)
}

fn remove_active(state: &Mutex<SessionState>, doc_id: &str, live_id: &LiveId) {
    let mut guard = state.lock().unwrap_or_else(PoisonError::into_inner);
    if guard
        .docs
        .get(doc_id)
        .is_some_and(|entry| entry.live == *live_id)
    {
        guard.docs.remove(doc_id);
    }
}

async fn send_ended(
    doc_id: &str,
    live_id: &LiveId,
    cancelled: &Arc<AtomicBool>,
    reason: ConnectionEnd,
    state: &Mutex<SessionState>,
    outbound: &mpsc::Sender<OutboundFrame>,
) {
    let Some(wire_reason) = end_reason_for(reason) else {
        return;
    };
    if !is_still_active(state, doc_id, live_id, cancelled) {
        return;
    }
    let Ok(frame) = SyncFrame::new(doc_id, SyncMessage::ended(wire_reason)) else {
        return;
    };
    let _ = outbound
        .send(OutboundFrame {
            cancelled: cancelled.clone(),
            bytes: frame.encode(),
        })
        .await;
}

async fn forward_binary(
    doc_id: Box<str>,
    live_id: LiveId,
    cancelled: Arc<AtomicBool>,
    mut events: LiveEvents,
    state: Arc<Mutex<SessionState>>,
    outbound: mpsc::Sender<OutboundFrame>,
) {
    let mut end = events.end();
    let mut aware: HashSet<WriterId> = HashSet::new();
    loop {
        let event = tokio::select! {
            biased;
            () = outbound.closed() => break,
            () = end.wait() => {
                if let Some(reason) = end.ended() {
                    send_ended(doc_id.as_ref(), &live_id, &cancelled, reason, &state, &outbound).await;
                }
                break;
            }
            next = events.next() => match next {
                Some(event) => event,
                None => break,
            },
        };
        let encoded = match event {
            LiveEvent::Changed { place, change, .. } => {
                update_head(&state, doc_id.as_ref(), &live_id, place);
                let Ok(message) = SyncMessage::update(place, change.as_ref()) else {
                    break;
                };
                let Ok(frame) = SyncFrame::new(doc_id.as_ref(), message) else {
                    break;
                };
                frame.encode()
            }
            LiveEvent::Presence {
                writer,
                here: true,
                data: Some(data),
                ..
            } => {
                aware.insert(writer);
                let Ok(message) = SyncMessage::awareness(writer.get(), data) else {
                    break;
                };
                let Ok(frame) = SyncFrame::new(doc_id.as_ref(), message) else {
                    break;
                };
                frame.encode()
            }
            LiveEvent::Presence {
                writer,
                here: true,
                data: None,
                ..
            } => {
                if !aware.remove(&writer) {
                    continue;
                }
                let Ok(frame) =
                    SyncFrame::new(doc_id.as_ref(), SyncMessage::presence_left(writer.get()))
                else {
                    break;
                };
                frame.encode()
            }
            LiveEvent::Presence {
                writer,
                here: false,
                ..
            } => {
                aware.remove(&writer);
                let Ok(frame) =
                    SyncFrame::new(doc_id.as_ref(), SyncMessage::presence_left(writer.get()))
                else {
                    break;
                };
                frame.encode()
            }
            LiveEvent::Ended(reason) => {
                send_ended(
                    doc_id.as_ref(),
                    &live_id,
                    &cancelled,
                    reason,
                    &state,
                    &outbound,
                )
                .await;
                break;
            }
        };
        let permit = tokio::select! {
            biased;
            () = end.wait() => {
                if let Some(reason) = end.ended() {
                    send_ended(doc_id.as_ref(), &live_id, &cancelled, reason, &state, &outbound).await;
                }
                break;
            }
            reserved = outbound.reserve() => match reserved {
                Ok(permit) => permit,
                Err(_) => break,
            },
        };
        if end.ended().is_some() || !is_still_active(&state, doc_id.as_ref(), &live_id, &cancelled)
        {
            break;
        }
        permit.send(OutboundFrame {
            cancelled: cancelled.clone(),
            bytes: encoded,
        });
    }
    remove_active(&state, doc_id.as_ref(), &live_id);
}

#[cfg(test)]
#[path = "binary_sync_tests.rs"]
mod tests;
