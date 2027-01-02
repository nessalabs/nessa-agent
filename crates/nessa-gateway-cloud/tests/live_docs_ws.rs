use async_trait::async_trait;
use axum::http::StatusCode;
use futures_util::{SinkExt, StreamExt};
use nessa_auth::{
    application::{
        dto::CredentialTransitionDto,
        origin::CredentialOrigin,
        ports::{
            AccessError, AccessReader, AccessSnapshot, Clock as AuthClock, CredentialEvidence,
            CredentialVerifier, Decision, PersonStanding, PolicyEvaluator, PortFuture,
            VerifiedCredential,
        },
        revocation::CredentialRevocation,
        session::AuthenticatedSession,
    },
    domain::{
        Action, AppNamespace, AudienceId, AuthContext, Credential, CredentialId, Grant, Initiator,
        IssuanceCause, Membership, MembershipId, MembershipRole, MembershipStatus, OrganizationId,
        PrincipalId, PrincipalKind, Resource, ResourceId,
    },
};
use nessa_browser_sessions::served_origin::ServedOrigin;
use nessa_docs::{
    application::{AccessAsk, DocMerge, DocPorts, LiveDocs},
    domain::{DocId, PersonId, WriterId},
    infrastructure::YrsMerge,
    stand_ins::{ManualClock, MemoryAccess, MemoryDocLog, MemoryVersions},
};
use nessa_docs_core::binary_sync::{SyncErrorCode, SyncFrame, SyncMessage};
use nessa_gateway_cloud::live_docs::{
    binary_ws_router, BinaryDocTickets, BinaryLibraryDoor, BinaryWsAuth, DocHub, DocOwner,
    MemoryTicketRedemptions, LIVE_DOCS_TICKET_PATH, LIVE_DOCS_WS_PATH,
};
use nessa_product_values::SharedRefusal;
use nessa_timer::clock;
use serde_json::Value;
use std::{
    net::SocketAddr,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};
use tokio_tungstenite::{connect_async, tungstenite::Message as WsMessage};
use uuid::Uuid;

fn owner(person: &str) -> DocOwner {
    DocOwner {
        organization: OrganizationId::new("org").unwrap(),
        principal: PrincipalId::new(person).unwrap(),
        app: AppNamespace::DEFAULT,
        surface: "desktop".into(),
    }
}

fn gateway_resource() -> Resource {
    Resource::new(
        OrganizationId::new("org").unwrap(),
        ResourceId::new("gw-1").unwrap(),
    )
}

fn docs_action(name: &'static str) -> Action {
    Action::new(name).unwrap()
}

struct TestClock(AtomicU64);

impl AuthClock for TestClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst) * 1000
    }
}

struct TestVerifier {
    credential_id: CredentialId,
    expires_at: Option<u64>,
}

impl CredentialVerifier for TestVerifier {
    fn verify<'a>(
        &'a self,
        evidence: &'a CredentialEvidence,
        _audience: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedCredential> {
        let ok = evidence.expose_bytes() == b"valid-token";
        let id = self.credential_id.clone();
        let expires_at = self.expires_at;
        Box::pin(async move {
            if ok {
                Ok(VerifiedCredential {
                    credential_id: id,
                    expires_at,
                })
            } else {
                Err(AccessError::InvalidCredential)
            }
        })
    }
}

struct TestAccess {
    snapshot: Mutex<AccessSnapshot>,
}

impl AccessReader for TestAccess {
    fn read<'a>(&'a self, _credential: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
        let snapshot = self.snapshot.lock().unwrap().clone();
        Box::pin(async move { Ok(snapshot) })
    }
}

struct TestPolicy {
    allow_read: AtomicBool,
    allow_change: AtomicBool,
}

impl PolicyEvaluator for TestPolicy {
    fn evaluate(
        &self,
        _context: &AuthContext,
        action: &Action,
        _resource: &Resource,
        snapshot: &AccessSnapshot,
    ) -> Result<Decision, AccessError> {
        if snapshot.credential.revoked_at().is_some() {
            return Err(AccessError::CredentialRevoked);
        }
        if snapshot.standing != PersonStanding::Active || !snapshot.membership.is_active() {
            return Err(AccessError::InactiveMembership);
        }
        let allowed = match action.as_str() {
            "session.enter" => true,
            "docs.read" => self.allow_read.load(Ordering::SeqCst),
            "docs.change" => self.allow_change.load(Ordering::SeqCst),
            _ => false,
        };
        Ok(if allowed {
            Decision::Allow
        } else {
            Decision::Deny
        })
    }
}

struct TestLibrary(AtomicBool);

#[async_trait]
impl BinaryLibraryDoor for TestLibrary {
    async fn open(&self, _session: &AuthenticatedSession) -> Result<(), SharedRefusal> {
        if self.0.load(Ordering::SeqCst) {
            Ok(())
        } else {
            Err(SharedRefusal::NotAllowed)
        }
    }
}

