use super::*;
use futures_util::{SinkExt, StreamExt};
use nessa_auth::{
    application::{
        credential_admin::AuthRevisionSource,
        dto::{
            CredentialLifecycleDto, CredentialTransitionDto, InitiatorDto, IssuanceCauseDto,
            RevocationCauseDto, TransitionCauseDto,
        },
        origin::CredentialOrigin,
        ports::{
            AccessSnapshot, CredentialEvidence, CredentialVerifier, PersonStanding, PortFuture,
            VerifiedCredential,
        },
        revocation::CredentialRevocation,
    },
    domain::{
        AppNamespace, Credential, CredentialId, Membership, MembershipId, MembershipRole,
        MembershipStatus, OrganizationId, PrincipalId, PrincipalKind, ResourceId,
    },
};
use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
use nessa_docs::{
    application::{AccessAsk, DocMerge, DocPorts, LiveDocs},
    domain::{DocId, PersonId, WriterId},
    infrastructure::YrsMerge,
    stand_ins::{ManualClock, MemoryAccess, MemoryDocLog, MemoryVersions},
};
use nessa_docs_core::binary_sync::{SyncFrame, SyncMessage};
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::Message as WsMessage};

fn owner(person: &str) -> DocOwner {
    DocOwner {
        organization: OrganizationId::new("org").unwrap(),
        principal: PrincipalId::new(person).unwrap(),
        app: AppNamespace::DEFAULT,
        surface: "desktop".into(),
    }
}

struct FixedClock(u64);
impl Clock for FixedClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0 * 1000
    }
}

struct StubAuth {
    snapshots: Mutex<HashMap<String, AccessSnapshot>>,
    tokens: Mutex<HashMap<String, CredentialId>>,
    subscribers: Mutex<Vec<std::sync::mpsc::Sender<u64>>>,
}

impl StubAuth {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            snapshots: Mutex::new(HashMap::new()),
            tokens: Mutex::new(HashMap::new()),
            subscribers: Mutex::new(Vec::new()),
        })
    }

    fn insert(&self, token: &str, snapshot: AccessSnapshot) {
        let id = snapshot.credential.id().clone();
        self.tokens
            .lock()
            .unwrap()
            .insert(token.to_owned(), id.clone());
        self.snapshots
            .lock()
            .unwrap()
            .insert(id.as_str().to_owned(), snapshot);
    }

    fn revoke(&self, credential_id: &str, revoked_at: u64) {
        let mut snapshots = self.snapshots.lock().unwrap();
        if let Some(snapshot) = snapshots.get_mut(credential_id) {
            let mut cred = snapshot.credential.clone();
            cred.revoke(revoked_at, nessa_auth::domain::Initiator::LocalOperator)
                .unwrap();
            let rev = CredentialRevocation::restore(
                CredentialTransitionDto {
                    sequence: 2,
                    revision: 2,
                    at: revoked_at,
                    credential_id: credential_id.to_owned(),
                    initiator: InitiatorDto::LocalOperator,
                    cause: TransitionCauseDto::Revoked {
                        cause: RevocationCauseDto::Explicit,
                    },
                    correlation: None,
                    before: Some(CredentialLifecycleDto {
                        issued_at: cred.issued_at(),
                        expires_at: cred.expires_at(),
                        revoked_at: None,
                    }),
                    after: CredentialLifecycleDto {
                        issued_at: cred.issued_at(),
                        expires_at: cred.expires_at(),
                        revoked_at: Some(revoked_at),
                    },
                },
                &cred,
            )
            .unwrap();
            snapshot.credential = cred;
            snapshot.revocation = Some(rev);
            snapshot.revision = 2;
        }
        drop(snapshots);
        let mut subs = self.subscribers.lock().unwrap();
        subs.retain(|tx| tx.send(2).is_ok());
    }
}

impl CredentialVerifier for StubAuth {
    fn verify<'a>(
        &'a self,
        evidence: &'a CredentialEvidence,
        _audience: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedCredential> {
        let token = String::from_utf8_lossy(evidence.expose_bytes()).into_owned();
        let found = self.tokens.lock().unwrap().get(&token).cloned();
        Box::pin(async move {
            let credential_id = found.ok_or(AccessError::InvalidCredential)?;
            Ok(VerifiedCredential {
                credential_id,
                expires_at: Some(1_000_000),
            })
        })
    }
}

impl AccessReader for StubAuth {
    fn read<'a>(&'a self, credential: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
        let found = self
            .snapshots
            .lock()
            .unwrap()
            .get(credential.as_str())
            .cloned();
        Box::pin(async move { found.ok_or(AccessError::InvalidCredential) })
    }
}

impl AuthRevisionSource for StubAuth {
    fn revision(&self) -> Result<u64, AccessError> {
        Ok(1)
    }

