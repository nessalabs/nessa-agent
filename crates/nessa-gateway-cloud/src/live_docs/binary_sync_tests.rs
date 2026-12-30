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

fn setup_live_docs(initial: &str) -> (Arc<LiveDocs>, MemoryAccess, Arc<MemoryVersions>, DocId) {
    let doc = DocId::new("doc-binary-1");
    let access = MemoryAccess::default();
    for person in ["alice", "bob"] {
        access.allow(&doc, &PersonId::new(person), Some(AccessAsk::Write));
    }
    let versions = Arc::new(MemoryVersions::new(200));
    versions.publish(&doc, initial);
    let docs = Arc::new(LiveDocs::new(DocPorts {
        merge: Arc::new(YrsMerge),
        log: Arc::new(MemoryDocLog::default()),
        versions: versions.clone(),
        access: Arc::new(access.clone()),
        clock: Arc::new(ManualClock::default()),
        document_bytes: 1024 * 1024,
    }));
    (docs, access, versions, doc)
}

#[tokio::test]
async fn binary_sync_session_exchanges_metadata_updates_awareness_and_sends_ended_on_revocation() {
    let (docs, access, _, doc) = setup_live_docs("hello");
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

    let bob_received = nessa_timer::clock::timeout(Duration::from_secs(2), bob_rx.recv())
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
    let bob_awareness = nessa_timer::clock::timeout(Duration::from_secs(2), bob_rx.recv())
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
    let bob_left = nessa_timer::clock::timeout(Duration::from_secs(2), bob_rx.recv())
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

    let bob_ended = nessa_timer::clock::timeout(Duration::from_secs(2), bob_rx.recv())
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
    let (docs, access, _, doc) = setup_live_docs("x");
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
    let step2 = SyncFrame::decode(&session.handle_bytes(&join).await.unwrap().unwrap()).unwrap();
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

#[tokio::test]
async fn rejoin_discards_stale_queued_ended_frame_from_earlier_generation() {
    let (docs, _, versions, doc) = setup_live_docs("v1");
    let doc_str = doc.as_str();
    let (alice, mut alice_rx) = BinarySyncSession::connect(docs.clone(), owner("alice"));
    let (bob, _bob_rx) = BinarySyncSession::connect(docs.clone(), owner("bob"));

    let join_frame = SyncFrame::new(doc_str, SyncMessage::sync_step_1([]).unwrap())
        .unwrap()
        .encode();
    let first_reply = alice.handle_bytes(&join_frame).await.unwrap().unwrap();
    let first_writer = match SyncFrame::decode(&first_reply).unwrap().message() {
        SyncMessage::SyncStep2 { writer, .. } => *writer,
        other => panic!("expected SyncStep2, got {other:?}"),
    };

    let first_cancelled = alice
        .state
        .lock()
        .unwrap()
        .docs
        .get(doc_str)
        .unwrap()
        .cancelled
        .clone();
    let stale_ended = SyncFrame::new(doc_str, SyncMessage::ended(SyncEndReason::Reload))
        .unwrap()
        .encode();
    alice
        .outbound
        .send(OutboundFrame {
            cancelled: first_cancelled,
            bytes: stale_ended,
        })
        .await
        .unwrap();

    versions.publish(&doc, "v2");
    let second_reply = alice.handle_bytes(&join_frame).await.unwrap().unwrap();
    let second_writer = match SyncFrame::decode(&second_reply).unwrap().message() {
        SyncMessage::SyncStep2 { writer, .. } => *writer,
        other => panic!("expected SyncStep2, got {other:?}"),
    };
    assert_ne!(second_writer, first_writer);
    tokio::task::yield_now().await;

    let bob_reply = bob.handle_bytes(&join_frame).await.unwrap().unwrap();
    let bob_state = match SyncFrame::decode(&bob_reply).unwrap().message() {
        SyncMessage::SyncStep2 { state, .. } => state.as_bytes().to_vec(),
        other => panic!("expected SyncStep2, got {other:?}"),
    };
    let mut bob_doc = YrsMerge.open(bob.writer_for(doc_str).unwrap()).unwrap();
    bob_doc.merge(&bob_state).unwrap();
    let delta = bob_doc
        .splice(&[Splice {
            at: 2,
            delete: 0,
            insert: "!".into(),
        }])
        .unwrap()
        .unwrap();
    let update = SyncFrame::new(doc_str, SyncMessage::update(0, delta).unwrap())
        .unwrap()
        .encode();
    let _ = bob.handle_bytes(&update).await.unwrap().unwrap();

    let next_raw = nessa_timer::clock::timeout(Duration::from_secs(2), alice_rx.recv())
        .await
        .unwrap()
        .unwrap();
    let next = SyncFrame::decode(&next_raw).unwrap();
    assert!(
        matches!(next.message(), SyncMessage::Update { .. }),
        "stale Ended(Reload) must be discarded; got {:?}",
        next.message()
    );

    alice.close().await;
    bob.close().await;
}

#[tokio::test]
async fn failed_rejoin_preserves_active_subscription_and_unknown_leaves_stay_bounded() {
    let (docs, _, _, doc) = setup_live_docs("hello");
    let doc_str = doc.as_str();
    let (alice, mut alice_rx) = BinarySyncSession::connect(docs.clone(), owner("alice"));
    let (bob, _bob_rx) = BinarySyncSession::connect(docs.clone(), owner("bob"));

    for i in 0..50 {
        let leave = SyncFrame::new(format!("unknown-{i}"), SyncMessage::leave())
            .unwrap()
            .encode();
        assert_eq!(alice.handle_bytes(&leave).await.unwrap(), None);
    }
    assert!(alice.state.lock().unwrap().docs.is_empty());

    let join = SyncFrame::new(doc_str, SyncMessage::sync_step_1([]).unwrap())
        .unwrap()
        .encode();
    let _ = alice.handle_bytes(&join).await.unwrap().unwrap();
    let bob_reply = bob.handle_bytes(&join).await.unwrap().unwrap();
    let bob_state = match SyncFrame::decode(&bob_reply).unwrap().message() {
        SyncMessage::SyncStep2 { state, .. } => state.as_bytes().to_vec(),
        other => panic!("expected SyncStep2, got {other:?}"),
    };

    let bad_rejoin = SyncFrame::new(
        doc_str,
        SyncMessage::sync_step_1(vec![0xff, 0xff, 0xff]).unwrap(),
    )
    .unwrap()
    .encode();
    let err_raw = alice.handle_bytes(&bad_rejoin).await.unwrap().unwrap();
    assert_eq!(
        SyncFrame::decode(&err_raw).unwrap().message(),
        &SyncMessage::error(SyncErrorCode::InvalidChange)
    );

    let mut bob_doc = YrsMerge.open(bob.writer_for(doc_str).unwrap()).unwrap();
    bob_doc.merge(&bob_state).unwrap();
    let delta = bob_doc
        .splice(&[Splice {
            at: 5,
            delete: 0,
            insert: "!".into(),
        }])
        .unwrap()
        .unwrap();
    let update = SyncFrame::new(doc_str, SyncMessage::update(0, delta).unwrap())
        .unwrap()
        .encode();
    let _ = bob.handle_bytes(&update).await.unwrap().unwrap();

    let next_raw = nessa_timer::clock::timeout(Duration::from_secs(2), alice_rx.recv())
        .await
        .unwrap()
        .unwrap();
    let next = SyncFrame::decode(&next_raw).unwrap();
    assert!(matches!(next.message(), SyncMessage::Update { .. }));

    alice.close().await;
    bob.close().await;
}
