use super::*;
use crate::read_only_sync::application::follow::{Ended, ViewCursor, Wait};
use crate::read_only_sync::application::FollowRefusal;
use crate::read_only_sync::infrastructure::gateway::ViewDelivery;
use nessa_contract_desk::{events, methods::names::FOLLOWS_STOP};
use nessa_contract_sessions::methods::names::{SESSIONS_FOLLOW_VIEW, SESSIONS_GET_RECORDS_HEAD};
use nessa_contract_sessions::shapes::{
    CompactionReportingSupport, ElicitationForwardingSupport, IncomingElicitationSupport,
    ModelSwitchReportingSupport, NativeHookSuppressionSupport, PermissionDeferralSupport,
    PermissionDenialSupport, PolicyCloseAgentSessionSupport, PolicyEndTurnSupport,
    PreToolPolicySupport, SessionAgentFeatures, SessionCapabilities, SessionLifecycle,
    SessionLifecyclePhase, SessionMessage, SessionMessageStatus, SessionView,
};
use nessa_product_values::shapes::SessionErrorCode;
use nessa_product_values::shapes::{ApprovalMode, NativeHooksChoice};

pub(crate) fn blank(text: &str) -> SessionView {
    SessionView {
        model_change: None,
        model_change_effect: None,
        usage_limit_auto_continue: None,
        agent: "claude".into(),
        model: "model".into(),
        session_id: "conversation".into(),
        revision: "rev".into(),
        server_now_ms: 1,
        sandbox: None,
        side_of: None,
        side_session: None,
        side_ask: None,
        posts_only: None,
        messages: vec![SessionMessage {
            person_words: None,
            uploads: None,
            turn_id: "exec".into(),
            turn: 0,
            user_text: text.into(),
            retried: None,
            resumed_from: None,
            resume_attempt: None,
            retry_owed: None,
            not_sent: None,
            retry_at_ms: None,
            attachments: Vec::new(),
            files: Vec::new(),
            artifact: None,
            mcp_app: None,
            agent: None,
            plugin: None,
            status: SessionMessageStatus::Completed,
            error: None,
            authentication_required: None,
            usage_limit: None,
            turn_facts: None,
            budget_exhausted: None,
            required_work_failed: None,
            steering_target: None,
            parts: Vec::new(),
            steering_offset: None,
            starts_at: None,
            plan: None,
            views: None,
            press: None,
            submitted_at_ms: None,
            started_at_ms: None,
            ended_at_ms: None,
            human_permission_wait_ms: None,
            permission_denials: None,
            usage: None,
        }],
        pending: Vec::new(),
        earlier: false,
        permissions: Vec::new(),
        tools: Vec::new(),
        plan: None,
        capabilities: SessionCapabilities {
            queue: false,
            steer: false,
            resume: false,
            permissions: false,
            image_input: false,
            agent_features: SessionAgentFeatures {
                permission_denial: PermissionDenialSupport::Unknown,
                native_hook_suppression: NativeHookSuppressionSupport::Unknown,
                native_hooks: NativeHooksChoice::Off,
                compaction_reporting: CompactionReportingSupport::UnsupportedNotImplemented,
                model_switch_reporting: ModelSwitchReportingSupport::UnsupportedNotImplemented,
                permission_deferral: PermissionDeferralSupport::UnsupportedNotImplemented,
                elicitation_forwarding: ElicitationForwardingSupport::Unknown,
                pre_tool_policy: PreToolPolicySupport::Unknown,
                policy_end_turn: PolicyEndTurnSupport::Unknown,
                policy_close_agent_session: PolicyCloseAgentSessionSupport::Unknown,
                incoming_elicitation: IncomingElicitationSupport::Unknown,
            },
        },
        lifecycle: SessionLifecycle {
            phase: SessionLifecyclePhase::Absent,
            failure: None,
            evidence_failure: None,
        },
        truncated: false,
        interaction_view_error: None,
        queue_complete: true,
        transcript_state: "complete".into(),
        runtime: None,
        lease: None,
        setup: None,
        companions: None,
        changed_views: None,
        timer_clocks: None,
        artifacts: Vec::new(),
        artifacts_total: 0,
        artifacts_unread: None,
        notes: Vec::new(),
        unreadable: Vec::new(),
        unreadable_truncated: false,
        handoffs: Vec::new(),
        title: None,
        questions: Vec::new(),
        approval_mode: ApprovalMode::Ask,
        approval_modes: Vec::new(),
        approval_mode_change: None,
        permission_denials: None,
        usage: None,
    }
}
fn tell(socket: &mut PeerSocket, conversation: &str, position: &str, text: &str) {
    let mut view = serde_json::to_value(blank(text)).unwrap();
    view["sessionId"] = json!(conversation);
    let change = json!({"cursor": {"incarnation": "inc", "position": position}, "view": view});
    let frame = json!({"followId": "view", "whole": true, "change": change});
    send_follow(socket, events::FOLLOWS_CHANGED, &frame);
}
fn tell_end(socket: &mut PeerSocket, end: serde_json::Value) {
    let mut frame = end;
    frame["followId"] = json!("view");
    send_follow(socket, events::FOLLOWS_ENDED, &frame);
}
fn answer(socket: &mut PeerSocket, asked: &RequestFrame, value: serde_json::Value) {
    send(
        socket,
        OutgoingMessage::Response(ResponseFrame::success(&asked.id, &value).unwrap()),
    );
}
fn refuse(socket: &mut PeerSocket, asked: &RequestFrame, code: &str) {
    send(
        socket,
        OutgoingMessage::Response(ResponseFrame::failure(&asked.id, code, "refused")),
    );
}
fn admit(socket: &mut PeerSocket) -> RequestFrame {
    let asked = request(socket);
    assert_eq!(asked.method, SESSIONS_FOLLOW_VIEW);
    assert_eq!(asked.params["followId"], "view");
    answer(socket, &asked, json!({}));
    asked
}
fn stopped(socket: &mut PeerSocket) -> RequestFrame {
    let asked = request(socket);
    assert_eq!(asked.method, FOLLOWS_STOP);
    assert_eq!(asked.params, json!({"followId": "view"}));
    asked
}
fn head(session: &mut Session) -> Result<serde_json::Value, GatewayError> {
    session.rpc(
        nessa_contract_sessions::methods::names::SESSIONS_GET_RECORDS_HEAD,
        &json!({}),
        RpcKind::Record,
    )
}
fn followed(session: &mut Session) {
    session.begin().unwrap();
    session.follow_view("conversation".into(), None).unwrap();
    assert_eq!(session.finish().unwrap().failure, None);
}
fn next(session: &mut Session) -> Result<ViewDelivery, GatewayError> {
    session.begin().unwrap();
    let delivery = session.wait_view();
    session.finish().unwrap();
    delivery
}
fn text(delivery: Result<ViewDelivery, GatewayError>) -> String {
    match delivery.unwrap() {
        ViewDelivery::View(told) => told.followed.view.messages[0].user_text.clone(),
        ViewDelivery::Again | ViewDelivery::Refused(_) => panic!("a view is next"),
    }
}