    fn subscribe(&self) -> Result<std::sync::mpsc::Receiver<u64>, AccessError> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.subscribers.lock().unwrap().push(tx);
        Ok(rx)
    }
}

fn make_snapshot(
    credential_id: &str,
    principal: &str,
    principal_kind: PrincipalKind,
    grants: Vec<Grant>,
) -> AccessSnapshot {
    let org = OrganizationId::new("org").unwrap();
    let cred_id = CredentialId::new(credential_id).unwrap();
    let principal_id = PrincipalId::new(principal).unwrap();
    let membership_id = MembershipId::new("mem-1").unwrap();
    let audience = AudienceId::new("nessa-gateway").unwrap();
    let credential = Credential::new(
        cred_id,
        principal_id.clone(),
        org.clone(),
        audience,
        100,
        Some(1_000_000),
        grants,
    )
    .unwrap();
    let origin = CredentialOrigin::restore(
        CredentialTransitionDto {
            sequence: 1,
            revision: 1,
            at: 100,
            credential_id: credential_id.to_owned(),
            initiator: InitiatorDto::LocalOperator,
            cause: TransitionCauseDto::Issued {
                cause: IssuanceCauseDto::Bootstrap,
            },
            correlation: None,
            before: None,
            after: CredentialLifecycleDto {
                issued_at: 100,
                expires_at: Some(1_000_000),
                revoked_at: None,
            },
        },
        &credential,
    )
    .unwrap();
    let membership = Membership::new(
        membership_id,
        principal_id,
        org,
        MembershipRole::Member,
        MembershipStatus::Active,
    );
    AccessSnapshot {
        origin,
        revocation: None,
        credential,
        membership,
        principal_kind,
        standing: PersonStanding::Active,
        view_revision: None,
        revision: 1,
    }
}

fn test_hub() -> (DocHub, DocId) {
    let doc = DocId::new("ws-doc-1");
    let access = MemoryAccess::default();
    for person in ["alice", "bob"] {
        access.allow(&doc, &PersonId::new(person), Some(AccessAsk::Write));
    }
    let versions = MemoryVersions::new(200);
    versions.publish(&doc, "hello");
    let docs = Arc::new(LiveDocs::new(DocPorts {
        merge: Arc::new(YrsMerge),
        log: Arc::new(MemoryDocLog::default()),
        versions: Arc::new(versions),
        access: Arc::new(access),
        clock: Arc::new(ManualClock::default()),
        document_bytes: 1024 * 1024,
    }));
    (DocHub::new(docs, None), doc)
}

fn test_auth(stub: Arc<StubAuth>) -> BinaryWsAuth {
    let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
    let gateway = Resource::new(
        OrganizationId::new("org").unwrap(),
        ResourceId::new("gw-1").unwrap(),
    );
    BinaryWsAuth {
        verifier: stub.clone(),
        access: stub.clone(),
        clock: Arc::new(FixedClock(200)),
        policy: policy.clone(),
        grant_policy: policy,
        gateway,
        audience: AudienceId::new("nessa-gateway").unwrap(),
        browser_sessions: None,
        revisions: Some(stub),
        library: None,
    }
}

#[test]
fn per_principal_ticket_quota_blocks_single_tenant_eviction() {
    let tickets = BinaryDocTickets::new();
    for _ in 0..MAX_PENDING_TICKETS_PER_PRINCIPAL {
        assert!(tickets.mint(owner("alice")).is_some());
    }
    assert!(tickets.mint(owner("alice")).is_none());
    assert!(tickets.mint(owner("bob")).is_some());
}

