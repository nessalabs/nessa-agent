use super::*;
use crate::live_docs::{DocHub, TypingKeys};
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_docs::application::{AccessAsk, DocMerge, DocPorts, LiveDocs};
use nessa_docs::domain::{DocId, PersonId, WriterId};
use nessa_docs::infrastructure::YrsMerge;
use nessa_docs::stand_ins::{ManualClock, MemoryAccess, MemoryDocLog, MemoryVersions};
use nessa_docs_core::edits::Splice;

const ARTIFACT: &str = "00000000000000000000000000000001";

async fn told(peer: &mut TestPeer) -> Value {
    let Message::Text(text) = peer.message().await else {
        panic!("a frame expected")
    };
    serde_json::from_str(&text).unwrap()
}

async fn answer(peer: &mut TestPeer, method: &str, params: Value) -> Value {
    let frame = json!({"type": "req", "id": method, "method": method, "params": params});
    let sent = Ok(Message::Text(frame.to_string().into()));
    peer.input.send(sent).unwrap();
    loop {
        let frame = told(peer).await;
        if frame["id"] == method {
            return frame;
        }
    }
}

async fn event(peer: &mut TestPeer, name: &str) -> Value {
    loop {
        let mut frame = told(peer).await;
        if frame["event"] == name {
            return frame["payload"].take();
        }
    }
}

#[tokio::test]
async fn spec_livedoc_014_over_the_socket() {
    let (state, authority) = fixture(MembershipRole::Member);
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Member,
        MembershipStatus::Active,
        &["conversation.read", "conversation.write"],
    );
    let session = authenticate(&state).await;
    let doc = DocId::new(ARTIFACT);
    let versions = MemoryVersions::new(200);
    versions.publish(&doc, "plan");
    let access = MemoryAccess::default();
    let person = PersonId::new(session.context().principal_id().as_str());
    access.allow(&doc, &person, Some(AccessAsk::Write));
    let docs = Arc::new(LiveDocs::new(DocPorts {
        merge: Arc::new(YrsMerge),
        log: Arc::new(MemoryDocLog::default()),
        versions: Arc::new(versions),
        access: Arc::new(access),
        clock: Arc::new(ManualClock::default()),
        document_bytes: 1 << 20,
    }));
    let state = state.with_live_docs(
        DocHub::new(docs, None).with_typing_keys(TypingKeys::new(b"root")),
    );
    let connect = || {
        let (socket, peer) = test_socket(None);
        tokio::spawn(run_authenticated(socket, state.clone(), session.clone()));
        peer
    };
    let (mut one, mut two) = (connect(), connect());

    let missing = json!({"artifactId": "00000000000000000000000000000002"});
    let missing = answer(&mut one, "doc.join", missing).await;
    assert_eq!(missing["error"]["code"], "artifact_not_found");
    let gone = json!({"artifactId": "00000000000000000000000000000002"});
    let gone = answer(&mut one, "doc.typingKey", gone).await;
    let key = answer(&mut two, "doc.typingKey", json!({"artifactId": ARTIFACT})).await;
    let read = |answer: &Value| STANDARD.decode(answer["payload"]["key"].as_str().unwrap());
    assert_eq!(read(&key).unwrap().len(), 32);
    assert_ne!(read(&key), read(&gone));
    let mut windows = Vec::new();
    for peer in [&mut one, &mut two] {
        let joined = answer(peer, "doc.join", json!({"artifactId": ARTIFACT})).await;
        let joined = &joined["payload"];
        assert_eq!((&joined["canWrite"], &joined["parts"]), (&json!(true), &json!(1)));
        let writer = u32::try_from(joined["writerId"].as_u64().unwrap()).unwrap();
        let mut copy = YrsMerge.open(WriterId::new(writer)).unwrap();
        let live = joined["liveId"].clone();
        let part = answer(peer, "doc.part", json!({"liveId": live, "part": 0})).await;
        let part = part["payload"]["data"].as_str().unwrap();
        copy.merge(&STANDARD.decode(part).unwrap()).unwrap();
        assert_eq!(copy.text(), "plan");
        windows.push((live, copy));
    }
    let here = event(&mut one, "doc.presence").await;
    assert_eq!((&here["liveId"], &here["here"]), (&windows[0].0, &json!(true)));

    let typed = Splice {
        at: 4,
        delete: 0,
        insert: " B".into(),
    };
    let change = windows[0].1.splice(&[typed]).unwrap().unwrap();
    let live = windows[0].0.clone();
    let change = json!({"liveId": live, "data": STANDARD.encode(change), "piece": 0});
    let saved = answer(&mut one, "doc.change", change).await;
    let changed = event(&mut two, "doc.changed").await;
    assert_eq!(changed["seq"], saved["payload"]["seq"]);
    assert_eq!(changed["by"]["person"], person.as_str());
    let data = STANDARD.decode(changed["data"].as_str().unwrap()).unwrap();
    windows[1].1.merge(&data).unwrap();
    assert_eq!(windows[1].1.text(), "plan B");

    let done = answer(&mut two, "doc.done", json!({"liveId": windows[1].0})).await;
    assert_eq!(done["payload"]["version"], 2);
    let bad = json!({"liveId": live, "data": "////", "piece": 0});
    let bad = answer(&mut one, "doc.change", bad).await;
    assert_eq!(bad["error"]["code"], "invalid_change");
    let long = STANDARD.encode(vec![0; crate::live_docs::PIECE_BYTES + 1]);
    let long = json!({"liveId": live, "data": long, "piece": 0});
    let long = answer(&mut one, "doc.change", long).await;
    assert_eq!(long["error"]["code"], "invalid_request");
    let left = answer(&mut one, "doc.leave", json!({"liveId": live})).await;
    assert_eq!(left["ok"], true);
    let gone = event(&mut two, "doc.presence").await;
    assert_eq!(gone["here"], false);
    let ended = json!({"liveId": live, "data": "AA=="});
    let ended = answer(&mut one, "doc.presence", ended).await;
    assert_eq!(ended["error"]["code"], "live_ended");
}

#[tokio::test]
async fn spec_livedoc_014_a_long_change_leaves_room_for_requests() {
    let (docs, signals) = mpsc::channel(16);
    let (lane, mut sent) = mpsc::channel(16);
    let forward = tokio::spawn(forward_doc_signals(signals, lane));
    for piece in 0..8 {
        let payload = json!({ "piece": piece });
        let name = "doc.changed";
        docs.send(crate::live_docs::DocSignal { name, payload }).await.unwrap();
    }
    for waiting in [2, 1] {
        for _ in 0..64 {
            tokio::task::yield_now().await;
        }
        assert_eq!(sent.len(), waiting);
        let first = sent.recv().await.unwrap();
        if waiting == 1 {
            drop(first);
            break;
        }
        std::mem::forget(first);
    }
    assert!(sent.recv().await.is_some());
    forward.abort();
}