#[test]
fn a_view_before_the_answer_is_kept_and_a_stopped_follow_can_open_again() {
    let (endpoint, gateway) = peer(|socket| {
        let asked = request(socket);
        assert_eq!(asked.method, SESSIONS_FOLLOW_VIEW);
        assert_eq!(
            asked.params,
            json!({"followId": "view", "sessionId": "conversation"})
        );
        tell(socket, "conversation", "4", "before");
        answer(socket, &asked, json!({}));
        let stop = stopped(socket);
        tell(socket, "conversation", "5", "late");
        answer(socket, &stop, json!({}));
        admit(socket);
        tell(socket, "conversation", "6", "again");
        while !socket.ended() {}
    });
    let mut session = connect(&endpoint);
    followed(&mut session);
    assert_eq!(text(next(&mut session)), "before");
    session.begin().unwrap();
    session.stop_view().unwrap();
    session.finish().unwrap();
    followed(&mut session);
    assert_eq!(text(next(&mut session)), "again");
    drop(session);
    gateway.join().unwrap();
}

#[test]
fn views_during_a_read_leave_only_the_newest() {
    let (endpoint, gateway) = peer(|socket| {
        admit(socket);
        let read = request(socket);
        for position in ["2", "3", "4", "5", "6"] {
            tell(socket, "conversation", position, position);
        }
        answer(socket, &read, json!({"head": "7"}));
        tell(socket, "conversation", "7", "7");
        while !socket.ended() {}
    });
    let connection = GatewayConnection::new({
        let mut session = connect(&endpoint);
        followed(&mut session);
        session.begin().unwrap();
        assert_eq!(head(&mut session).unwrap(), json!({"head": "7"}));
        assert_eq!(session.finish().unwrap().failure, None);
        assert!(session.view_waits());
        session
    });
    let at = |position: &str, during_pass| Wait::View {
        cursor: ViewCursor {
            incarnation: "inc".into(),
            position: position.into(),
        },
        during_pass,
    };
    assert_eq!(connection.wait_view(), Ok(at("6", true)));
    assert_eq!(connection.wait_view(), Ok(at("7", false)));
    drop(connection);
    gateway.join().unwrap();
}