fn sample_snapshot(expires_at: Option<u64>) -> AccessSnapshot {
    let org = OrganizationId::new("org").unwrap();
    let principal = PrincipalId::new("alice").unwrap();
    let audience = AudienceId::new("gateway").unwrap();
    let resource = gateway_resource();
    let grants = vec![
        Grant::new(docs_action("docs.read"), resource.clone()),
        Grant::new(docs_action("docs.change"), resource),
    ];
    let credential = Credential::new(
        CredentialId::new("cred-1").unwrap(),
        principal.clone(),
        org.clone(),
        audience,
        10,
        expires_at,
        grants,
    )
    .unwrap();
    let issued = credential
        .issued(IssuanceCause::Bootstrap, Initiator::LocalOperator)
        .unwrap();
    let origin = CredentialOrigin::restore(
        CredentialTransitionDto::record(&issued, 1, 1, None),
        &credential,
    )
    .unwrap();
    let membership = Membership::new(
        MembershipId::new("member-1").unwrap(),
        principal,
        org,
        MembershipRole::Member,
        MembershipStatus::Active,
    );
    AccessSnapshot {
        origin,
        revocation: None,
        credential,
        membership,
        principal_kind: PrincipalKind::Human,
        standing: PersonStanding::Active,
        view_revision: None,
        revision: 1,
    }
}

