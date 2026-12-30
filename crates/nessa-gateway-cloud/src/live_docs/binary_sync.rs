use super::desk::DocOwner;
use nessa_docs::{
    application::{LiveDocs, LiveEvent, LiveEvents, LiveId, Piece},
    domain::{Author, AuthorKind, Caller, DocId, DocRefusal, PersonId, WriterId},
};
use nessa_docs_core::{
    admission::MAX_JOINED,
    binary_sync::{FrameError, SyncFrame, SyncMessage},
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
    Doc(DocRefusal),
    NotJoined,
    Closed,
    UnexpectedMessage,
}

impl From<FrameError> for BinarySyncError {
    fn from(error: FrameError) -> Self {
        Self::Frame(error)
    }
}

impl From<DocRefusal> for BinarySyncError {
    fn from(error: DocRefusal) -> Self {
        Self::Doc(error)
    }
}

struct ActiveDoc {
    live: LiveId,
    forwarder: JoinHandle<()>,
}

#[derive(Default)]
struct SessionState {
    closed: bool,
    in_flight: usize,
    docs: HashMap<Box<str>, ActiveDoc>,
}

struct InFlightJoinGuard<'a> {
    state: &'a Mutex<SessionState>,
    reserved: bool,
}

impl InFlightJoinGuard<'_> {
    fn release(&mut self, state: &mut SessionState) {
        if self.reserved {
            self.reserved = false;
            state.in_flight = state.in_flight.saturating_sub(1);
        }
    }
}