#[test]
fn the_last_view_comes_before_the_end_and_only_a_final_end_is_a_refusal() {
    let gone = FollowRefusal::Conversation(SessionErrorCode::SessionNotFound);
    let cases = [
        (
            json!({"again": false, "refusal": {"code": "session_not_found"}}),
            Ended::Refused(GatewayError::Follow(gone)),
        ),
        (
            json!({"again": false, "refusal": {"code": "not_allowed"}}),
            Ended::Refused(GatewayError::Follow(FollowRefusal::Forbidden)),
        ),
        (
            json!({"again": true, "refusal": {"code": "busy"}}),
            Ended::Again,
        ),
        (json!({"again": true}), Ended::Again),
    ];
    for (end, expected) in cases {
        let (endpoint, gateway) = peer(move |socket| {
            admit(socket);
            tell(socket, "conversation", "2", "last");
            tell_end(socket, end);
            while !socket.ended() {}
        });
        let mut session = connect(&endpoint);
        followed(&mut session);
        assert_eq!(text(next(&mut session)), "last");
        let ended = match next(&mut session).unwrap() {
            ViewDelivery::Again => Ended::Again,
            ViewDelivery::Refused(cause) => Ended::Refused(cause),
            ViewDelivery::View(_) => panic!("the end is next"),
        };
        assert_eq!(ended, expected);
        assert!(matches!(next(&mut session), Err(GatewayError::Busy)));
        drop(session);
        gateway.join().unwrap();
    }
}

#[test]
fn a_refused_follow_keeps_the_connection() {
    let cases = [
        ("not_allowed", FollowRefusal::Forbidden),
        ("not_signed_in", FollowRefusal::Unauthorized),
        ("follow_limit_reached", FollowRefusal::LimitReached),
        ("too_large", FollowRefusal::TooLarge),
        (
            "session_not_found",
            FollowRefusal::Conversation(SessionErrorCode::SessionNotFound),
        ),
    ];
    let (endpoint, gateway) = peer(move |socket| {
        for (code, _) in cases {
            let asked = request(socket);
            refuse(socket, &asked, code);
        }
        let read = request(socket);
        assert_eq!(read.method, SESSIONS_GET_RECORDS_HEAD);
        answer(socket, &read, json!({"ok": true}));
        while !socket.ended() {}
    });
    let mut session = connect(&endpoint);
    for (_, refusal) in cases {
        session.begin().unwrap();
        assert_eq!(
            session.follow_view("conversation".into(), None),
            Err(GatewayError::Follow(refusal))
        );
        session.finish().unwrap();
    }
    session.begin().unwrap();
    head(&mut session).unwrap();
    drop(session);
    gateway.join().unwrap();
}