fn setup_docs(initial: &str) -> (Arc<LiveDocs>, MemoryAccess, DocId) {
    let doc = DocId::new("ws-doc-1");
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
async fn binary_ws_route_authenticates_tickets_syncs_clients_and_isolates_doc_errors() {
    let (docs, _, doc) = setup_docs("hello");
    let hub = DocHub::new(docs, None);
    let tickets = Arc::new(BinaryDocTickets::new());
    let app = binary_ws_router(
        hub,
        tickets.clone(),
        None,
        ServedOrigin::Loopback,
        Duration::from_secs(5),
    );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let url = format!("ws://{addr}{LIVE_DOCS_WS_PATH}");

    let (mut bad_ws, _) = connect_async(&url).await.unwrap();
    bad_ws
        .send(WsMessage::Text(Uuid::new_v4().to_string().into()))
        .await
        .unwrap();
    let closed = bad_ws.next().await;
    assert!(matches!(closed, Some(Ok(WsMessage::Close(_))) | None));

    let alice_ticket = tickets.mint(owner("alice")).unwrap();
    let bob_ticket = tickets.mint(owner("bob")).unwrap();

    let (mut alice_ws, _) = connect_async(&url).await.unwrap();
    alice_ws
        .send(WsMessage::Text(alice_ticket.to_string().into()))
        .await
        .unwrap();
    let (mut bob_ws, _) = connect_async(&url).await.unwrap();
    bob_ws
        .send(WsMessage::Text(bob_ticket.to_string().into()))
        .await
        .unwrap();

    let join = SyncFrame::new(doc.as_str(), SyncMessage::sync_step_1([]).unwrap())
        .unwrap()
        .encode();
    alice_ws
        .send(WsMessage::Binary(join.clone().into()))
        .await
        .unwrap();
    let alice_reply = match alice_ws.next().await.unwrap().unwrap() {
        WsMessage::Binary(bytes) => SyncFrame::decode(&bytes).unwrap(),
        other => panic!("expected binary SyncStep2, got {other:?}"),
    };
    let (alice_writer, alice_state) = match alice_reply.message() {
        SyncMessage::SyncStep2 {
            writer,
            can_write,
            state,
            ..
        } => {
            assert!(*can_write);
            (*writer, state.as_bytes().to_vec())
        }
        other => panic!("expected SyncStep2, got {other:?}"),
    };

    let missing_join = SyncFrame::new("does-not-exist", SyncMessage::sync_step_1([]).unwrap())
        .unwrap()
        .encode();
    alice_ws
        .send(WsMessage::Binary(missing_join.into()))
        .await
        .unwrap();
    let err_reply = match alice_ws.next().await.unwrap().unwrap() {
        WsMessage::Binary(bytes) => SyncFrame::decode(&bytes).unwrap(),
        other => panic!("expected binary Error, got {other:?}"),
    };
    assert_eq!(err_reply.doc_id(), "does-not-exist");
    assert_eq!(
        err_reply.message(),
        &SyncMessage::error(SyncErrorCode::NotFound)
    );

    bob_ws.send(WsMessage::Binary(join.into())).await.unwrap();
    let bob_reply = match bob_ws.next().await.unwrap().unwrap() {
        WsMessage::Binary(bytes) => SyncFrame::decode(&bytes).unwrap(),
        other => panic!("expected binary SyncStep2, got {other:?}"),
    };
    let bob_state = match bob_reply.message() {
        SyncMessage::SyncStep2 { state, .. } => state.as_bytes().to_vec(),
        other => panic!("expected SyncStep2, got {other:?}"),
    };

    let mut alice_doc = YrsMerge.open(WriterId::new(alice_writer)).unwrap();
    alice_doc.merge(&alice_state).unwrap();
    assert_eq!(alice_doc.text(), "hello");

    let mut bob_doc = YrsMerge.open(WriterId::new(2)).unwrap();
    bob_doc.merge(&bob_state).unwrap();
    assert_eq!(bob_doc.text(), "hello");

    let awareness = SyncFrame::new(
        doc.as_str(),
        SyncMessage::awareness(0, b"cursor:3".to_vec()).unwrap(),
    )
    .unwrap()
    .encode();
    alice_ws
        .send(WsMessage::Binary(awareness.into()))
        .await
        .unwrap();
    let bob_msg = clock::timeout(Duration::from_secs(2), bob_ws.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let bob_frame = match bob_msg {
        WsMessage::Binary(bytes) => SyncFrame::decode(&bytes).unwrap(),
        other => panic!("expected binary awareness, got {other:?}"),
    };
    assert_eq!(
        bob_frame.message(),
        &SyncMessage::awareness(alice_writer, b"cursor:3".to_vec()).unwrap()
    );

    let _ = alice_ws.close(None).await;
    let _ = bob_ws.close(None).await;
    server.abort();
}

async fn post_ticket(addr: SocketAddr, token: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let request = format!(
        "POST {LIVE_DOCS_TICKET_PATH} HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {token}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).await.unwrap();
    let text = String::from_utf8(raw).unwrap();
    let (head, body) = text.split_once("\r\n\r\n").unwrap();
    let status = head
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse::<u16>()
        .unwrap();
    (status, body.to_owned())
}

#[tokio::test]
async fn issue_ticket_enforces_expiry_cedar_library_door_and_preserves_identity() {
    let (docs, _, _) = setup_docs("hello");
    let hub = DocHub::new(docs, None);
    let tickets = Arc::new(BinaryDocTickets::new());
    let access = Arc::new(TestAccess {
        snapshot: Mutex::new(sample_snapshot(Some(200))),
    });
    let policy = Arc::new(TestPolicy {
        allow_read: AtomicBool::new(true),
        allow_change: AtomicBool::new(true),
    });
    let library = Arc::new(TestLibrary(AtomicBool::new(true)));
    let clock = Arc::new(TestClock(AtomicU64::new(100)));
    let auth = BinaryWsAuth {
        verifier: Arc::new(TestVerifier {
            credential_id: CredentialId::new("cred-1").unwrap(),
            expires_at: Some(200),
        }),
        access: access.clone(),
        policy: policy.clone(),
        clock: clock.clone(),
        audience: AudienceId::new("gateway").unwrap(),
        gateway: gateway_resource(),
        library: library.clone(),
        revisions: None,
        closing: None,
        recheck_interval: Duration::from_secs(30),
    };
    let app = binary_ws_router(
        hub,
        tickets.clone(),
        Some(auth),
        ServedOrigin::Loopback,
        Duration::from_secs(5),
    );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let (status, body) = post_ticket(addr, "valid-token").await;
    assert_eq!(status, StatusCode::OK.as_u16());
    let parsed: Value = serde_json::from_str(&body).unwrap();
    let ticket = parsed["ticket"].as_str().unwrap();
    let (minted_owner, _) = tickets.take(ticket).await.unwrap();
    assert_eq!(minted_owner.app, AppNamespace::DEFAULT);
    assert_eq!(minted_owner.surface, "cred-1");

    policy.allow_read.store(false, Ordering::SeqCst);
    let (status, _) = post_ticket(addr, "valid-token").await;
    assert_eq!(status, StatusCode::FORBIDDEN.as_u16());
    policy.allow_read.store(true, Ordering::SeqCst);

    library.0.store(false, Ordering::SeqCst);
    let (status, _) = post_ticket(addr, "valid-token").await;
    assert_eq!(status, StatusCode::FORBIDDEN.as_u16());
    library.0.store(true, Ordering::SeqCst);

    clock.0.store(250, Ordering::SeqCst);
    let (status, _) = post_ticket(addr, "valid-token").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED.as_u16());

    server.abort();
}

#[tokio::test]
async fn mid_session_revocation_closes_binary_ws_and_denied_change_is_per_doc_error() {
    let (docs, _, doc) = setup_docs("hello");
    let hub = DocHub::new(docs, None);
    let tickets = Arc::new(BinaryDocTickets::new());
    let access = Arc::new(TestAccess {
        snapshot: Mutex::new(sample_snapshot(Some(500))),
    });
    let policy = Arc::new(TestPolicy {
        allow_read: AtomicBool::new(true),
        allow_change: AtomicBool::new(false),
    });
    let clock = Arc::new(TestClock(AtomicU64::new(100)));
    let auth = BinaryWsAuth {
        verifier: Arc::new(TestVerifier {
            credential_id: CredentialId::new("cred-1").unwrap(),
            expires_at: Some(500),
        }),
        access: access.clone(),
        policy: policy.clone(),
        clock: clock.clone(),
        audience: AudienceId::new("gateway").unwrap(),
        gateway: gateway_resource(),
        library: Arc::new(TestLibrary(AtomicBool::new(true))),
        revisions: None,
        closing: None,
        recheck_interval: Duration::from_millis(50),
    };
    let app = binary_ws_router(
        hub,
        tickets.clone(),
        Some(auth),
        ServedOrigin::Loopback,
        Duration::from_secs(5),
    );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let (status, body) = post_ticket(addr, "valid-token").await;
    assert_eq!(status, StatusCode::OK.as_u16());
    let resp: Value = serde_json::from_str(&body).unwrap();
    let ticket = resp["ticket"].as_str().unwrap().to_owned();

    let (mut ws, _) = connect_async(format!("ws://{addr}{LIVE_DOCS_WS_PATH}"))
        .await
        .unwrap();
    ws.send(WsMessage::Text(ticket.into())).await.unwrap();

    let join = SyncFrame::new(doc.as_str(), SyncMessage::sync_step_1([]).unwrap())
        .unwrap()
        .encode();
    ws.send(WsMessage::Binary(join.into())).await.unwrap();
    let step2 = match ws.next().await.unwrap().unwrap() {
        WsMessage::Binary(bytes) => SyncFrame::decode(&bytes).unwrap(),
        other => panic!("expected SyncStep2, got {other:?}"),
    };
    assert!(matches!(step2.message(), SyncMessage::SyncStep2 { .. }));

    let update = SyncFrame::new(doc.as_str(), SyncMessage::update(0, vec![1, 2]).unwrap())
        .unwrap()
        .encode();
    ws.send(WsMessage::Binary(update.into())).await.unwrap();
    let denied = match ws.next().await.unwrap().unwrap() {
        WsMessage::Binary(bytes) => SyncFrame::decode(&bytes).unwrap(),
        other => panic!("expected Error frame, got {other:?}"),
    };
    assert_eq!(
        denied.message(),
        &SyncMessage::error(SyncErrorCode::Forbidden)
    );

    {
        let mut snap = access.snapshot.lock().unwrap();
        let transition = snap
            .credential
            .revoke(120, Initiator::LocalOperator)
            .unwrap()
            .unwrap();
        let revocation = CredentialRevocation::restore(
            CredentialTransitionDto::record(&transition, 2, 2, None),
            &snap.credential,
        )
        .unwrap();
        snap.revocation = Some(revocation);
        snap.revision = 2;
    }

    let awareness = SyncFrame::new(
        doc.as_str(),
        SyncMessage::awareness(0, b"cursor:9".to_vec()).unwrap(),
    )
    .unwrap()
    .encode();
    let closed = clock::timeout(Duration::from_secs(2), async {
        loop {
            tokio::select! {
                _ = clock::sleep(Duration::from_millis(10)) => {
                    if ws.send(WsMessage::Binary(awareness.clone().into())).await.is_err() {
                        return true;
                    }
                }
                msg = ws.next() => {
                    if matches!(msg, Some(Ok(WsMessage::Close(_))) | Some(Err(_)) | None) {
                        return true;
                    }
                }
            }
        }
    })
    .await
    .unwrap();
    assert!(closed);
    server.abort();
}

#[tokio::test]
async fn revoked_between_ticket_issue_and_redemption_closes_immediately() {
    let (docs, _, _) = setup_docs("hello");
    let hub = DocHub::new(docs, None);
    let tickets = Arc::new(BinaryDocTickets::new());
    let access = Arc::new(TestAccess {
        snapshot: Mutex::new(sample_snapshot(Some(500))),
    });
    let policy = Arc::new(TestPolicy {
        allow_read: AtomicBool::new(true),
        allow_change: AtomicBool::new(true),
    });
    let clock = Arc::new(TestClock(AtomicU64::new(100)));
    let auth = BinaryWsAuth {
        verifier: Arc::new(TestVerifier {
            credential_id: CredentialId::new("cred-1").unwrap(),
            expires_at: Some(500),
        }),
        access: access.clone(),
        policy,
        clock,
        audience: AudienceId::new("gateway").unwrap(),
        gateway: gateway_resource(),
        library: Arc::new(TestLibrary(AtomicBool::new(true))),
        revisions: None,
        closing: None,
        recheck_interval: Duration::from_secs(60),
    };
    let app = binary_ws_router(
        hub,
        tickets,
        Some(auth),
        ServedOrigin::Loopback,
        Duration::from_secs(5),
    );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let (status, body) = post_ticket(addr, "valid-token").await;
    assert_eq!(status, StatusCode::OK.as_u16());
    let resp: Value = serde_json::from_str(&body).unwrap();
    let ticket = resp["ticket"].as_str().unwrap().to_owned();

    {
        let mut snap = access.snapshot.lock().unwrap();
        let transition = snap
            .credential
            .revoke(120, Initiator::LocalOperator)
            .unwrap()
            .unwrap();
        let revocation = CredentialRevocation::restore(
            CredentialTransitionDto::record(&transition, 2, 2, None),
            &snap.credential,
        )
        .unwrap();
        snap.revocation = Some(revocation);
        snap.revision = 2;
    }

    let (mut ws, _) = connect_async(format!("ws://{addr}{LIVE_DOCS_WS_PATH}"))
        .await
        .unwrap();
    ws.send(WsMessage::Text(ticket.into())).await.unwrap();
    let closed = clock::timeout(Duration::from_secs(2), ws.next())
        .await
        .unwrap();
    assert!(matches!(closed, Some(Ok(WsMessage::Close(_))) | None));
    server.abort();
}

#[tokio::test]
async fn cross_pod_signed_tickets_mint_redeem_reject_tamper_expiry_and_replay() {
    let secret = b"multi-pod-shared-hmac-secret-32b";
    let redemptions = Arc::new(MemoryTicketRedemptions::default());
    let pod_a = BinaryDocTickets::with_secret(secret, redemptions.clone());
    let pod_b = BinaryDocTickets::with_secret(secret, redemptions.clone());
    let pod_c = BinaryDocTickets::with_secret(
        b"different-pod-hmac-secret-32byte",
        Arc::new(MemoryTicketRedemptions::default()),
    );

    let expected = owner("alice");
    let ticket = pod_a.mint(expected.clone()).unwrap();
    assert!(pod_c.take(&ticket).await.is_none());

    let (payload, tag) = ticket.split_once('.').unwrap();
    let mut bad_payload = payload.as_bytes().to_vec();
    bad_payload[0] = if bad_payload[0] == b'A' { b'B' } else { b'A' };
    let tampered_payload = format!("{}.{tag}", String::from_utf8(bad_payload).unwrap());
    assert!(pod_b.take(&tampered_payload).await.is_none());

    let mut bad_tag = tag.as_bytes().to_vec();
    bad_tag[0] = if bad_tag[0] == b'A' { b'B' } else { b'A' };
    let tampered_tag = format!("{payload}.{}", String::from_utf8(bad_tag).unwrap());
    assert!(pod_b.take(&tampered_tag).await.is_none());

    let (redeemed, session) = pod_b.take(&ticket).await.unwrap();
    assert_eq!(redeemed.organization, expected.organization);
    assert_eq!(redeemed.principal, expected.principal);
    assert_eq!(redeemed.app, expected.app);
    assert_eq!(redeemed.surface, expected.surface);
    assert!(session.is_none());
    assert!(pod_b.take(&ticket).await.is_none());
    assert!(pod_a.take(&ticket).await.is_none());

    let raced = pod_a.mint(owner("alice")).unwrap();
    let (res_a, res_b) = tokio::join!(pod_a.take(&raced), pod_b.take(&raced));
    assert_eq!(
        usize::from(res_a.is_some()) + usize::from(res_b.is_some()),
        1
    );

    let short_a =
        BinaryDocTickets::with_secret(secret, redemptions).with_ttl(Duration::from_millis(15));
    let expired = short_a.mint(owner("bob")).unwrap();
    clock::sleep(Duration::from_millis(35)).await;
    assert!(pod_b.take(&expired).await.is_none());
}

#[tokio::test]
async fn cross_pod_ws_upgrade_redeems_ticket_from_pod_a_on_pod_b_and_enforces_standing() {
    let (docs, _, doc) = setup_docs("cross-pod");
    let hub = DocHub::new(docs, None);
    let secret = b"cross-pod-live-docs-ticket-key-1";
    let redemptions = Arc::new(MemoryTicketRedemptions::default());
    let tickets_a = Arc::new(BinaryDocTickets::with_secret(secret, redemptions.clone()));
    let tickets_b = Arc::new(BinaryDocTickets::with_secret(secret, redemptions));
    let access = Arc::new(TestAccess {
        snapshot: Mutex::new(sample_snapshot(Some(500))),
    });
    let policy = Arc::new(TestPolicy {
        allow_read: AtomicBool::new(true),
        allow_change: AtomicBool::new(true),
    });
    let test_clock = Arc::new(TestClock(AtomicU64::new(100)));
    let auth = BinaryWsAuth {
        verifier: Arc::new(TestVerifier {
            credential_id: CredentialId::new("cred-1").unwrap(),
            expires_at: Some(500),
        }),
        access: access.clone(),
        policy,
        clock: test_clock,
        audience: AudienceId::new("gateway").unwrap(),
        gateway: gateway_resource(),
        library: Arc::new(TestLibrary(AtomicBool::new(true))),
        revisions: None,
        closing: None,
        recheck_interval: Duration::from_secs(60),
    };
    let app_a = binary_ws_router(
        hub.clone(),
        tickets_a,
        Some(auth.clone()),
        ServedOrigin::Loopback,
        Duration::from_secs(5),
    );
    let app_b = binary_ws_router(
        hub,
        tickets_b,
        Some(auth),
        ServedOrigin::Loopback,
        Duration::from_secs(5),
    );

    let listener_a = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr_a = listener_a.local_addr().unwrap();
    let server_a = tokio::spawn(async move {
        let _ = axum::serve(listener_a, app_a).await;
    });
    let listener_b = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr_b = listener_b.local_addr().unwrap();
    let server_b = tokio::spawn(async move {
        let _ = axum::serve(listener_b, app_b).await;
    });

    let (status, body) = post_ticket(addr_a, "valid-token").await;
    assert_eq!(status, StatusCode::OK.as_u16());
    let resp: Value = serde_json::from_str(&body).unwrap();
    let ticket = resp["ticket"].as_str().unwrap().to_owned();

    let (mut ws, _) = connect_async(format!("ws://{addr_b}{LIVE_DOCS_WS_PATH}"))
        .await
        .unwrap();
    ws.send(WsMessage::Text(ticket.clone().into()))
        .await
        .unwrap();
    let join = SyncFrame::new(doc.as_str(), SyncMessage::sync_step_1([]).unwrap())
        .unwrap()
        .encode();
    ws.send(WsMessage::Binary(join.into())).await.unwrap();
    let step2 = match ws.next().await.unwrap().unwrap() {
        WsMessage::Binary(bytes) => SyncFrame::decode(&bytes).unwrap(),
        other => panic!("expected SyncStep2 on Pod B, got {other:?}"),
    };
    assert!(matches!(step2.message(), SyncMessage::SyncStep2 { .. }));
    let _ = ws.close(None).await;

    let (mut replay_ws_b, _) = connect_async(format!("ws://{addr_b}{LIVE_DOCS_WS_PATH}"))
        .await
        .unwrap();
    replay_ws_b
        .send(WsMessage::Text(ticket.clone().into()))
        .await
        .unwrap();
    let closed_b = clock::timeout(Duration::from_secs(2), replay_ws_b.next())
        .await
        .unwrap();
    assert!(matches!(closed_b, Some(Ok(WsMessage::Close(_))) | None));

    let (mut replay_ws_a, _) = connect_async(format!("ws://{addr_a}{LIVE_DOCS_WS_PATH}"))
        .await
        .unwrap();
    replay_ws_a
        .send(WsMessage::Text(ticket.into()))
        .await
        .unwrap();
    let closed_a = clock::timeout(Duration::from_secs(2), replay_ws_a.next())
        .await
        .unwrap();
    assert!(matches!(closed_a, Some(Ok(WsMessage::Close(_))) | None));

    let (status, body) = post_ticket(addr_a, "valid-token").await;
    assert_eq!(status, StatusCode::OK.as_u16());
    let resp: Value = serde_json::from_str(&body).unwrap();
    let ticket_before_revoke = resp["ticket"].as_str().unwrap().to_owned();
    {
        let mut snap = access.snapshot.lock().unwrap();
        let transition = snap
            .credential
            .revoke(120, Initiator::LocalOperator)
            .unwrap()
            .unwrap();
        let revocation = CredentialRevocation::restore(
            CredentialTransitionDto::record(&transition, 2, 2, None),
            &snap.credential,
        )
        .unwrap();
        snap.revocation = Some(revocation);
        snap.revision = 2;
    }
    let (mut revoked_ws, _) = connect_async(format!("ws://{addr_b}{LIVE_DOCS_WS_PATH}"))
        .await
        .unwrap();
    revoked_ws
        .send(WsMessage::Text(ticket_before_revoke.into()))
        .await
        .unwrap();
    let closed = clock::timeout(Duration::from_secs(2), revoked_ws.next())
        .await
        .unwrap();
    assert!(matches!(closed, Some(Ok(WsMessage::Close(_))) | None));

    server_a.abort();
    server_b.abort();
}

#[tokio::test]
async fn cross_pod_enforces_earlier_proof_expiry_pre_upgrade_and_mid_session() {
    let (docs, _, doc) = setup_docs("expiry-check");
    let hub = DocHub::new(docs, None);
    let secret = b"cross-pod-proof-expiry-secret-32";
    let redemptions = Arc::new(MemoryTicketRedemptions::default());
    let tickets_a = Arc::new(BinaryDocTickets::with_secret(secret, redemptions.clone()));
    let tickets_b = Arc::new(BinaryDocTickets::with_secret(secret, redemptions));
    let access = Arc::new(TestAccess {
        snapshot: Mutex::new(sample_snapshot(Some(500))),
    });
    let policy = Arc::new(TestPolicy {
        allow_read: AtomicBool::new(true),
        allow_change: AtomicBool::new(true),
    });
    let test_clock = Arc::new(TestClock(AtomicU64::new(100)));
    let auth = BinaryWsAuth {
        verifier: Arc::new(TestVerifier {
            credential_id: CredentialId::new("cred-1").unwrap(),
            expires_at: Some(200),
        }),
        access,
        policy,
        clock: test_clock.clone(),
        audience: AudienceId::new("gateway").unwrap(),
        gateway: gateway_resource(),
        library: Arc::new(TestLibrary(AtomicBool::new(true))),
        revisions: None,
        closing: None,
        recheck_interval: Duration::from_secs(60),
    };
    let app_a = binary_ws_router(
        hub.clone(),
        tickets_a,
        Some(auth.clone()),
        ServedOrigin::Loopback,
        Duration::from_secs(5),
    );
    let app_b = binary_ws_router(
        hub,
        tickets_b,
        Some(auth),
        ServedOrigin::Loopback,
        Duration::from_secs(5),
    );

    let listener_a = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr_a = listener_a.local_addr().unwrap();
    let server_a = tokio::spawn(async move {
        let _ = axum::serve(listener_a, app_a).await;
    });
    let listener_b = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr_b = listener_b.local_addr().unwrap();
    let server_b = tokio::spawn(async move {
        let _ = axum::serve(listener_b, app_b).await;
    });

    let (status, body) = post_ticket(addr_a, "valid-token").await;
    assert_eq!(status, StatusCode::OK.as_u16());
    let mid_ticket = serde_json::from_str::<Value>(&body).unwrap()["ticket"]
        .as_str()
        .unwrap()
        .to_owned();

    let (status, body) = post_ticket(addr_a, "valid-token").await;
    assert_eq!(status, StatusCode::OK.as_u16());
    let pre_ticket = serde_json::from_str::<Value>(&body).unwrap()["ticket"]
        .as_str()
        .unwrap()
        .to_owned();

    let (mut ws, _) = connect_async(format!("ws://{addr_b}{LIVE_DOCS_WS_PATH}"))
        .await
        .unwrap();
    ws.send(WsMessage::Text(mid_ticket.into())).await.unwrap();
    let join = SyncFrame::new(doc.as_str(), SyncMessage::sync_step_1([]).unwrap())
        .unwrap()
        .encode();
    ws.send(WsMessage::Binary(join.into())).await.unwrap();
    let step2 = match ws.next().await.unwrap().unwrap() {
        WsMessage::Binary(bytes) => SyncFrame::decode(&bytes).unwrap(),
        other => panic!("expected SyncStep2 on Pod B, got {other:?}"),
    };
    assert!(matches!(step2.message(), SyncMessage::SyncStep2 { .. }));

    test_clock.0.store(250, Ordering::SeqCst);

    let update = SyncFrame::new(doc.as_str(), SyncMessage::update(0, vec![1, 2]).unwrap())
        .unwrap()
        .encode();
    ws.send(WsMessage::Binary(update.into())).await.unwrap();
    let closed = clock::timeout(Duration::from_secs(2), ws.next())
        .await
        .unwrap();
    assert!(matches!(closed, Some(Ok(WsMessage::Close(_))) | None));

    let (mut pre_ws, _) = connect_async(format!("ws://{addr_b}{LIVE_DOCS_WS_PATH}"))
        .await
        .unwrap();
    pre_ws
        .send(WsMessage::Text(pre_ticket.into()))
        .await
        .unwrap();
    let pre_closed = clock::timeout(Duration::from_secs(2), pre_ws.next())
        .await
        .unwrap();
    assert!(matches!(pre_closed, Some(Ok(WsMessage::Close(_))) | None));

    server_a.abort();
    server_b.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn sql_ticket_redemptions_sqlite_enforces_single_use_and_prunes_expired() {
    use nessa_data::{Epoch, SqlStore};
    use nessa_gateway_cloud::live_docs::{
        SqlTicketRedemptions, TicketRedemptions, TICKET_REDEMPTIONS_SCHEMA,
    };

    let dir = tempfile::tempdir().unwrap();
    let db_dir = dir.path().join("db");
    std::fs::create_dir(&db_dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&db_dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let path = db_dir.join("tickets.sqlite3");
    let store = SqlStore::sqlite(&path, TICKET_REDEMPTIONS_SCHEMA, Epoch::new(1).unwrap()).unwrap();
    let redemptions = Arc::new(SqlTicketRedemptions::new(store));
    let secret = b"shared-sqlite-ticket-secret-32b!";
    let pod_a = BinaryDocTickets::with_secret(secret, redemptions.clone());
    let pod_b = BinaryDocTickets::with_secret(secret, redemptions.clone());

    let ticket = pod_a.mint(owner("alice")).unwrap();
    let (redeemed_owner, _) = pod_b.take(&ticket).await.expect("pod B should redeem");
    assert_eq!(redeemed_owner.principal.as_str(), "alice");
    assert!(
        pod_a.take(&ticket).await.is_none(),
        "pod A replay must be rejected"
    );
    assert!(
        pod_b.take(&ticket).await.is_none(),
        "pod B replay must be rejected"
    );

    let expired_nonce = Uuid::new_v4();
    assert!(!redemptions.consume(expired_nonce, 1_000, 1_000).await);
    let active_nonce = Uuid::new_v4();
    let base_exp = 1_000_000u64;
    assert!(
        redemptions
            .consume(active_nonce, base_exp, base_exp - 10_000)
            .await
    );
    assert!(
        !redemptions
            .consume(active_nonce, base_exp, base_exp - 5_000)
            .await
    );

    for _ in 0..64 {
        let _ = redemptions
            .consume(Uuid::new_v4(), base_exp + 120_000, base_exp + 60_000)
            .await;
    }
    assert!(
        !redemptions
            .consume(active_nonce, base_exp, base_exp - 1)
            .await,
        "nonce within prune grace window must still reject clock-skewed replay"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn sql_ticket_redemptions_postgres_prevents_cross_pod_replay() {
    use nessa_data::{BlockingDatabase, Epoch, PoolOptions, PostgresTarget, SqlStore};
    use nessa_gateway_cloud::live_docs::{SqlTicketRedemptions, TICKET_REDEMPTIONS_SCHEMA};

    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        eprintln!("NESSA_POSTGRES_URL is not set; Postgres ticket redemptions contract skipped");
        return;
    };
    let namespace = format!("live_doc_tickets_{}", Uuid::new_v4().simple());
    let (store_a, store_b) = tokio::task::spawn_blocking(move || {
        let db = BlockingDatabase::open(&url, PoolOptions::default()).unwrap();
        let target = PostgresTarget {
            database: db,
            schema: namespace,
        };
        let a =
            SqlStore::postgres(&target, TICKET_REDEMPTIONS_SCHEMA, Epoch::new(1).unwrap()).unwrap();
        let b =
            SqlStore::postgres(&target, TICKET_REDEMPTIONS_SCHEMA, Epoch::new(1).unwrap()).unwrap();
        (a, b)
    })
    .await
    .unwrap();

    let secret = b"shared-postgres-ticket-secret32!";
    let pod_a = Arc::new(BinaryDocTickets::with_secret(
        secret,
        Arc::new(SqlTicketRedemptions::new(store_a)),
    ));
    let pod_b = Arc::new(BinaryDocTickets::with_secret(
        secret,
        Arc::new(SqlTicketRedemptions::new(store_b)),
    ));

    let ticket = pod_a.mint(owner("alice")).unwrap();
    let (redeemed_owner, _) = pod_b
        .take(&ticket)
        .await
        .expect("pod B must redeem ticket minted by pod A");
    assert_eq!(redeemed_owner.principal.as_str(), "alice");
    assert!(
        pod_a.take(&ticket).await.is_none(),
        "pod A must reject replay of ticket already redeemed by pod B"
    );

    let raced_ticket = pod_a.mint(owner("bob")).unwrap();
    let mut handles = Vec::new();
    for idx in 0..8 {
        let pod = if idx % 2 == 0 {
            pod_a.clone()
        } else {
            pod_b.clone()
        };
        let raced = raced_ticket.clone();
        handles.push(tokio::spawn(
            async move { pod.take(&raced).await.is_some() },
        ));
    }
    let mut winners = 0usize;
    for handle in handles {
        if handle.await.unwrap() {
            winners += 1;
        }
    }
    assert_eq!(winners, 1, "exactly one pod may redeem a ticket under race");
}

#[tokio::test]
async fn ticket_endpoint_handles_cors_preflight_and_headers_for_allowed_and_refused_origins() {
    use axum::body::Body;
    use axum::http::{header, Method, Request};
    use tower::ServiceExt;

    let (docs, _, _) = setup_docs("hello");
    let hub = DocHub::new(docs, None);
    let tickets = Arc::new(BinaryDocTickets::new());
    let auth = BinaryWsAuth {
        verifier: Arc::new(TestVerifier {
            credential_id: CredentialId::new("cred-1").unwrap(),
            expires_at: None,
        }),
        access: Arc::new(TestAccess {
            snapshot: Mutex::new(sample_snapshot(None)),
        }),
        policy: Arc::new(TestPolicy {
            allow_read: AtomicBool::new(true),
            allow_change: AtomicBool::new(true),
        }),
        clock: Arc::new(TestClock(AtomicU64::new(100))),
        audience: AudienceId::new("gateway").unwrap(),
        gateway: gateway_resource(),
        library: Arc::new(TestLibrary(AtomicBool::new(true))),
        revisions: None,
        closing: None,
        recheck_interval: Duration::from_secs(5),
    };
    let app = binary_ws_router(
        hub,
        tickets,
        Some(auth),
        ServedOrigin::Loopback,
        Duration::from_secs(5),
    );

    let allowed_origin = "http://localhost:1420";
    let preflight = Request::builder()
        .method(Method::OPTIONS)
        .uri(LIVE_DOCS_TICKET_PATH)
        .header(header::ORIGIN, allowed_origin)
        .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
        .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "authorization")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(preflight).await.unwrap();
    assert_eq!(res.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        res.headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .and_then(|v| v.to_str().ok()),
        Some(allowed_origin)
    );
    assert_eq!(
        res.headers()
            .get(header::ACCESS_CONTROL_ALLOW_CREDENTIALS)
            .and_then(|v| v.to_str().ok()),
        Some("true")
    );
    assert_eq!(
        res.headers()
            .get(header::ACCESS_CONTROL_ALLOW_METHODS)
            .and_then(|v| v.to_str().ok()),
        Some("POST, OPTIONS")
    );
    assert_eq!(
        res.headers()
            .get(header::ACCESS_CONTROL_ALLOW_HEADERS)
            .and_then(|v| v.to_str().ok()),
        Some("authorization, content-type")
    );
    assert_eq!(
        res.headers()
            .get(header::VARY)
            .and_then(|v| v.to_str().ok()),
        Some("origin")
    );

    let post_req = Request::builder()
        .method(Method::POST)
        .uri(LIVE_DOCS_TICKET_PATH)
        .header(header::ORIGIN, allowed_origin)
        .header(header::AUTHORIZATION, "Bearer valid-token")
        .body(Body::empty())
        .unwrap();
    let post_res = app.clone().oneshot(post_req).await.unwrap();
    assert_eq!(post_res.status(), StatusCode::OK);
    assert_eq!(
        post_res
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .and_then(|v| v.to_str().ok()),
        Some(allowed_origin)
    );
    assert_eq!(
        post_res
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_CREDENTIALS)
            .and_then(|v| v.to_str().ok()),
        Some("true")
    );
    assert_eq!(
        post_res
            .headers()
            .get(header::VARY)
            .and_then(|v| v.to_str().ok()),
        Some("origin")
    );

    let refused_preflight = Request::builder()
        .method(Method::OPTIONS)
        .uri(LIVE_DOCS_TICKET_PATH)
        .header(header::ORIGIN, "https://evil.example")
        .body(Body::empty())
        .unwrap();
    let refused_res = app.oneshot(refused_preflight).await.unwrap();
    assert_eq!(refused_res.status(), StatusCode::FORBIDDEN);
    assert!(refused_res
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        .is_none());
}
