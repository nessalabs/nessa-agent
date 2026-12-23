use super::*;
use crate::read_only_sync::infrastructure::cache::fixtures::source_records;
use crate::retained::{FollowRule, FOLLOW_KEEP_MAX};
use nessa_product_codecs::record_read::{decode_page_request, encode_page};
use nessa_session_records::physical_record_schema;
use nessa_sync::replication::domain::{Page, Record};
use std::sync::mpsc;

const HOT: &str = "8e024fc9-0c9d-4952-8427-bcb2b3b07f8f";
const NEXT: &str = "d0000000-0000-0000-0000-000000000001";

fn scope(conversation: &str, incarnation: Id) -> Scope {
    Scope::new(
        Id::new("receiver").unwrap(),
        Id::new("gateway").unwrap(),
        Id::new(conversation).unwrap(),
        incarnation,
        physical_record_schema(),
        Id::new("epoch-3").unwrap(),
    )
}

fn frame(socket: &mut PeerSocket, position: u64, conversations: &[(&str, bool)]) {
    let grants: Vec<_> = conversations
        .iter()
        .map(|(conversation, absent)| (*conversation, (!absent).then_some("1")))
        .collect();
    tell_grants(
        socket,
        &format!("grant-log:{position}"),
        position == 1,
        &grants,
    );
}

fn admit_grants(socket: &mut PeerSocket) -> RequestFrame {
    answer_grant_follow(socket).unwrap()
}

fn send_head(socket: &mut PeerSocket, read: &RequestFrame, scope: &Scope, head: u64) {
    send(
        socket,
        OutgoingMessage::Response(
            ResponseFrame::success(
                &read.id,
                &json!({"scope": wire_scope(scope), "head": head.to_string()}),
            )
            .unwrap(),
        ),
    );
}

fn send_page(socket: &mut PeerSocket, read: &RequestFrame, records: &[Record]) {
    let request =
        decode_page_request(&serde_json::from_value(read.params["request"].clone()).unwrap())
            .unwrap();
    let record = records[usize::try_from(request.after).unwrap()].clone();
    let page = Page {
        request: request.clone(),
        records: vec![record],
    };
    let text = encode_page(&read.id, &request, page).unwrap();
    socket.write_raw(&encode_frame(MAX_RECORD_RESPONSE_BYTES, text.as_bytes()).unwrap());
}

fn accept_product(listener: &TcpListener, gateway: &NativeIdentity) -> PeerSocket {
    let (stream, _) = bounded_accept(listener);
    stream.set_nodelay(true).unwrap();
    let mut selector = EnrollmentChannel::new(NativeTransport::accept(stream, gateway).unwrap());
    let first = selector.receive_envelope().unwrap();
    assert!(matches!(
        decode_request(&first).unwrap(),
        NativePairingRequest::OpenProduct
    ));
    let mut socket = PeerSocket {
        transport: selector.into_transport(),
        frames: FrameReader::new(MAX_PROTECTED_REQUEST_BYTES),
    };
    authenticate_peer(&mut socket);
    socket
}

#[tokio::test]
async fn a_ready_chat_copies_before_a_newly_shared_history_finishes() {
    warm_grant_fixture(false).await;
}

#[tokio::test]
async fn a_newer_grant_frame_removes_a_partial_history_before_copying_the_next() {
    warm_grant_fixture(true).await;
}