#[test]
fn a_frame_outside_the_follow_is_a_protocol_failure() {
    type Tell = fn(&mut PeerSocket);
    let cases: [Tell; 3] = [
        |socket| tell(socket, "other", "1", "foreign"),
        |socket| {
            let frame = json!({"followId": "unknown", "whole": true});
            send_follow(socket, events::FOLLOWS_CHANGED, &frame);
        },
        |socket| {
            let frame = json!({"followId": "unknown", "again": true});
            send_follow(socket, events::FOLLOWS_ENDED, &frame);
        },
    ];
    for tell in cases {
        let (endpoint, gateway) = peer(move |socket| {
            admit(socket);
            tell(socket);
            while !socket.ended() {}
        });
        let mut session = connect(&endpoint);
        followed(&mut session);
        assert!(matches!(next(&mut session), Err(GatewayError::Protocol)));
        drop(session);
        gateway.join().unwrap();
    }
}

#[test]
fn a_wait_fails_on_a_close_a_stray_answer_or_no_follow() {
    let (endpoint, gateway) = peer(|socket| {
        admit(socket);
    });
    let mut session = connect(&endpoint);
    followed(&mut session);
    assert!(matches!(
        next(&mut session),
        Err(GatewayError::Closed(None))
    ));
    drop(session);
    gateway.join().unwrap();

    let (endpoint, gateway) = peer(|socket| {
        admit(socket);
        send(
            socket,
            OutgoingMessage::Response(ResponseFrame::success("9", &json!({})).unwrap()),
        );
        while !socket.ended() {}
    });
    let mut session = connect(&endpoint);
    followed(&mut session);
    assert!(matches!(next(&mut session), Err(GatewayError::Correlation)));
    drop(session);
    gateway.join().unwrap();

    let (endpoint, gateway) = peer(|socket| while !socket.ended() {});
    let mut session = connect(&endpoint);
    assert!(matches!(next(&mut session), Err(GatewayError::Busy)));
    drop(session);
    gateway.join().unwrap();
}

#[test]
fn a_forbidden_stop_closes_the_socket_and_asks_status() {
    let (endpoint, gateway) = peer(|socket| {
        let opened = admit(socket);
        let conversation = opened.params["sessionId"].as_str().unwrap();
        tell(socket, conversation, "1", "settled");
        let stop = stopped(socket);
        refuse(socket, &stop, "not_allowed");
        assert!(socket.client_shut(), "a refused stop drops the socket");
    });
    let root = tempfile::tempdir().unwrap();
    let private = root.path().join("cache");
    nessa_local_storage::create_directory(&private).unwrap();
    let cache = RetainedCache::open(
        &private.join("cache.sqlite3"),
        Arc::new(Wall),
        Arc::new(Time(Instant::now())),
    )
    .unwrap();
    let conversation = ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap();
    let stop = ReadStop::new();
    let mut feed = cache
        .follow(
            ReaderAccess {
                role: ReaderRole::GrantedPeer,
                address: Some(endpoint.address),
                relay: None,
                identity: &endpoint.device,
                pin: endpoint.pin,
                credential: "credential",
                receiver: "receiver",
                access_epoch: 3,
                client_id: "example",
            },
            &conversation,
            None,
            &stop,
            Duration::from_secs(2),
        )
        .unwrap_or_else(|error| panic!("follow failed: {error:?}"));
    assert!(!feed.next_view().unwrap().more);
    let error = feed.close().unwrap_err();
    assert!(error.asks_status());
    assert_eq!(error.failure(), ReadFailure::Refused);
    drop(feed);
    gateway.join().unwrap();
}