impl Drop for InFlightJoinGuard<'_> {
    fn drop(&mut self) {
        if self.reserved {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.in_flight = state.in_flight.saturating_sub(1);
        }
    }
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

    fn live_for(&self, doc_id: &str) -> Result<LiveId, BinarySyncError> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.closed {
            return Err(BinarySyncError::Closed);
        }
        state
            .docs
            .get(doc_id)
            .map(|active| active.live.clone())
            .ok_or(BinarySyncError::NotJoined)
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
        let doc_id = frame.doc_id();
        match frame.message() {
            SyncMessage::SyncStep1(have) => {
                let mut guard = {
                    let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
                    if state.closed {
                        return Err(BinarySyncError::Closed);
                    }
                    if state.docs.contains_key(doc_id) {
                        InFlightJoinGuard {
                            state: &self.state,
                            reserved: false,
                        }
                    } else if state.docs.len() + state.in_flight >= MAX_JOINED {
                        return Err(BinarySyncError::Doc(DocRefusal::Full));
                    } else {
                        state.in_flight += 1;
                        InFlightJoinGuard {
                            state: &self.state,
                            reserved: true,
                        }
                    }
                };
                let have_bytes = (!have.as_bytes().is_empty()).then_some(have.as_bytes());
                let joined = self
                    .docs
                    .join(&DocId::new(doc_id), self.caller(), have_bytes)
                    .await?;
                let reply = match SyncMessage::sync_step_2(joined.change)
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
                let state_ref = self.state.clone();
                let outbound = self.outbound.clone();
                let outcome = {
                    let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
                    guard.release(&mut state);
                    if state.closed {
                        Err(BinarySyncError::Closed)
                    } else if !state.docs.contains_key(doc_id)
                        && state.docs.len() + state.in_flight >= MAX_JOINED
                    {
                        Err(BinarySyncError::Doc(DocRefusal::Full))
                    } else {
                        let forwarder = tokio::spawn(forward_binary(
                            doc_key.clone(),
                            live_id.clone(),
                            joined.events,
                            self.docs.clone(),
                            state_ref,
                            outbound,
                        ));
                        let prev = state.docs.insert(
                            doc_key,
                            ActiveDoc {
                                live: live_id,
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
                    Err(error) => {
                        self.docs.leave(&joined.live).await;
                        Err(error)
                    }
                }
            }
            SyncMessage::Update(bytes) => {
                let live = self.live_for(doc_id)?;
                let piece = Piece {
                    at: 0,
                    data: bytes.as_bytes(),
                    more: false,
                };
                let seq = self.docs.change(&live, piece).await?;
                match seq {
                    Some(seq) => Ok(Some(
                        SyncFrame::new(doc_id, SyncMessage::ack(seq))?.encode(),
                    )),
                    None => Ok(None),
                }
            }
            SyncMessage::Awareness(bytes) => {
                let live = self.live_for(doc_id)?;
                let data = (!bytes.as_bytes().is_empty()).then(|| bytes.as_bytes().to_vec());
                self.docs.presence(&live, data).await?;
                Ok(None)
            }
            SyncMessage::SyncStep2(_)
            | SyncMessage::Ack { .. }
            | SyncMessage::PresenceLeft { .. } => Err(BinarySyncError::UnexpectedMessage),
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

async fn forward_binary(
    doc_id: Box<str>,
    live_id: LiveId,
    mut events: LiveEvents,
    docs: Arc<LiveDocs>,
    state: Arc<Mutex<SessionState>>,
    outbound: mpsc::Sender<Vec<u8>>,
) {
    let mut end = events.end();
    let mut aware: HashSet<WriterId> = HashSet::new();
    loop {
        let event = tokio::select! {
            biased;
            () = outbound.closed() => break,
            () = end.wait() => break,
            next = events.next() => match next {
                Some(event) => event,
                None => break,
            },
        };
        let encoded = match event {
            LiveEvent::Changed { change, .. } => {
                let Ok(message) = SyncMessage::update(change.as_ref()) else {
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
                let Ok(message) = SyncMessage::awareness(data) else {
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
            LiveEvent::Ended(_) => break,
        };
        let permit = tokio::select! {
            biased;
            () = end.wait() => break,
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
    docs.leave(&live_id).await;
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
    async fn binary_sync_session_exchanges_state_updates_awareness_and_cuts_off_on_revocation() {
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
        let alice_init_bytes = match alice_step2.message() {
            SyncMessage::SyncStep2(payload) => payload.as_bytes().to_vec(),
            other => panic!("expected SyncStep2, got {other:?}"),
        };

        let bob_step2 = bob.handle_bytes(&join_frame).await.unwrap().unwrap();
        let bob_step2 = SyncFrame::decode(&bob_step2).unwrap();
        let bob_init_bytes = match bob_step2.message() {
            SyncMessage::SyncStep2(payload) => payload.as_bytes().to_vec(),
            other => panic!("expected SyncStep2, got {other:?}"),
        };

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
        let update_frame = SyncFrame::new(doc_str, SyncMessage::update(delta).unwrap())
            .unwrap()
            .encode();
        let ack_raw = alice.handle_bytes(&update_frame).await.unwrap().unwrap();
        let ack = SyncFrame::decode(&ack_raw).unwrap();
        assert!(matches!(ack.message(), SyncMessage::Ack { seq } if *seq >= 1));

        let bob_received = tokio::time::timeout(Duration::from_secs(2), bob_rx.recv())
            .await
            .unwrap()
            .unwrap();
        let bob_frame = SyncFrame::decode(&bob_received).unwrap();
        match bob_frame.message() {
            SyncMessage::Update(payload) => {
                bob_doc.merge(payload.as_bytes()).unwrap();
            }
            other => panic!("expected Update for bob, got {other:?}"),
        }
        assert_eq!(bob_doc.text(), "hello world");

        let awareness_frame = SyncFrame::new(
            doc_str,
            SyncMessage::awareness(b"cursor:5".to_vec()).unwrap(),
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
            &SyncMessage::awareness(b"cursor:5".to_vec()).unwrap()
        );

        let clear_awareness = SyncFrame::new(doc_str, SyncMessage::awareness([]).unwrap())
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

        let delta2 = alice_doc
            .splice(&[Splice {
                at: 11,
                delete: 0,
                insert: "!".into(),
            }])
            .unwrap()
            .unwrap();
        let update2 = SyncFrame::new(doc_str, SyncMessage::update(delta2).unwrap())
            .unwrap()
            .encode();
        let _ = alice.handle_bytes(&update2).await.unwrap();

        assert!(
            tokio::time::timeout(Duration::from_millis(100), bob_rx.recv())
                .await
                .is_err()
                || bob_rx.try_recv().is_err()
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
    async fn binary_sync_session_rejects_unjoined_and_server_only_frames() {
        let (docs, _, doc) = setup_live_docs("x");
        let (session, _rx) = BinarySyncSession::connect(docs, owner("alice"));

        let update = SyncFrame::new(doc.as_str(), SyncMessage::update(b"123".to_vec()).unwrap())
            .unwrap()
            .encode();
        assert_eq!(
            session.handle_bytes(&update).await,
            Err(BinarySyncError::NotJoined)
        );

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

    #[tokio::test]
    async fn forward_binary_leaves_live_docs_when_outbound_closes() {
        let (docs, _, doc) = setup_live_docs("hello");
        let join_frame = SyncFrame::new(doc.as_str(), SyncMessage::sync_step_1([]).unwrap())
            .unwrap()
            .encode();

        let mut kept_sessions = Vec::new();
        for _ in 0..70 {
            let (session, rx) = BinarySyncSession::connect(docs.clone(), owner("alice"));
            session.handle_bytes(&join_frame).await.unwrap().unwrap();
            drop(rx);
            for _ in 0..50 {
                if session.writer_for(doc.as_str()).is_none() {
                    break;
                }
                tokio::task::yield_now().await;
            }
            assert!(
                session.writer_for(doc.as_str()).is_none(),
                "forward_binary should remove the doc once outbound closes"
            );
            kept_sessions.push(session);
        }
        for session in kept_sessions {
            session.close().await;
        }
    }

    #[tokio::test]
    async fn sync_step_1_enforces_max_joined_before_calling_live_docs_join() {
        let access = MemoryAccess::default();
        let versions = MemoryVersions::new(200);
        for index in 0..MAX_JOINED {
            let doc = DocId::new(format!("doc-cap-{index}"));
            access.allow(&doc, &PersonId::new("alice"), Some(AccessAsk::Write));
            versions.publish(&doc, "ok");
        }
        let docs = Arc::new(LiveDocs::new(DocPorts {
            merge: Arc::new(YrsMerge),
            log: Arc::new(MemoryDocLog::default()),
            versions: Arc::new(versions),
            access: Arc::new(access),
            clock: Arc::new(ManualClock::default()),
            document_bytes: 1024 * 1024,
        }));
        let (session, _rx) = BinarySyncSession::connect(docs, owner("alice"));

        for index in 0..MAX_JOINED {
            let frame = SyncFrame::new(
                format!("doc-cap-{index}"),
                SyncMessage::sync_step_1([]).unwrap(),
            )
            .unwrap()
            .encode();
            session.handle_bytes(&frame).await.unwrap().unwrap();
        }

        // An unauthorized doc would return DocRefusal::NotAllowed if LiveDocs::join were called.
        // Checking MAX_JOINED up front must return DocRefusal::Full before reaching LiveDocs::join.
        let denied_doc = SyncFrame::new("doc-not-allowed", SyncMessage::sync_step_1([]).unwrap())
            .unwrap()
            .encode();
        assert_eq!(
            session.handle_bytes(&denied_doc).await,
            Err(BinarySyncError::Doc(DocRefusal::Full))
        );

        // Re-joining an already joined document at capacity remains allowed.
        let rejoin = SyncFrame::new("doc-cap-0", SyncMessage::sync_step_1([]).unwrap())
            .unwrap()
            .encode();
        assert!(session.handle_bytes(&rejoin).await.unwrap().is_some());

        session.close().await;
    }
}