#[tokio::test]
async fn ticket_endpoint_enforces_cedar_grants_principal_kind_and_cors() {
    let (hub, _) = test_hub();
    let stub = StubAuth::new();
    let gateway = Resource::new(
        OrganizationId::new("org").unwrap(),
        ResourceId::new("gw-1").unwrap(),
    );
    let docs_read = Grant::new(Action::new("docs.read").unwrap(), gateway.clone());
    let sessions_read = Grant::new(Action::new("sessions.read").unwrap(), gateway);

    stub.insert(
        "human-with-docs",
        make_snapshot(
            "cred-human-ok",
            "alice",
            PrincipalKind::Human,
            vec![docs_read.clone()],
        ),
    );
    stub.insert(
        "human-without-docs",
        make_snapshot(
            "cred-human-no-docs",
            "alice",
            PrincipalKind::Human,
            vec![sessions_read],
        ),
    );
    stub.insert(
        "gateway-with-docs",
        make_snapshot(
            "cred-gateway",
            "alice",
            PrincipalKind::Gateway,
            vec![docs_read],
        ),
    );

    let app = router(
        hub,
        Arc::new(BinaryDocTickets::new()),
        Some(test_auth(stub)),
        ServedOrigin::Loopback,
        Duration::from_secs(5),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let _ = rustls::crypto::ring::default_provider().install_default();
    let client = reqwest::Client::new();
    let url = format!("http://{addr}{LIVE_DOCS_TICKET_PATH}");

    let preflight = client
        .request(reqwest::Method::OPTIONS, &url)
        .header("origin", "http://localhost:1420")
        .send()
        .await
        .unwrap();
    assert_eq!(preflight.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        preflight
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .unwrap(),
        "http://localhost:1420"
    );

    let no_grant = client
        .post(&url)
        .header(header::AUTHORIZATION, "Bearer human-without-docs")
        .send()
        .await
        .unwrap();
    assert_eq!(no_grant.status(), StatusCode::FORBIDDEN);

    let gateway_caller = client
        .post(&url)
        .header(header::AUTHORIZATION, "Bearer gateway-with-docs")
        .send()
        .await
        .unwrap();
    assert_eq!(gateway_caller.status(), StatusCode::FORBIDDEN);

    let allowed = client
        .post(&url)
        .header("origin", "http://localhost:1420")
        .header(header::AUTHORIZATION, "Bearer human-with-docs")
        .send()
        .await
        .unwrap();
    assert_eq!(allowed.status(), StatusCode::OK);
    assert_eq!(
        allowed
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .unwrap(),
        "http://localhost:1420"
    );
    server.abort();
}

#[tokio::test]
async fn active_binary_ws_closes_when_credential_is_revoked() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let (hub, _) = test_hub();
    let stub = StubAuth::new();
    let gateway = Resource::new(
        OrganizationId::new("org").unwrap(),
        ResourceId::new("gw-1").unwrap(),
    );
    let docs_read = Grant::new(Action::new("docs.read").unwrap(), gateway);
    stub.insert(
        "alice-tok",
        make_snapshot("cred-alice", "alice", PrincipalKind::Human, vec![docs_read]),
    );

    let tickets = Arc::new(BinaryDocTickets::new());
    let app = router(
        hub,
        tickets,
        Some(test_auth(stub.clone())),
        ServedOrigin::Loopback,
        Duration::from_secs(5),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let client = reqwest::Client::new();
    let mut sockets = Vec::new();
    for _ in 0..2 {
        let resp = client
            .post(format!("http://{addr}{LIVE_DOCS_TICKET_PATH}"))
            .header(header::AUTHORIZATION, "Bearer alice-tok")
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body: serde_json::Value = resp.json().await.unwrap();
        let ticket = body["ticket"].as_str().unwrap().to_owned();

        let (mut ws, _) = connect_async(format!("ws://{addr}{LIVE_DOCS_WS_PATH}"))
            .await
            .unwrap();
        ws.send(WsMessage::Text(ticket.into())).await.unwrap();
        sockets.push(ws);
    }

    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(
        stub.subscribers.lock().unwrap().len(),
        1,
        "all websocket connections must share a single revision subscriber"
    );
    stub.revoke("cred-alice", 201);

    for mut ws in sockets {
        let closed = clock::timeout(Duration::from_secs(2), ws.next())
            .await
            .expect("active ws must close promptly on revocation");
        assert!(matches!(closed, Some(Ok(WsMessage::Close(_))) | None));
    }
    server.abort();
}

#[tokio::test]
async fn binary_ws_route_authenticates_tickets_and_syncs_two_live_clients() {
    let (hub, doc) = test_hub();
    let tickets = Arc::new(BinaryDocTickets::new());
    let app = router(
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
    let alice_state = match alice_reply.message() {
        SyncMessage::SyncStep2(payload) => payload.as_bytes().to_vec(),
        other => panic!("expected SyncStep2, got {other:?}"),
    };

    bob_ws.send(WsMessage::Binary(join.into())).await.unwrap();
    let bob_reply = match bob_ws.next().await.unwrap().unwrap() {
        WsMessage::Binary(bytes) => SyncFrame::decode(&bytes).unwrap(),
        other => panic!("expected binary SyncStep2, got {other:?}"),
    };
    let bob_state = match bob_reply.message() {
        SyncMessage::SyncStep2(payload) => payload.as_bytes().to_vec(),
        other => panic!("expected SyncStep2, got {other:?}"),
    };

    let mut alice_doc = YrsMerge.open(WriterId::new(1)).unwrap();
    alice_doc.merge(&alice_state).unwrap();
    assert_eq!(alice_doc.text(), "hello");

    let mut bob_doc = YrsMerge.open(WriterId::new(2)).unwrap();
    bob_doc.merge(&bob_state).unwrap();
    assert_eq!(bob_doc.text(), "hello");

    let awareness = SyncFrame::new(
        doc.as_str(),
        SyncMessage::awareness(b"cursor:3".to_vec()).unwrap(),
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
        &SyncMessage::awareness(b"cursor:3".to_vec()).unwrap()
    );

    let _ = alice_ws.close(None).await;
    let _ = bob_ws.close(None).await;
    server.abort();
}

#[tokio::test]
async fn read_only_ws_client_cannot_send_update_frames_without_docs_change_grant() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let (hub, doc) = test_hub();
    let stub = StubAuth::new();
    let gateway = Resource::new(
        OrganizationId::new("org").unwrap(),
        ResourceId::new("gw-1").unwrap(),
    );
    let docs_read = Grant::new(Action::new("docs.read").unwrap(), gateway.clone());
    let docs_change = Grant::new(Action::new("docs.change").unwrap(), gateway);

    stub.insert(
        "alice-read-only",
        make_snapshot(
            "cred-read-only",
            "alice",
            PrincipalKind::Human,
            vec![docs_read.clone()],
        ),
    );
    stub.insert(
        "alice-writer",
        make_snapshot(
            "cred-writer",
            "alice",
            PrincipalKind::Human,
            vec![docs_read, docs_change],
        ),
    );

    let app = router(
        hub,
        Arc::new(BinaryDocTickets::new()),
        Some(test_auth(stub)),
        ServedOrigin::Loopback,
        Duration::from_secs(5),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let client = reqwest::Client::new();
    let ticket_for = |token: &'static str| {
        let client = client.clone();
        async move {
            let resp = client
                .post(format!("http://{addr}{LIVE_DOCS_TICKET_PATH}"))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .send()
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
            let body: serde_json::Value = resp.json().await.unwrap();
            body["ticket"].as_str().unwrap().to_owned()
        }
    };

    let join = SyncFrame::new(doc.as_str(), SyncMessage::sync_step_1([]).unwrap())
        .unwrap()
        .encode();

    let rw_ticket = ticket_for("alice-writer").await;
    let (mut rw_ws, _) = connect_async(format!("ws://{addr}{LIVE_DOCS_WS_PATH}"))
        .await
        .unwrap();
    rw_ws.send(WsMessage::Text(rw_ticket.into())).await.unwrap();
    rw_ws
        .send(WsMessage::Binary(join.clone().into()))
        .await
        .unwrap();
    let reply = rw_ws.next().await.unwrap().unwrap();
    let state = match reply {
        WsMessage::Binary(bytes) => match SyncFrame::decode(&bytes).unwrap().message() {
            SyncMessage::SyncStep2(payload) => payload.as_bytes().to_vec(),
            other => panic!("expected SyncStep2, got {other:?}"),
        },
        other => panic!("expected binary SyncStep2, got {other:?}"),
    };

    let mut local = YrsMerge
        .open(WriterId::new(nessa_docs_core::admission::number_from(
            2, true,
        )))
        .unwrap();
    local.merge(&state).unwrap();
    let delta = local
        .splice(&[nessa_docs_core::edits::Splice {
            at: 5,
            delete: 0,
            insert: " world".into(),
        }])
        .unwrap()
        .unwrap();
    let update = SyncFrame::new(doc.as_str(), SyncMessage::update(delta).unwrap())
        .unwrap()
        .encode();
    rw_ws
        .send(WsMessage::Binary(update.clone().into()))
        .await
        .unwrap();
    let ack = match clock::timeout(Duration::from_secs(2), rw_ws.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap()
    {
        WsMessage::Binary(bytes) => SyncFrame::decode(&bytes).unwrap(),
        other => panic!("expected Ack frame, got {other:?}"),
    };
    assert!(matches!(ack.message(), SyncMessage::Ack { .. }));

    let ro_ticket = ticket_for("alice-read-only").await;
    let (mut ro_ws, _) = connect_async(format!("ws://{addr}{LIVE_DOCS_WS_PATH}"))
        .await
        .unwrap();
    ro_ws.send(WsMessage::Text(ro_ticket.into())).await.unwrap();
    ro_ws.send(WsMessage::Binary(join.into())).await.unwrap();
    let _ = ro_ws.next().await.unwrap().unwrap();
    ro_ws.send(WsMessage::Binary(update.into())).await.unwrap();
    let closed = clock::timeout(Duration::from_secs(2), ro_ws.next())
        .await
        .expect("read-only update must close socket");
    assert!(
        matches!(
            closed,
            Some(Ok(WsMessage::Close(Some(ref frame)))) if frame.reason.as_str() == "forbidden"
        ),
        "expected forbidden close frame, got {closed:?}"
    );

    let _ = rw_ws.close(None).await;
    server.abort();
}