#[test]
fn a_failed_open_releases_the_stop_socket() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let peer = thread::spawn(move || {
        let (mut socket, _) = super::bounded_accept(&listener);
        socket
            .set_read_timeout(Some(Duration::from_secs(8)))
            .unwrap();
        let mut buffer = [0; 64];
        loop {
            match socket.read(&mut buffer) {
                Ok(0) => return,
                Ok(_) => continue,
                Err(error) if error.kind() == ErrorKind::ConnectionReset => return,
                Err(error)
                    if matches!(error.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) =>
                {
                    panic!("the stop still holds the socket")
                }
                Err(error) => panic!("peer read: {error}"),
            }
        }
    });
    let root = tempfile::tempdir().unwrap();
    let private = root.path().join("cache");
    nessa_local_storage::create_directory(&private).unwrap();
    let cache = RetainedCache::open(
        &private.join("cache.sqlite3"),
        Arc::new(Wall),
        Arc::new(Time(Instant::now())),
    )
    .unwrap();
    let device = NativeIdentity::generate(&mut OsEntropy).unwrap();
    let pin = NativeIdentity::generate(&mut OsEntropy)
        .unwrap()
        .public_spki();
    let conversation = ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap();
    let stop = ReadStop::new();
    let failed = match cache.follow(
        ReaderAccess {
            role: ReaderRole::GrantedPeer,
            address: Some(address),
            relay: None,
            identity: &device,
            pin,
            credential: "credential",
            receiver: "receiver",
            access_epoch: 3,
            client_id: "example",
        },
        &conversation,
        None,
        &stop,
        Duration::from_millis(800),
    ) {
        Ok(_) => panic!("handshake against a silent peer opened"),
        Err(error) => error,
    };
    assert_ne!(failed.failure(), ReadFailure::Away);
    peer.join().unwrap();
    drop(stop);
}

#[test]
fn completed_grant_churn_does_not_starve_a_ready_product_chat() {
    use crate::retained::{FollowRule, FOLLOW_KEEP_MAX};
    use nessa_session_records::physical_record_schema;
    use std::sync::mpsc;

    const CHAT: &str = "8e024fc9-0c9d-4952-8427-bcb2b3b07f8f";
    const UNRELATED: &str = "907db945-cb5f-4217-b3ad-5dfe5881370f";
    const HEADS_BEFORE_BURST: usize = 6;
    let id = |value| Id::new(value).unwrap();
    let scope = Scope::new(
        id("receiver"),
        id("gateway"),
        id(CHAT),
        id("record-incarnation"),
        physical_record_schema(),
        id("epoch-3"),
    );
    let gateway = NativeIdentity::generate(&mut OsEntropy).unwrap();
    let device = NativeIdentity::generate(&mut OsEntropy).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = Endpoint {
        address: listener.local_addr().unwrap(),
        pin: gateway.public_spki(),
        device,
    };
    let (send_ready_view, wait_for_view_request) = mpsc::channel();
    let (view_queued, wait_for_queued_view) = mpsc::channel();
    let (served, transcript_request) = mpsc::channel();

    let peer = Peer::spawn(move || {
        let accept = || {
            let (stream, _) = bounded_accept(&listener);
            stream.set_nodelay(true).unwrap();
            let mut selector =
                EnrollmentChannel::new(NativeTransport::accept(stream, &gateway).unwrap());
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
        };
        let mut grants = accept();
        thread::scope(|workers| {
            workers.spawn(move || {
                let mut chat = accept();
                let opened = admit(&mut chat);
                assert_eq!(opened.params["sessionId"], CHAT);
                tell(&mut chat, CHAT, "1", "seed");
                wait_for_view_request.recv_timeout(TEST_IO_BUDGET).unwrap();
                tell(&mut chat, CHAT, "2", "ready");
                view_queued.send(()).unwrap();
                while chat.read_text().is_some() {}
            });

            reply_to_grant_follow(&mut grants);
            grant_frame(&mut grants, 1, Some((CHAT, false)));
            let mut heads = 0;
            while let Some(text) = grants.read_text() {
                let read = RequestFrame::decode(&text).unwrap();
                assert_eq!(
                    read.method,
                    nessa_contract_sessions::methods::names::SESSIONS_GET_RECORDS_HEAD
                );
                assert_eq!(read.params["sessionId"], CHAT);
                heads += 1;
                if heads == HEADS_BEFORE_BURST {
                    send_ready_view.send(()).unwrap();
                    wait_for_queued_view.recv_timeout(TEST_IO_BUDGET).unwrap();
                    for position in 2..=6 {
                        grant_frame(&mut grants, position, Some((UNRELATED, true)));
                    }
                }
                send(
                    &mut grants,
                    OutgoingMessage::Response(
                        ResponseFrame::success(
                            &read.id,
                            &json!({"scope": wire_scope(&scope), "head": "0"}),
                        )
                        .unwrap(),
                    ),
                );
                if heads == HEADS_BEFORE_BURST + 1 {
                    served.send(()).unwrap();
                    grant_frame(&mut grants, 7, Some((UNRELATED, true)));
                }
            }
        });
    });
    let root = tempfile::tempdir().unwrap();
    let private = root.path().join("cache");
    nessa_local_storage::create_directory(&private).unwrap();
    let mut cache = RetainedCache::open(
        &private.join("cache.sqlite3"),
        Arc::new(Wall),
        Arc::new(Time(Instant::now())),
    )
    .unwrap();
    let rule = FollowRule::new(vec![CHAT.to_owned()], FOLLOW_KEEP_MAX).unwrap();
    let stop = ReadStop::new();
    let mut ready_was_served = false;
    let result = cache.follow_grants(
        endpoint.reader_access(),
        &rule,
        &stop,
        TEST_IO_BUDGET,
        8,
        &mut Vec::new(),
        |_| {},
        |_| {
            if transcript_request.try_recv().is_ok() {
                ready_was_served = true;
                stop.stop();
            }
        },
    );
    assert_eq!(result.0, Err(ReadFailure::Stopped));
    assert!(
        ready_was_served,
        "a complete unrelated grant frame must still service one ready chat"
    );
    peer.join().unwrap();
}