async fn warm_grant_fixture(revoke: bool) {
    use nessa_local_database::rusqlite::{Connection, OpenFlags};

    let root = tempfile::tempdir().unwrap();
    let (source, mut history) = source_records(root.path()).await;
    let cold = scope(source.stream().as_str(), source.incarnation().clone());
    for record in &mut history {
        record.scope = cold.clone();
    }
    assert!(history.len() >= 2);
    let cold_id = cold.stream().as_str().to_owned();
    let database = crate::read_only_sync::infrastructure::cache::fixtures::cache_path(
        root.path(),
        "grant-history.sqlite3",
    );
    let mut cache =
        RetainedCache::open(&database, Arc::new(Wall), Arc::new(Time(Instant::now()))).unwrap();
    let worker_database = database.clone();
    let (revoke_when_page_waits, second_page_waiting) = mpsc::channel();
    let (withdrawal, wait_for_withdrawal) = mpsc::channel();
    let wait_for_withdrawal = Mutex::new(wait_for_withdrawal);
    let hot = scope(HOT, Id::new("hot-record-incarnation").unwrap());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let gateway = NativeIdentity::generate(&mut OsEntropy).unwrap();
    let endpoint = Endpoint {
        address: listener.local_addr().unwrap(),
        pin: gateway.public_spki(),
        device: NativeIdentity::generate(&mut OsEntropy).unwrap(),
    };
    let (send_ready_view, wait_for_ready_view) = mpsc::channel();
    let (view_queued, wait_for_queued_view) = mpsc::channel();
    let wait_for_queued_view = Mutex::new(wait_for_queued_view);
    let (read_order, observe_order) = mpsc::channel();
    let (hot_served, wait_for_hot) = mpsc::channel();
    let wait_for_hot = Mutex::new(wait_for_hot);
    let stop = ReadStop::new();
    let complete = stop.clone();
    let peer = Peer::spawn(move || {
        let accept = || accept_product(&listener, &gateway);
        let mut grants = accept();
        let cold_pages = AtomicUsize::new(0);
        let handle_cold = |socket: &mut PeerSocket, read: &RequestFrame| {
            if revoke && read.params["conversationId"] == NEXT {
                assert_eq!(
                    read.method,
                    nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_HEAD
                );
                send_head(
                    socket,
                    read,
                    &scope(NEXT, Id::new("next-record-incarnation").unwrap()),
                    0,
                );
                return;
            }
            assert_eq!(read.params["conversationId"], cold.stream().as_str());
            match read.method.as_str() {
                nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_HEAD => {
                    send_head(socket, read, &cold, history.len() as u64);
                }
                nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_PAGE => {
                    let page = cold_pages.fetch_add(1, Ordering::SeqCst);
                    assert_eq!(read.params["request"]["after"], page.to_string());
                    if page == 0 {
                        send_ready_view.send(()).unwrap();
                        wait_for_queued_view
                            .lock()
                            .unwrap()
                            .recv_timeout(TEST_IO_BUDGET)
                            .unwrap();
                        wait_for_hot
                            .lock()
                            .unwrap()
                            .recv_timeout(Duration::from_secs(5))
                            .expect("ready Product records run while the cold page is held");
                    } else if page == 1 {
                        read_order.send("cold").unwrap();
                        if revoke {
                            let database = Connection::open_with_flags(
                                &worker_database,
                                OpenFlags::SQLITE_OPEN_READ_ONLY,
                            )
                            .unwrap();
                            let saved: i64 = database.query_row(
                                "SELECT COUNT(*) FROM transcript_records WHERE receiver = 'receiver' AND stream = ?1",
                                [cold.stream().as_str()],
                                |row| row.get(0),
                            ).unwrap();
                            assert_eq!(saved, 1);
                            let place: String = database
                                .query_row(
                                    "SELECT place FROM grant_places WHERE receiver = 'receiver'",
                                    [],
                                    |row| row.get(0),
                                )
                                .unwrap();
                            assert_eq!(place, "grant-log:1");
                            revoke_when_page_waits.send(()).unwrap();
                            wait_for_withdrawal
                                .lock()
                                .unwrap()
                                .recv_timeout(TEST_IO_BUDGET)
                                .unwrap();
                        }
                    }
                    send_page(socket, read, &history);
                }
                other => panic!("unexpected record request {other}"),
            }
        };
        thread::scope(|workers| {
            workers.spawn(move || {
                let mut chat = accept();
                let opened = admit(&mut chat, "1");
                assert_eq!(opened.params["conversationId"], HOT);
                send_view_of(&mut chat, "1", HOT, "1", "initial");
                wait_for_ready_view.recv_timeout(TEST_IO_BUDGET).unwrap();
                send_view_of(&mut chat, "1", HOT, "2", "ready");
                view_queued.send(()).unwrap();
                while chat.read_text().is_some() {}
            });

            assert!(admit_grants(&mut grants).params.get("after").is_none());
            frame(&mut grants, 1, &[(HOT, false)]);
            let mut hot_heads = 0;
            let mut dispatched_hot = false;
            while let Some(text) = grants.read_text() {
                let read = RequestFrame::decode(&text).unwrap();
                if read.params["conversationId"] == HOT {
                    assert_eq!(
                        read.method,
                        nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_HEAD
                    );
                    hot_heads += 1;
                    send_head(&mut grants, &read, &hot, 0);
                    if hot_heads == 6 {
                        frame(
                            &mut grants,
                            2,
                            &[(HOT, false), (cold.stream().as_str(), false)],
                        );
                        {
                            let accept = &accept;
                            let handle_cold = &handle_cold;
                            workers.spawn(move || {
                                let mut copy = accept();
                                while let Some(text) = copy.read_text() {
                                    handle_cold(&mut copy, &RequestFrame::decode(&text).unwrap());
                                }
                            });
                        }
                    }
                    if cold_pages.load(Ordering::SeqCst) == 1 && !dispatched_hot {
                        dispatched_hot = true;
                        read_order.send("hot").unwrap();
                        if !revoke {
                            for position in 3..=5 {
                                frame(
                                    &mut grants,
                                    position,
                                    &[(HOT, false), (cold.stream().as_str(), false), (NEXT, true)],
                                );
                            }
                        }
                        hot_served.send(()).unwrap();
                    }
                    if revoke && hot_heads == 9 {
                        second_page_waiting.recv_timeout(TEST_IO_BUDGET).unwrap();
                        frame(
                            &mut grants,
                            3,
                            &[(cold.stream().as_str(), true), (NEXT, false)],
                        );
                    }
                    continue;
                }
                panic!(
                    "grant socket served unexpected cold record operation: {}",
                    read.method
                );
            }
        });
    });
    let rule = FollowRule::new(
        vec![HOT.to_owned(), cold_id.clone(), NEXT.to_owned()],
        FOLLOW_KEEP_MAX,
    )
    .unwrap();
    let (result, _) = cache.follow_grants(
        endpoint.reader_access(),
        &rule,
        &stop,
        TEST_IO_BUDGET,
        8,
        &mut Vec::new(),
        |ids| {
            if revoke {
                assert_eq!(ids, std::slice::from_ref(&cold_id));
                withdrawal.send(()).unwrap();
            }
        },
        |count| {
            if count == 2 {
                complete.stop();
            }
        },
    );
    peer.join().unwrap();
    assert_eq!(result, Err(ReadFailure::Stopped));
    assert_eq!(observe_order.try_recv().unwrap(), "hot");
    assert_eq!(observe_order.try_recv().unwrap(), "cold");
    let durable = Connection::open_with_flags(&database, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let place: String = durable
        .query_row(
            "SELECT place FROM grant_places WHERE receiver = 'receiver'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(place, if revoke { "grant-log:3" } else { "grant-log:5" });
    let still_shared = if revoke { NEXT } else { &cold_id };
    assert!(cache
        .has_conversation("receiver", &ConversationId::new(still_shared).unwrap())
        .unwrap());
    if revoke {
        assert!(!cache
            .has_conversation("receiver", &ConversationId::new(&cold_id).unwrap())
            .unwrap());
        assert!(cache
            .transcript_origin("receiver", &cold_id)
            .unwrap()
            .is_none());
        let database =
            Connection::open_with_flags(&database, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let saved: i64 = database.query_row(
            "SELECT COUNT(*) FROM transcript_records WHERE receiver = 'receiver' AND stream = ?1",
            [&cold_id],
            |row| row.get(0),
        ).unwrap();
        assert_eq!(saved, 0);
    }
}

#[test]
fn warm_grant_uses_a_product_slot_returned_by_an_existing_view() {
    use nessa_protocol::pairing::socket::NATIVE_CONNECTION_CAPACITY;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let gateway = NativeIdentity::generate(&mut OsEntropy).unwrap();
    let endpoint = Endpoint {
        address: listener.local_addr().unwrap(),
        pin: gateway.public_spki(),
        device: NativeIdentity::generate(&mut OsEntropy).unwrap(),
    };
    let views: Vec<_> = (1..NATIVE_CONNECTION_CAPACITY)
        .map(|i| format!("f0000000-0000-0000-0000-{i:012}"))
        .collect();
    let cold = "00000000-0000-0000-0000-000000000001";
    let rule = FollowRule::new(
        views.iter().cloned().chain([cold.to_owned()]).collect(),
        FOLLOW_KEEP_MAX,
    )
    .unwrap();
    let (opened, ready) = mpsc::channel();
    let (closed, closed_view) = mpsc::channel();
    let (copy_reused_slot, observed) = mpsc::channel();
    let peer = Peer::spawn(move || {
        let accept = || accept_product(&listener, &gateway);
        let source =
            |conversation: &str| scope(conversation, Id::new("record-incarnation").unwrap());
        let mut grants = accept();
        thread::scope(|workers| {
            let views = &views;
            workers.spawn(move || {
                thread::scope(|view_workers| {
                    for (index, conversation) in views.iter().enumerate() {
                        let mut chat = accept();
                        let admitted = admit(&mut chat, "1");
                        assert_eq!(admitted.params["conversationId"], *conversation);
                        if index + 1 == views.len() {
                            opened.send(()).unwrap();
                        }
                        send_view_of(&mut chat, "1", conversation, "1", "held");
                        let closed = closed.clone();
                        view_workers.spawn(move || {
                            assert!(chat.client_shut(), "the reader releases its Product socket");
                            let _ = closed.send(());
                        });
                    }
                    let mut copy = accept();
                    let read = request(&mut copy);
                    assert_eq!(
                        read.method,
                        nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_HEAD
                    );
                    assert_eq!(read.params["conversationId"], cold);
                    closed_view
                        .recv_timeout(Duration::from_secs(3))
                        .expect("one occupied view slot is returned during history copy");
                    copy_reused_slot.send(()).unwrap();
                    send_head(&mut copy, &read, &source(cold), 0);
                    while copy.read_text().is_some() {}
                });
            });
            admit_grants(&mut grants);
            let mut entries: Vec<_> = views.iter().map(|id| (id.as_str(), false)).collect();
            frame(&mut grants, 1, &entries);
            let mut added = false;
            while let Some(text) = grants.read_text() {
                let read = RequestFrame::decode(&text).unwrap();
                assert_eq!(
                    read.method,
                    nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_HEAD
                );
                let conversation = read.params["conversationId"].as_str().unwrap();
                assert!(views.iter().any(|id| id == conversation));
                send_head(&mut grants, &read, &source(conversation), 0);
                if !added && ready.try_recv().is_ok() {
                    entries.push((cold, false));
                    frame(&mut grants, 2, &entries);
                    added = true;
                }
            }
        });
    });
    let root = tempfile::tempdir().unwrap();
    let database = crate::read_only_sync::infrastructure::cache::fixtures::cache_path(
        root.path(),
        "grant-capacity.sqlite3",
    );
    let mut cache =
        RetainedCache::open(&database, Arc::new(Wall), Arc::new(Time(Instant::now()))).unwrap();
    let stop = ReadStop::new();
    let (result, _) = cache.follow_grants(
        endpoint.reader_access(),
        &rule,
        &stop,
        TEST_IO_BUDGET,
        8,
        &mut Vec::new(),
        |_| {},
        |count| {
            if count == NATIVE_CONNECTION_CAPACITY as u64 {
                stop.stop();
            }
        },
    );
    peer.join().unwrap();
    assert_eq!(result, Err(ReadFailure::Stopped));
    assert_eq!(observed.try_recv(), Ok(()));
}

fn first_copy(revoked: bool) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let gateway = NativeIdentity::generate(&mut OsEntropy).unwrap();
    let endpoint = Endpoint {
        address: listener.local_addr().unwrap(),
        pin: gateway.public_spki(),
        device: NativeIdentity::generate(&mut OsEntropy).unwrap(),
    };
    let kept = if revoked { HOT } else { NEXT };
    let peer = Peer::spawn(move || {
        let mut grants = accept_product(&listener, &gateway);
        thread::scope(|workers| {
            admit_grants(&mut grants);
            frame(&mut grants, 1, &[(HOT, false), (NEXT, false)]);
            workers.spawn(|| {
                let mut chat = accept_product(&listener, &gateway);
                assert_eq!(admit(&mut chat, "1").params["conversationId"], kept);
                send_view_of(&mut chat, "1", kept, "1", "initial");
                while chat.read_text().is_some() {}
            });
            while let Some(text) = grants.read_text() {
                let read = RequestFrame::decode(&text).unwrap();
                assert_eq!(
                    read.method,
                    nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_HEAD
                );
                let asked = read.params["conversationId"].as_str().unwrap();
                if asked == kept {
                    if revoked {
                        frame(&mut grants, 2, &[(NEXT, true)]);
                    }
                    let source = scope(asked, Id::new("record-incarnation").unwrap());
                    send_head(&mut grants, &read, &source, 0);
                } else {
                    assert!(!revoked, "a revoked chat is copied");
                    let refused = ResponseFrame::failure(&read.id, "wrong_owner", "wrong_owner");
                    send(&mut grants, OutgoingMessage::Response(refused));
                }
            }
        });
    });
    let root = tempfile::tempdir().unwrap();
    let database = crate::read_only_sync::infrastructure::cache::fixtures::cache_path(
        root.path(),
        "first-copy.sqlite3",
    );
    let mut cache =
        RetainedCache::open(&database, Arc::new(Wall), Arc::new(Time(Instant::now()))).unwrap();
    let rule = FollowRule::new(vec![HOT.to_owned(), NEXT.to_owned()], FOLLOW_KEEP_MAX).unwrap();
    let stop = ReadStop::new();
    let mut counts = Vec::new();
    let (result, _) = cache.follow_grants(
        endpoint.reader_access(),
        &rule,
        &stop,
        TEST_IO_BUDGET,
        8,
        &mut Vec::new(),
        |_| {},
        |count| {
            counts.push(count);
            stop.stop();
        },
    );
    peer.join().unwrap();
    assert_eq!(result, Err(ReadFailure::Stopped));
    assert_eq!(counts, [1]);
    for conversation in [HOT, NEXT] {
        let id = ConversationId::new(conversation).unwrap();
        let has = cache.has_conversation("receiver", &id).unwrap();
        assert_eq!(has, conversation == kept, "{conversation}");
    }
}

#[test]
fn spec_follow_029_a_revoke_during_the_first_copy_is_taken_before_the_next_chat() {
    first_copy(true);
}

#[test]
fn spec_follow_029_a_chat_the_first_copy_finds_gone_is_not_written_back() {
    first_copy(false);
}

#[test]
fn spec_follow_029_a_grant_that_keeps_changing_does_not_hold_up_the_first_copy() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let gateway = NativeIdentity::generate(&mut OsEntropy).unwrap();
    let endpoint = Endpoint {
        address: listener.local_addr().unwrap(),
        pin: gateway.public_spki(),
        device: NativeIdentity::generate(&mut OsEntropy).unwrap(),
    };
    let peer = Peer::spawn(move || {
        for connection in 1..=2_u64 {
            let mut grants = accept_product(&listener, &gateway);
            let asked = admit_grants(&mut grants).params;
            let place = asked.get("after").and_then(|place| place.as_str());
            assert_eq!(place, (connection == 2).then_some("grant-log:1"));
            let mut told = connection;
            let shared = if connection == 1 { HOT } else { NEXT };
            let place = format!("grant-log:{told}");
            tell_grants(&mut grants, &place, connection == 1, &[(shared, Some("1"))]);
            thread::scope(|workers| {
                workers.spawn(|| {
                    let mut chat = accept_product(&listener, &gateway);
                    let opened = admit(&mut chat, "1").params["conversationId"].clone();
                    send_view_of(&mut chat, "1", opened.as_str().unwrap(), "1", "initial");
                    while chat.read_text().is_some() {}
                });
                while let Some(text) = grants.read_text() {
                    let read = RequestFrame::decode(&text).unwrap();
                    assert_eq!(
                        read.method,
                        nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_HEAD
                    );
                    let asked = read.params["conversationId"].as_str().unwrap();
                    if asked == NEXT {
                        told += 1;
                        let (place, revision) = (format!("grant-log:{told}"), told.to_string());
                        tell_grants(&mut grants, &place, false, &[(NEXT, Some(&revision))]);
                    }
                    let source = scope(asked, Id::new("record-incarnation").unwrap());
                    send_head(&mut grants, &read, &source, 0);
                }
            });
        }
    });
    let root = tempfile::tempdir().unwrap();
    let database = crate::read_only_sync::infrastructure::cache::fixtures::cache_path(
        root.path(),
        "changing-grant.sqlite3",
    );
    let mut cache =
        RetainedCache::open(&database, Arc::new(Wall), Arc::new(Time(Instant::now()))).unwrap();
    let rule = FollowRule::new(vec![HOT.to_owned(), NEXT.to_owned()], FOLLOW_KEEP_MAX).unwrap();
    for shared in 1..=2 {
        let stop = ReadStop::new();
        let (result, _) = cache.follow_grants(
            endpoint.reader_access(),
            &rule,
            &stop,
            TEST_IO_BUDGET,
            8,
            &mut Vec::new(),
            |_| {},
            |count| {
                assert_eq!(count, shared);
                stop.stop();
            },
        );
        assert_eq!(result, Err(ReadFailure::Stopped));
        assert!(stop.is_stopped(), "it never caught up");
    }
    peer.join().unwrap();
}
