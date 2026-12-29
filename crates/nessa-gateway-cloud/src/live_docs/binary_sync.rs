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
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};
use tokio::sync::mpsc;

const BINARY_LANE: usize = 256;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BinarySyncError {
    Frame(FrameError),
    Doc(DocRefusal),
    NotJoined,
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

pub struct BinarySyncSession {
    docs: Arc<LiveDocs>,
    owner: DocOwner,
    joined: Arc<Mutex<HashMap<Box<str>, LiveId>>>,
    outbound: mpsc::Sender<Vec<u8>>,
}

impl BinarySyncSession {
    pub fn connect(docs: Arc<LiveDocs>, owner: DocOwner) -> (Self, mpsc::Receiver<Vec<u8>>) {
        let (outbound, rx) = mpsc::channel(BINARY_LANE);
        let session = Self {
            docs,
            owner,
            joined: Arc::new(Mutex::new(HashMap::new())),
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
        self.joined
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(doc_id)
            .cloned()
            .ok_or(BinarySyncError::NotJoined)
    }

    pub fn writer_for(&self, doc_id: &str) -> Option<WriterId> {
        self.joined
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(doc_id)
            .map(|live| live.writer)
    }

    pub async fn handle_bytes(&self, raw: &[u8]) -> Result<Option<Vec<u8>>, BinarySyncError> {
        let frame = SyncFrame::decode(raw)?;
        let doc_id = frame.doc_id();
        match frame.message() {
            SyncMessage::SyncStep1(have) => {
                let have_bytes = (!have.as_bytes().is_empty()).then_some(have.as_bytes());
                let joined = self
                    .docs
                    .join(&DocId::new(doc_id), self.caller(), have_bytes)
                    .await?;
                let inserted = {
                    let mut map = self.joined.lock().unwrap_or_else(PoisonError::into_inner);
                    if !map.contains_key(doc_id) && map.len() >= MAX_JOINED {
                        None
                    } else {
                        Some(map.insert(doc_id.into(), joined.live.clone()))
                    }
                };
                let Some(previous) = inserted else {
                    self.docs.leave(&joined.live).await;
                    return Err(BinarySyncError::Doc(DocRefusal::Full));
                };
                if let Some(prev) = previous {
                    self.docs.leave(&prev).await;
                }
                let reply = SyncFrame::new(doc_id, SyncMessage::sync_step_2(joined.change)?)?;
                let doc_key: Box<str> = doc_id.into();
                let live_id = joined.live.clone();
                let joined_map = self.joined.clone();
                let outbound = self.outbound.clone();
                tokio::spawn(forward_binary(
                    doc_key,
                    live_id,
                    joined.events,
                    joined_map,
                    outbound,
                ));
                Ok(Some(reply.encode()))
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
            SyncMessage::SyncStep2(_) | SyncMessage::Ack { .. } => {
                Err(BinarySyncError::UnexpectedMessage)
            }
        }
    }

    pub async fn close(&self) {
        let lives: Vec<LiveId> = {
            let mut map = self.joined.lock().unwrap_or_else(PoisonError::into_inner);
            map.drain().map(|(_, live)| live).collect()
        };
        for live in lives {
            self.docs.leave(&live).await;
        }
    }
}

async fn forward_binary(
    doc_id: Box<str>,
    live_id: LiveId,
    mut events: LiveEvents,
    joined: Arc<Mutex<HashMap<Box<str>, LiveId>>>,
    outbound: mpsc::Sender<Vec<u8>>,
) {
    let end = events.end();
    while let Some(event) = events.next().await {
        match event {
            LiveEvent::Changed { change, .. } => {
                if end.ended().is_some() {
                    break;
                }
                let Ok(message) = SyncMessage::update(change.as_ref()) else {
                    continue;
                };
                let Ok(frame) = SyncFrame::new(doc_id.as_ref(), message) else {
                    continue;
                };
                if outbound.send(frame.encode()).await.is_err() {
                    break;
                }
            }
            LiveEvent::Presence {
                data: Some(data), ..
            } => {
                if end.ended().is_some() {
                    break;
                }
                let Ok(message) = SyncMessage::awareness(data) else {
                    continue;
                };
                let Ok(frame) = SyncFrame::new(doc_id.as_ref(), message) else {
                    continue;
                };
                if outbound.send(frame.encode()).await.is_err() {
                    break;
                }
            }
            LiveEvent::Presence { data: None, .. } => {}
            LiveEvent::Ended(_) => {
                let mut map = joined.lock().unwrap_or_else(PoisonError::into_inner);
                if map.get(doc_id.as_ref()) == Some(&live_id) {
                    map.remove(doc_id.as_ref());
                }
                break;
            }
        }
    }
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

        let mut alice_doc = YrsMerge.open(alice.writer_for(doc_str).unwrap()).unwrap();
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

        assert!(matches!(
            session.handle_bytes(&[99, 0]).await,
            Err(BinarySyncError::Frame(_))
        ));
    }
}