#[test]
fn a_pending_product_follow_does_not_delay_the_next_grant_frame() {
    use crate::retained::{FollowRule, FOLLOW_KEEP_MAX};
    use nessa_session_records::physical_record_schema;
    use std::sync::mpsc;

    const CHAT: &str = "e8b0a286-25bb-4992-b55b-77a23b2ba884";
    const UNRELATED: &str = "9cc1fd07-02d9-47d5-8b63-9eaa879b1d9c";
    #[cfg(not(feature = "joined-record-pilot"))]
    const HEADS_FOR_INITIAL_COPY: usize = 3;
    const CONTROL_DEADLINE: Duration = Duration::from_secs(2);

    let id = |text| Id::new(text).unwrap();
    let scope = Scope::new(
        id("receiver"),
        id("gateway"),
        id(CHAT),
        id("record-incarnation"),
        physical_record_schema(),
        id("epoch-3"),
    );
    let gateway = NativeIdentity::generate(&mut OsEntropy).unwrap();
    let device = NativeIdentity::generate(&mut OsEntropy).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = Endpoint {
        address: listener.local_addr().unwrap(),
        pin: gateway.public_spki(),
        device,
    };
    let (initial_synced, initial_synced_at_peer) = mpsc::channel();
    let (open_parked, open_parked_at_peer) = mpsc::channel();
    let (control_applied, control_result) = mpsc::channel();
    let (observed, outcome) = mpsc::channel();
    let peer = Peer::spawn(move || {
        let accept = || {
            let (stream, _) = bounded_accept(&listener);
            stream.set_nodelay(true).unwrap();
            let mut selector =
                EnrollmentChannel::new(NativeTransport::accept(stream, &gateway).unwrap());
            assert!(matches!(
                decode_request(&selector.receive_envelope().unwrap()).unwrap(),
                NativePairingRequest::OpenProduct
            ));
            let mut socket = PeerSocket {
                transport: selector.into_transport(),
                frames: FrameReader::new(MAX_PROTECTED_REQUEST_BYTES),
            };
            authenticate_peer(&mut socket);
            socket
        };
        let mut grants = accept();
        thread::scope(|workers| {
            #[cfg(feature = "joined-record-pilot")]
            let copy_scope = scope.clone();
            workers.spawn(move || {
                #[cfg(feature = "joined-record-pilot")]
                {
                    let mut copy = accept();
                    let read = request_for_head(&mut copy, CHAT);
                    answer_empty_records_head(&mut copy, read, &copy_scope);
                }
                let mut chat = accept();
                let opened = request(&mut chat);
                assert_eq!(opened.method, SESSIONS_FOLLOW_VIEW);
                assert_eq!(opened.params["sessionId"], CHAT);
                open_parked.send(()).unwrap();
                observed
                    .send(control_result.recv_timeout(CONTROL_DEADLINE).is_ok())
                    .unwrap();
            });
            reply_to_grant_follow(&mut grants);
            grant_frame(&mut grants, 1, None);
            initial_synced_at_peer.recv_timeout(TEST_IO_BUDGET).unwrap();
            grant_frame(&mut grants, 2, Some((CHAT, false)));
            #[cfg(not(feature = "joined-record-pilot"))]
            for _ in 0..HEADS_FOR_INITIAL_COPY {
                let read = request_for_head(&mut grants, CHAT);
                answer_empty_records_head(&mut grants, read, &scope);
            }
            open_parked_at_peer.recv_timeout(TEST_IO_BUDGET).unwrap();
            grant_frame(&mut grants, 3, Some((UNRELATED, true)));
            while let Some(text) = grants.read_text() {
                let read = RequestFrame::decode(&text).unwrap();
                assert_eq!(
                    read.method,
                    nessa_contract_sessions::methods::names::SESSIONS_GET_RECORDS_HEAD
                );
                assert_eq!(read.params["sessionId"], CHAT);
                answer_empty_records_head(&mut grants, read, &scope);
            }
        });
    });
    let root = tempfile::tempdir().unwrap();
    let private = root.path().join("cache");
    nessa_local_storage::create_directory(&private).unwrap();
    let mut cache = RetainedCache::open(
        &private.join("cache.sqlite3"),
        Arc::new(Wall),
        Arc::new(Time(Instant::now())),
    )
    .unwrap();
    let rule = FollowRule::new(vec![CHAT.to_owned()], FOLLOW_KEEP_MAX).unwrap();
    let stop = ReadStop::new();
    let mut frames = 0;
    let result = cache.follow_grants(
        endpoint.reader_access(),
        &rule,
        &stop,
        TEST_IO_BUDGET,
        8,
        &mut Vec::new(),
        |_| {},
        |_| {
            frames += 1;
            if frames == 1 {
                initial_synced.send(()).unwrap();
            }
            if frames == 3 {
                let _ = control_applied.send(());
                stop.stop();
            }
        },
    );
    peer.join().unwrap();
    assert_eq!(result.0, Err(ReadFailure::Stopped));
    assert_eq!(frames, 3);
    assert!(
        outcome.recv_timeout(TEST_IO_BUDGET).unwrap(),
        "the next grant frame must complete while the Product view is opening"
    );
}

