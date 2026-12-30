use super::desk::DocOwner;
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
    sync::{Arc, Mutex, PoisonError},
};
use tokio::{sync::mpsc, task::JoinHandle};

const BINARY_LANE: usize = 256;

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
    forwarder: JoinHandle<()>,
}

#[derive(Default)]
struct SessionState {
    closed: bool,
    docs: HashMap<Box<str>, ActiveDoc>,
}

pub struct BinarySyncSession {
    docs: Arc<LiveDocs>,
    owner: DocOwner,
    state: Arc<Mutex<SessionState>>,
    outbound: mpsc::Sender<Vec<u8>>,
}

impl BinarySyncSession {
    pub fn connect(docs: Arc<LiveDocs>, owner: DocOwner) -> (Self, mpsc::Receiver<Vec<u8>>) {
        let (outbound, rx) = mpsc::channel(BINARY_LANE);
        let session = Self {
            docs,
            owner,
            state: Arc::new(Mutex::new(SessionState::default())),
            outbound,
        };
        (session, rx)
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
                        let forwarder = tokio::spawn(forward_binary(
                            doc_key.clone(),
                            live_id.clone(),
                            joined.events,
                            state_ref,
                            outbound,
                        ));
                        let prev = state.docs.insert(
                            doc_key,
                            ActiveDoc {
                                live: live_id,
                                head,
                                forwarder,
                            },
                        );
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
                    state.docs.remove(doc_id)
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
            state.docs.drain().map(|(_, entry)| entry).collect()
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
            state.docs.drain().map(|(_, entry)| entry).collect()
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

fn is_still_active(state: &Mutex<SessionState>, doc_id: &str, live_id: &LiveId) -> bool {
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
    reason: ConnectionEnd,
    state: &Mutex<SessionState>,
    outbound: &mpsc::Sender<Vec<u8>>,
) {
    let Some(wire_reason) = end_reason_for(reason) else {
        return;
    };
    if !is_still_active(state, doc_id, live_id) {
        return;
    }
    let Ok(frame) = SyncFrame::new(doc_id, SyncMessage::ended(wire_reason)) else {
        return;
    };
    let _ = outbound.send(frame.encode()).await;
}

async fn forward_binary(
    doc_id: Box<str>,
    live_id: LiveId,
    mut events: LiveEvents,
    state: Arc<Mutex<SessionState>>,
    outbound: mpsc::Sender<Vec<u8>>,
) {
    let mut end = events.end();
    let mut aware: HashSet<WriterId> = HashSet::new();
    loop {
        let event = tokio::select! {
            biased;
            () = outbound.closed() => break,
            () = end.wait() => {
                if let Some(reason) = end.ended() {
                    send_ended(doc_id.as_ref(), &live_id, reason, &state, &outbound).await;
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
                send_ended(doc_id.as_ref(), &live_id, reason, &state, &outbound).await;
                break;
            }
        };
        let permit = tokio::select! {
            biased;
            () = end.wait() => {
                if let Some(reason) = end.ended() {
                    send_ended(doc_id.as_ref(), &live_id, reason, &state, &outbound).await;
                }
                break;
            }
            reserved = outbound.reserve() => match reserved {
                Ok(permit) => permit,
                Err(_) => break,
            },
        };
        if end.ended().is_some() || !is_still_active(&state, doc_id.as_ref(), &live_id) {
            break;
        }
        permit.send(encoded);
    }
    remove_active(&state, doc_id.as_ref(), &live_id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_auth_ports::domain::{AppNamespace, OrganizationId, PrincipalId};
    use nessa_docs::{
        application::{AccessAsk, DocMerge, DocPorts},
        infrastructure::YrsMerge,
        stand_ins::{ManualClock, MemoryAccess, MemoryDocLog, MemoryVersions},
    };
    use nessa_docs_core::edits::Splice;
    use std::time::Duration;

    fn owner(person: &str) -> DocOwner {
        DocOwner {
            organization: OrganizationId::new("org").unwrap(),
            principal: PrincipalId::new(person).unwrap(),
            app: AppNamespace::DEFAULT,
            surface: "desktop".into(),
        }
    }

    fn setup_live_docs(initial: &str) -> (Arc<LiveDocs>, MemoryAccess, DocId) {
        let doc = DocId::new("doc-binary-1");
        let access = MemoryAccess::default();
        for person in ["alice", "bob"] {
            access.allow(&doc, &PersonId::new(person), Some(AccessAsk::Write));
        }
        let versions = MemoryVersions::new(200);
        versions.publish(&doc, initial);
        let docs = Arc::new(LiveDocs::new(DocPorts {
            merge: Arc::new(YrsMerge),
            log: Arc::new(MemoryDocLog::default()),
            versions: Arc::new(versions),
            access: Arc::new(access.clone()),
            clock: Arc::new(ManualClock::default()),
            document_bytes: 1024 * 1024,
        }));
        (docs, access, doc)
    }

    #[tokio::test]
    async fn binary_sync_session_exchanges_metadata_updates_awareness_and_sends_ended_on_revocation(
    ) {
        let (docs, access, doc) = setup_live_docs("hello");
        let doc_str = doc.as_str();

        let (alice, alice_rx) = BinarySyncSession::connect(docs.clone(), owner("alice"));
        let (bob, mut bob_rx) = BinarySyncSession::connect(docs.clone(), owner("bob"));

        let join_frame = SyncFrame::new(doc_str, SyncMessage::sync_step_1([]).unwrap())
            .unwrap()
            .encode();
        let alice_step2 = alice.handle_bytes(&join_frame).await.unwrap().unwrap();
        let alice_step2 = SyncFrame::decode(&alice_step2).unwrap();
        assert_eq!(alice_step2.doc_id(), doc_str);
        let (alice_writer_wire, alice_can_write, alice_init_bytes) = match alice_step2.message() {
            SyncMessage::SyncStep2 {
                writer,
                can_write,
                state,
                ..
            } => (*writer, *can_write, state.as_bytes().to_vec()),
            other => panic!("expected SyncStep2, got {other:?}"),
        };
        assert!(alice_can_write);
        assert_eq!(alice_writer_wire, alice.writer_for(doc_str).unwrap().get());
        assert_ne!(alice_writer_wire, 0);

        let bob_step2 = bob.handle_bytes(&join_frame).await.unwrap().unwrap();
        let bob_step2 = SyncFrame::decode(&bob_step2).unwrap();
        let (bob_writer_wire, bob_init_bytes) = match bob_step2.message() {
            SyncMessage::SyncStep2 { writer, state, .. } => (*writer, state.as_bytes().to_vec()),
            other => panic!("expected SyncStep2, got {other:?}"),
        };
        assert_ne!(bob_writer_wire, alice_writer_wire);

        let alice_writer = alice.writer_for(doc_str).unwrap();
        let mut alice_doc = YrsMerge.open(alice_writer).unwrap();
        alice_doc.merge(&alice_init_bytes).unwrap();
        assert_eq!(alice_doc.text(), "hello");

        let mut bob_doc = YrsMerge.open(bob.writer_for(doc_str).unwrap()).unwrap();
        bob_doc.merge(&bob_init_bytes).unwrap();
        assert_eq!(bob_doc.text(), "hello");

        let delta = alice_doc
            .splice(&[Splice {
                at: 5,
                delete: 0,
                insert: " world".into(),
            }])
            .unwrap()
            .unwrap();
        let update_frame = SyncFrame::new(doc_str, SyncMessage::update(0, delta.clone()).unwrap())
            .unwrap()
            .encode();
        let ack_raw = alice.handle_bytes(&update_frame).await.unwrap().unwrap();
        let ack = SyncFrame::decode(&ack_raw).unwrap();
        let first_seq = match ack.message() {
            SyncMessage::Ack { seq } => *seq,
            other => panic!("expected Ack, got {other:?}"),
        };
        assert!(first_seq >= 1);

        let dup_ack_raw = alice.handle_bytes(&update_frame).await.unwrap().unwrap();
        let dup_ack = SyncFrame::decode(&dup_ack_raw).unwrap();
        assert_eq!(dup_ack.message(), &SyncMessage::ack(first_seq));

        let bob_received = tokio::time::timeout(Duration::from_secs(2), bob_rx.recv())
            .await
            .unwrap()
            .unwrap();
        let bob_frame = SyncFrame::decode(&bob_received).unwrap();
        match bob_frame.message() {
            SyncMessage::Update { seq, data } => {
                assert_eq!(*seq, first_seq);
                bob_doc.merge(data.as_bytes()).unwrap();
            }
            other => panic!("expected Update for bob, got {other:?}"),
        }
        assert_eq!(bob_doc.text(), "hello world");

        let awareness_frame = SyncFrame::new(
            doc_str,
            SyncMessage::awareness(0, b"cursor:5".to_vec()).unwrap(),
        )
        .unwrap()
        .encode();
        assert_eq!(alice.handle_bytes(&awareness_frame).await.unwrap(), None);
        let bob_awareness = tokio::time::timeout(Duration::from_secs(2), bob_rx.recv())
            .await
            .unwrap()
            .unwrap();
        let bob_awareness = SyncFrame::decode(&bob_awareness).unwrap();
        assert_eq!(
            bob_awareness.message(),
            &SyncMessage::awareness(alice_writer.get(), b"cursor:5".to_vec()).unwrap()
        );

        let clear_awareness = SyncFrame::new(doc_str, SyncMessage::awareness(0, []).unwrap())
            .unwrap()
            .encode();
        assert_eq!(alice.handle_bytes(&clear_awareness).await.unwrap(), None);
        let bob_left = tokio::time::timeout(Duration::from_secs(2), bob_rx.recv())
            .await
            .unwrap()
            .unwrap();
        let bob_left = SyncFrame::decode(&bob_left).unwrap();
        assert_eq!(
            bob_left.message(),
            &SyncMessage::presence_left(alice_writer.get())
        );

        access.allow(&doc, &PersonId::new("bob"), None);
        docs.access_changed(Some(&doc), Some(&PersonId::new("bob")))
            .await;

        let bob_ended = tokio::time::timeout(Duration::from_secs(2), bob_rx.recv())
            .await
            .unwrap()
            .unwrap();
        let bob_ended = SyncFrame::decode(&bob_ended).unwrap();
        assert_eq!(
            bob_ended.message(),
            &SyncMessage::ended(SyncEndReason::AccessEnded)
        );

        alice.close().await;
        assert_eq!(
            alice.handle_bytes(&join_frame).await,
            Err(BinarySyncError::Closed)
        );
        bob.close().await;
        drop(alice_rx);
    }

    #[tokio::test]
    async fn binary_sync_session_returns_per_doc_errors_and_releases_slots_on_leave() {
        let (docs, access, doc) = setup_live_docs("x");
        access.allow(&doc, &PersonId::new("bob"), Some(AccessAsk::Read));
        let (session, _rx) = BinarySyncSession::connect(docs, owner("bob"));

        let update = SyncFrame::new(
            doc.as_str(),
            SyncMessage::update(0, b"123".to_vec()).unwrap(),
        )
        .unwrap()
        .encode();
        let err_raw = session.handle_bytes(&update).await.unwrap().unwrap();
        assert_eq!(
            SyncFrame::decode(&err_raw).unwrap().message(),
            &SyncMessage::error(SyncErrorCode::NotJoined)
        );

        let unjoined_awareness = SyncFrame::new(
            doc.as_str(),
            SyncMessage::awareness(0, b"cursor".to_vec()).unwrap(),
        )
        .unwrap()
        .encode();
        assert_eq!(
            session.handle_bytes(&unjoined_awareness).await.unwrap(),
            None
        );

        let join = SyncFrame::new(doc.as_str(), SyncMessage::sync_step_1([]).unwrap())
            .unwrap()
            .encode();
        let step2 =
            SyncFrame::decode(&session.handle_bytes(&join).await.unwrap().unwrap()).unwrap();
        assert!(matches!(
            step2.message(),
            SyncMessage::SyncStep2 {
                can_write: false,
                ..
            }
        ));
        assert!(session.writer_for(doc.as_str()).is_some());

        let leave = SyncFrame::new(doc.as_str(), SyncMessage::leave())
            .unwrap()
            .encode();
        assert_eq!(session.handle_bytes(&leave).await.unwrap(), None);
        assert!(session.writer_for(doc.as_str()).is_none());

        let ack = SyncFrame::new(doc.as_str(), SyncMessage::ack(1))
            .unwrap()
            .encode();
        assert_eq!(
            session.handle_bytes(&ack).await,
            Err(BinarySyncError::UnexpectedMessage)
        );

        let left = SyncFrame::new(doc.as_str(), SyncMessage::presence_left(1))
            .unwrap()
            .encode();
        assert_eq!(
            session.handle_bytes(&left).await,
            Err(BinarySyncError::UnexpectedMessage)
        );

        assert!(matches!(
            session.handle_bytes(&[99, 0]).await,
            Err(BinarySyncError::Frame(_))
        ));
    }
}