fn request_for_head(socket: &mut PeerSocket, conversation: &str) -> RequestFrame {
    let read = request(socket);
    assert_eq!(
        read.method,
        nessa_contract_sessions::methods::names::SESSIONS_GET_RECORDS_HEAD
    );
    assert_eq!(read.params["sessionId"], conversation);
    read
}

fn answer_empty_records_head(socket: &mut PeerSocket, read: RequestFrame, scope: &Scope) {
    send(
        socket,
        OutgoingMessage::Response(
            ResponseFrame::success(&read.id, &json!({"scope": wire_scope(scope), "head": "0"}))
                .unwrap(),
        ),
    );
}

fn reply_to_grant_follow(socket: &mut PeerSocket) {
    answer_grant_follow(socket).unwrap();
}

fn grant_frame(socket: &mut PeerSocket, position: usize, entry: Option<(&str, bool)>) {
    let revision = position.to_string();
    let grants: Vec<_> = entry
        .into_iter()
        .map(|(conversation, absent)| (conversation, (!absent).then_some(revision.as_str())))
        .collect();
    tell_grants(
        socket,
        &format!("grant-log:{position}"),
        position == 1,
        &grants,
    );
}

#[cfg(feature = "joined-record-pilot")]
#[path = "grant_history.rs"]
mod grant_history;
