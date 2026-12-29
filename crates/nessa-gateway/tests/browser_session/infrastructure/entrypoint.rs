use super::*;
use crate::browser_session::entrypoint;
use nessa_browser_sessions::served_origin::{PublicOrigin, ServedOrigin};
use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode},
    Json,
};
use nessa_auth::application::ports::{SessionEvidence, SessionVerifier};
use nessa_browser_session_store::{
    journal_fixture::{journal, journal_text, private_directory, write_journal},
    MemorySessions, PersistentSessions,
};
use nessa_browser_sessions::{
    application::{BrowserSessionVerifier, SessionStore},
    domain::value_objects::{BrowserSessionOrigin, BrowserSessionState, RemovalReason},
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{Notify, Semaphore};

fn headers() -> HeaderMap {
    let mut value = HeaderMap::new();
    value.insert(header::ORIGIN, "https://127.0.0.1:1443".parse().unwrap());
    value.insert(header::HOST, "127.0.0.1:1443".parse().unwrap());
    value.insert("x-nessa-browser", "1".parse().unwrap());
    value
}
fn session_origin(value: &str) -> BrowserSessionOrigin {
    BrowserSessionOrigin::new(value.to_owned()).unwrap()
}
fn with_cookie(value: &str) -> HeaderMap {
    let mut headers = headers();
    headers.insert(
        header::COOKIE,
        value.split(';').next().unwrap().parse().unwrap(),
    );
    headers
}

fn session_cookie(headers: &HeaderMap) -> Option<String> {
    ServedOrigin::Loopback
        .page_origin(headers)?
        .cookie(headers)
        .map(str::to_owned)
}

fn set_browser_sessions(state: &mut ProductRouteState, store: Arc<dyn SessionStore>) {
    state.browser.sessions = Some(store);
}

#[test]
fn browser_session_id_encoding_preserves_all_256_random_bits() {
    assert_eq!(entrypoint::encode_session_id([0; 32]), "0".repeat(64));
    assert_eq!(entrypoint::encode_session_id([u8::MAX; 32]), "f".repeat(64));
}

#[tokio::test]
async fn browser_session_verifier_rejects_forged_missing_foreign_and_expired_proof() {
    let credential_id = CredentialId::new("credential").unwrap();
    let store = MemorySessions::default();
    let id = "a".repeat(64);
    store
        .insert(
            id.clone(),
            BrowserSessionState::new(
                credential_id.clone(),
                session_origin("https://127.0.0.1:1443"),
                100,
            )
            .unwrap(),
            None,
            100,
        )
        .await
        .unwrap();
    let evidence = SessionEvidence::new(id.as_bytes().to_vec()).unwrap();
    let verifier = BrowserSessionVerifier {
        store: &store,
        expected_origin: "https://127.0.0.1:1443",
        served: &ServedOrigin::Loopback,
        now: 100,
    };
    assert_eq!(
        verifier
            .verify_session(&evidence, &AudienceId::new("gateway").unwrap())
            .await
            .unwrap()
            .credential_id,
        credential_id
    );

    let foreign = BrowserSessionVerifier {
        expected_origin: "https://127.0.0.1:1555",
        ..verifier
    };
    assert!(matches!(
        foreign
            .verify_session(&evidence, &AudienceId::new("gateway").unwrap())
            .await,
        Err(AccessError::InvalidCredential)
    ));
    assert!(store.get(id.clone()).await.unwrap().is_some());
    for rejected in ["credential".to_owned(), "z".repeat(64), "b".repeat(64)] {
        let proof = SessionEvidence::new(rejected.as_bytes().to_vec()).unwrap();
        assert!(matches!(
            verifier
                .verify_session(&proof, &AudienceId::new("gateway").unwrap())
                .await,
            Err(AccessError::InvalidCredential)
        ));
    }

    let expired = BrowserSessionVerifier {
        now: 100 + nessa_browser_sessions::domain::value_objects::IDLE_SECONDS,
        ..verifier
    };
    assert!(matches!(
        expired
            .verify_session(&evidence, &AudienceId::new("gateway").unwrap())
            .await,
        Err(AccessError::InvalidCredential)
    ));
    assert!(store.get(id).await.unwrap().is_none());
}

#[tokio::test]
async fn a_sweep_journals_a_hosted_session_past_its_token_end_as_credential_expiry() {
    let directory = private_directory();
    let path = directory.path().join("token-end.jsonl");
    let store = PersistentSessions::open(journal(&path), 100).unwrap();
    let ended = BrowserSessionState::new(
        CredentialId::new("credential").unwrap(),
        session_origin("https://127.0.0.1:1443"),
        100,
    )
    .unwrap()
    .ending_at(Some(200));
    store
        .insert("e".repeat(64), ended, None, 100)
        .await
        .unwrap();
    let next = BrowserSessionState::new(
        CredentialId::new("next").unwrap(),
        session_origin("https://127.0.0.1:1443"),
        300,
    )
    .unwrap();
    store.insert("f".repeat(64), next, None, 300).await.unwrap();
    drop(store);

    let text = journal_text(&path).unwrap();
    assert!(text.contains("\"CredentialExpired\""), "{text}");
    assert!(!text.contains("\"IdleExpired\""), "{text}");
    PersistentSessions::open(journal(&path), 300).unwrap();
}

#[tokio::test]
async fn spec_dadm_004_a_restore_ends_every_session_in_one_journal_record() {
    let directory = private_directory();
    let path = directory.path().join("restored.jsonl");
    let store = PersistentSessions::open(journal(&path), 100).unwrap();
    for (id, credential) in [("a", "first"), ("b", "second")] {
        let session = BrowserSessionState::new(
            CredentialId::new(credential).unwrap(),
            session_origin("https://127.0.0.1:1443"),
            100,
        )
        .unwrap();
        store
            .insert(id.repeat(64), session, None, 100)
            .await
            .unwrap();
    }
    assert!(matches!(
        store.remove_all(150, RemovalReason::SignOut).await,
        Err(AccessError::Unavailable)
    ));
    assert_eq!(
        store
            .remove_all(150, RemovalReason::Restored)
            .await
            .unwrap(),
        2
    );
    assert_eq!(
        store
            .remove_all(160, RemovalReason::Restored)
            .await
            .unwrap(),
        0
    );
    for id in ["a", "b"] {
        assert!(store.get(id.repeat(64)).await.unwrap().is_none());
    }
    drop(store);

    let text = journal_text(&path).unwrap();
    assert_eq!(text.matches("\"Restored\"").count(), 2, "{text}");
    assert_eq!(text.lines().count(), 3, "{text}");
    let reopened = PersistentSessions::open(journal(&path), 200).unwrap();
    assert!(reopened.get("a".repeat(64)).await.unwrap().is_none());
}

#[tokio::test]
async fn spec_dadm_004_a_restored_record_that_keeps_a_session_is_refused_on_replay() {
    let directory = private_directory();
    let path = directory.path().join("partly-restored.jsonl");
    let store = PersistentSessions::open(journal(&path), 100).unwrap();
    for (id, credential) in [("a", "first"), ("b", "second")] {
        let session = BrowserSessionState::new(
            CredentialId::new(credential).unwrap(),
            session_origin("https://127.0.0.1:1443"),
            100,
        )
        .unwrap();
        store
            .insert(id.repeat(64), session, None, 100)
            .await
            .unwrap();
    }
    drop(store);
    let text = journal_text(&path).unwrap();
    let first: serde_json::Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
    let partial = serde_json::json!({
        "at": 150,
        "changes": [{
            "id": "a".repeat(64),
            "before": first["changes"][0]["after"].clone(),
            "reason": "Restored"
        }]
    });
    write_journal(&path, format!("{text}{partial}\n")).unwrap();
    assert!(PersistentSessions::open(journal(&path), 200).is_err());
}

#[tokio::test]
async fn public_verifier_admits_only_sessions_bound_to_the_public_origin() {
    let credential_id = CredentialId::new("credential").unwrap();
    let store = MemorySessions::default();
    let served = ServedOrigin::Public(PublicOrigin::parse("https://team.test").unwrap());
    for (id, origin) in [
        ("a".repeat(64), "https://team.test"),
        ("b".repeat(64), "https://127.0.0.1:1443"),
    ] {
        store
            .insert(
                id,
                BrowserSessionState::new(credential_id.clone(), session_origin(origin), 100)
                    .unwrap(),
                None,
                100,
            )
            .await
            .unwrap();
    }
    let audience = AudienceId::new("gateway").unwrap();
    let public = BrowserSessionVerifier {
        store: &store,
        expected_origin: "https://team.test",
        served: &served,
        now: 100,
    };
    let own = SessionEvidence::new("a".repeat(64).into_bytes()).unwrap();
    assert!(public.verify_session(&own, &audience).await.is_ok());
    let loopback = BrowserSessionVerifier {
        expected_origin: "https://127.0.0.1:1443",
        ..public
    };
    let local = SessionEvidence::new("b".repeat(64).into_bytes()).unwrap();
    assert!(matches!(
        loopback.verify_session(&local, &audience).await,
        Err(AccessError::InvalidCredential)
    ));
    let loopback_gateway = BrowserSessionVerifier {
        served: &ServedOrigin::Loopback,
        ..public
    };
    assert!(matches!(
        loopback_gateway.verify_session(&own, &audience).await,
        Err(AccessError::InvalidCredential)
    ));
}

#[tokio::test]
async fn current_verifier_cannot_reauthorize_replayed_untrusted_origin() {
    let directory = private_directory();
    let path = directory.path().join("historical-origin.jsonl");
    let id = "d".repeat(64);
    let store = PersistentSessions::open(journal(&path), 100).unwrap();
    store
        .insert(
            id.clone(),
            BrowserSessionState::new(
                CredentialId::new("credential").unwrap(),
                session_origin("https://historical.example"),
                100,
            )
            .unwrap(),
            None,
            100,
        )
        .await
        .unwrap();
    drop(store);

    let store = PersistentSessions::open(journal(&path), 100).unwrap();
    let evidence = SessionEvidence::new(id.as_bytes().to_vec()).unwrap();
    let verifier = BrowserSessionVerifier {
        store: &store,
        expected_origin: "https://historical.example",
        served: &ServedOrigin::Loopback,
        now: 100,
    };

    assert!(matches!(
        verifier
            .verify_session(&evidence, &AudienceId::new("gateway").unwrap())
            .await,
        Err(AccessError::InvalidCredential)
    ));
    assert!(store.get(id).await.unwrap().is_some());
}

#[tokio::test]
async fn browser_login_cookie_restore_origin_binding_logout_and_expiry() {
    let (state, clock) = fixture(MembershipRole::Admin);
    let state = state.with_browser_sessions(Arc::new(MemorySessions::default()));
    let login = || Json(serde_json::from_value(json!({"token":"secret"})).unwrap());
    let response = entrypoint::login(State(state.clone()), headers(), login()).await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
    for flag in [
        "HttpOnly",
        "Secure",
        "SameSite=Strict",
        "Path=/",
        "Max-Age=100",
    ] {
        assert!(cookie.contains(flag), "{cookie} lacks {flag}");
    }
    assert!(!cookie.contains("secret"));
    let mut h = headers();
    h.insert(
        header::COOKIE,
        cookie.split(';').next().unwrap().parse().unwrap(),
    );
    assert_eq!(
        entrypoint::check(State(state.clone()), h.clone())
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    let mut foreign = h.clone();
    foreign.insert(header::ORIGIN, "https://127.0.0.1:1555".parse().unwrap());
    foreign.insert(header::HOST, "127.0.0.1:1555".parse().unwrap());
    assert_eq!(
        entrypoint::check(State(state.clone()), foreign)
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let identity = authenticate(&state).await;
    let mut socket_state = state.clone();
    socket_state.browser.session_id = session_cookie(&h);
    socket_state.browser.session_origin = Some("https://127.0.0.1:1443".into());
    assert!(current_snapshot(&socket_state, &identity).await.is_ok());
    assert_eq!(
        entrypoint::logout(State(state.clone()), h.clone())
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    assert!(current_snapshot(&socket_state, &identity).await.is_err());
    assert_eq!(
        entrypoint::check(State(state.clone()), h.clone())
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let response = entrypoint::login(State(state.clone()), headers(), login()).await;
    h.insert(
        header::COOKIE,
        response.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .parse()
            .unwrap(),
    );
    clock.now.store(200, Ordering::SeqCst);
    assert_eq!(
        entrypoint::check(State(state), h).await.status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn browser_session_reads_current_membership_role_grants_and_revision() {
    let (state, authority) = fixture(MembershipRole::Admin);
    let state = state.with_browser_sessions(Arc::new(MemorySessions::default()));
    let response = entrypoint::login(
        State(state.clone()),
        headers(),
        Json(serde_json::from_value(json!({"token":"secret"})).unwrap()),
    )
    .await;
    let cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
    let identity = authenticate(&state).await;
    let mut socket_state = state;
    socket_state.browser.session_id = session_cookie(&with_cookie(cookie));
    socket_state.browser.session_origin = Some("https://127.0.0.1:1443".into());

    let mut updated = snapshot(MembershipRole::Member, MembershipStatus::Active);
    updated.revision = 7;
    updated.credential = Credential::new(
        CredentialId::new("credential").unwrap(),
        PrincipalId::new("principal").unwrap(),
        OrganizationId::new("organization").unwrap(),
        AudienceId::new("gateway").unwrap(),
        100,
        Some(200),
        vec![Grant::new(
            Action::new("machines.read").unwrap(),
            Resource::new(
                OrganizationId::new("organization").unwrap(),
                ResourceId::new("gateway-resource").unwrap(),
            ),
        )],
    )
    .unwrap();
    updated.membership = Membership::new(
        MembershipId::new("replacement-membership").unwrap(),
        PrincipalId::new("principal").unwrap(),
        OrganizationId::new("organization").unwrap(),
        MembershipRole::Member,
        MembershipStatus::Active,
    );
    *authority.snapshot.lock().unwrap() = updated;

    let (current_identity, current) = current_identity(&socket_state, &identity).await.unwrap();
    let Standing::Registry(current) = current else {
        panic!("a registry standing expected")
    };
    assert_eq!(current.revision, 7);
    assert_eq!(current.membership.role(), MembershipRole::Member);
    assert_eq!(
        current_identity.context().membership_id().as_str(),
        "replacement-membership"
    );
    assert_eq!(current.credential.grants().len(), 1);
    let OutgoingMessage::Response(response) = dispatch(
        &socket_state,
        &identity,
        request("current", "connection.get"),
    )
    .await
    else {
        panic!("response expected")
    };
    assert_eq!(
        response.payload.unwrap()["membershipId"],
        "replacement-membership"
    );
    assert!(dispatch(
        &socket_state,
        &identity,
        request("authorized", "gateway.getHealth"),
    )
    .await
    .is_success());
}

#[tokio::test]
async fn minimal_session_survives_restart_and_rejects_malformed_credential_ids() {
    let directory = private_directory();
    let sessions_path = directory.path().join("browser-sessions.sqlite3");
    let (state, _) = fixture(MembershipRole::Admin);
    let credential_id = authenticate(&state).await.context().credential_id().clone();
    let id = "8".repeat(64);
    let store = PersistentSessions::open(
        journal(&sessions_path),
        100 + 2 * nessa_browser_sessions::domain::value_objects::IDLE_SECONDS,
    )
    .unwrap();
    store
        .insert(
            id.clone(),
            BrowserSessionState::new(
                credential_id.clone(),
                session_origin("https://127.0.0.1:1443"),
                100,
            )
            .unwrap(),
            None,
            100,
        )
        .await
        .unwrap();
    drop(store);

    let store = PersistentSessions::open(
        journal(&sessions_path),
        100 + 2 * nessa_browser_sessions::domain::value_objects::IDLE_SECONDS,
    )
    .unwrap();
    let restored = store.get(id.clone()).await.unwrap().unwrap();
    assert_eq!(restored.credential_id(), &credential_id);
    let evidence = SessionEvidence::new(id.as_bytes().to_vec()).unwrap();
    let verifier = BrowserSessionVerifier {
        store: &store,
        expected_origin: restored.origin(),
        served: &ServedOrigin::Loopback,
        now: 100,
    };
    assert!((ResumeSession {
        policy: &nessa_auth_adapters::cedar::CedarPolicyEvaluator::new().unwrap(),
        verifier: &verifier,
        access: state.access.as_ref(),
        clock: state.clock.as_ref(),
    })
    .execute(&evidence, &state.audience)
    .await
    .is_ok());
    drop(store);

    let mut record: serde_json::Value = serde_json::from_str(
        journal_text(&sessions_path)
            .unwrap()
            .lines()
            .next()
            .unwrap(),
    )
    .unwrap();
    let stored = &record["changes"][0]["after"];
    assert_eq!(stored.as_object().unwrap().len(), 5);
    for copied in [
        "principal_id",
        "organization_id",
        "membership_id",
        "audience_id",
        "auth_revision",
    ] {
        assert!(stored.get(copied).is_none());
    }
    record["changes"][0]["after"]["credential_id"] = json!(" credential");
    write_journal(&sessions_path, format!("{record}\n")).unwrap();
    assert!(matches!(
        PersistentSessions::open(
            journal(&sessions_path),
            100 + 2 * nessa_browser_sessions::domain::value_objects::IDLE_SECONDS
        ),
        Err(nessa_browser_session_store::JournalOpenError::Unreadable { .. })
    ));
}

#[tokio::test]
async fn concurrent_renewals_return_the_authoritative_current_session() {
    let (state, _) = fixture(MembershipRole::Admin);
    let credential_id = authenticate(&state).await.context().credential_id().clone();
    let store = MemorySessions::default();
    let id = "7".repeat(64);
    store
        .insert(
            id.clone(),
            BrowserSessionState::new(
                credential_id.clone(),
                session_origin("https://127.0.0.1:1443"),
                100,
            )
            .unwrap(),
            None,
            100,
        )
        .await
        .unwrap();

    let (first, second) = tokio::join!(
        store.renew(id.clone(), 3_700, credential_id.clone()),
        store.renew(id.clone(), 3_701, credential_id),
    );
    let first = first.unwrap();
    let second = second.unwrap();
    let current = store.get(id).await.unwrap().unwrap();
    assert!([3_700, 3_701].contains(&current.renewed_at()));
    assert!([3_700, 3_701].contains(&first.renewed_at()));
    assert!([3_700, 3_701].contains(&second.renewed_at()));
}

#[tokio::test]
async fn browser_rejects_csrf_http_and_invalid_credentials() {
    let (state, _) = fixture(MembershipRole::Admin);
    let state = state.with_browser_sessions(Arc::new(MemorySessions::default()));
    for origin in [
        "http://127.0.0.1:1444",
        "https://127.0.0.1:1444",
        "https://evil.example",
        "null",
    ] {
        let mut h = headers();
        h.insert(header::ORIGIN, origin.parse().unwrap());
        let body = Json(serde_json::from_value(json!({"token":"secret"})).unwrap());
        assert_eq!(
            entrypoint::login(State(state.clone()), h, body)
                .await
                .status(),
            StatusCode::FORBIDDEN
        );
    }
    let mut h = headers();
    h.remove("x-nessa-browser");
    assert_eq!(
        entrypoint::check(State(state.clone()), h).await.status(),
        StatusCode::FORBIDDEN
    );
    let body = Json(serde_json::from_value(json!({"token":"wrong"})).unwrap());
    assert_eq!(
        entrypoint::login(State(state), headers(), body)
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn websocket_rejects_disallowed_origin_before_reading_session_store() {
    let (state, _) = fixture(MembershipRole::Admin);
    let store = Arc::new(ReadCountingStore(AtomicU64::new(0)));
    let state = state.with_browser_sessions(store.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, crate::server::entrypoint::http::router(state))
            .await
            .unwrap();
    });
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    let request = format!(
        "GET /browser/session HTTP/1.1\r\nHost: {address}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: AAAAAAAAAAAAAAAAAAAAAA==\r\nOrigin: https://historical.example\r\nCookie: __Host-nessa-session={}\r\n\r\n",
        "a".repeat(64)
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = [0_u8; 512];
    let count = nessa_timer::clock::timeout(
        std::time::Duration::from_secs(1),
        stream.read(&mut response),
    )
    .await
    .unwrap()
    .unwrap();
    server.abort();

    assert!(
        std::str::from_utf8(&response[..count])
            .unwrap()
            .starts_with("HTTP/1.1 403"),
        "unexpected response: {}",
        String::from_utf8_lossy(&response[..count])
    );
    assert_eq!(store.0.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn full_store_atomically_rotates_the_presented_same_origin_session() {
    let (state, _) = fixture(MembershipRole::Admin);
    let state = state.with_browser_sessions(Arc::new(MemorySessions::default()));
    let mut first_cookie = None;
    for index in 0..128 {
        let body = Json(serde_json::from_value(json!({"token":"secret"})).unwrap());
        let response = entrypoint::login(State(state.clone()), headers(), body).await;
        assert_eq!(response.status(), StatusCode::NO_CONTENT, "login {index}");
        if first_cookie.is_none() {
            first_cookie = Some(
                response.headers()[header::SET_COOKIE]
                    .to_str()
                    .unwrap()
                    .to_owned(),
            );
        }
    }
    let old = first_cookie.unwrap();
    let body = Json(serde_json::from_value(json!({"token":"secret"})).unwrap());
    let rotated = entrypoint::login(State(state.clone()), with_cookie(&old), body).await;
    assert_eq!(rotated.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        entrypoint::check(State(state.clone()), with_cookie(&old))
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let fresh = rotated.headers()[header::SET_COOKIE].to_str().unwrap();
    assert_eq!(
        entrypoint::check(State(state), with_cookie(fresh))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
}

struct FailingAccess(AccessError);
impl AccessReader for FailingAccess {
    fn read<'a>(&'a self, _: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
        let error = self.0;
        Box::pin(async move { Err(error) })
    }
}
struct PendingAccess;
impl AccessReader for PendingAccess {
    fn read<'a>(&'a self, _: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
        Box::pin(std::future::pending())
    }
}
struct PendingStore;
impl SessionStore for PendingStore {
    fn insert<'a>(
        &'a self,
        _: String,
        _: BrowserSessionState,
        _: Option<String>,
        _: u64,
    ) -> PortFuture<'a, Option<(String, BrowserSessionState)>> {
        Box::pin(std::future::pending())
    }
    fn get<'a>(&'a self, _: String) -> PortFuture<'a, Option<BrowserSessionState>> {
        Box::pin(std::future::pending())
    }
    fn remove<'a>(
        &'a self,
        _: String,
        _: u64,
        _: RemovalReason,
        _: Option<CredentialId>,
    ) -> PortFuture<'a, ()> {
        Box::pin(std::future::pending())
    }
    fn renew<'a>(
        &'a self,
        _: String,
        _: u64,
        _: CredentialId,
    ) -> PortFuture<'a, BrowserSessionState> {
        Box::pin(std::future::pending())
    }
    fn abandon_login<'a>(
        &'a self,
        _: String,
        _: Option<(String, BrowserSessionState)>,
        _: u64,
    ) -> PortFuture<'a, ()> {
        Box::pin(std::future::pending())
    }
}

struct ReadCountingStore(AtomicU64);
impl SessionStore for ReadCountingStore {
    fn insert<'a>(
        &'a self,
        _: String,
        _: BrowserSessionState,
        _: Option<String>,
        _: u64,
    ) -> PortFuture<'a, Option<(String, BrowserSessionState)>> {
        Box::pin(async { Err(AccessError::Unavailable) })
    }
    fn get<'a>(&'a self, _: String) -> PortFuture<'a, Option<BrowserSessionState>> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Err(AccessError::Unavailable) })
    }
    fn remove<'a>(
        &'a self,
        _: String,
        _: u64,
        _: RemovalReason,
        _: Option<CredentialId>,
    ) -> PortFuture<'a, ()> {
        Box::pin(async { Err(AccessError::Unavailable) })
    }
    fn renew<'a>(
        &'a self,
        _: String,
        _: u64,
        _: CredentialId,
    ) -> PortFuture<'a, BrowserSessionState> {
        Box::pin(async { Err(AccessError::Unavailable) })
    }
    fn abandon_login<'a>(
        &'a self,
        _: String,
        _: Option<(String, BrowserSessionState)>,
        _: u64,
    ) -> PortFuture<'a, ()> {
        Box::pin(async { Err(AccessError::Unavailable) })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GatedMutation {
    Insert,
    Renew,
    Remove,
}

struct GatedStore {
    inner: MemorySessions,
    mutation: GatedMutation,
    committed: Notify,
    release: Semaphore,
    inserted_id: Mutex<Option<String>>,
    removals: Mutex<Vec<RemovalReason>>,
}
impl GatedStore {
    fn new(mutation: GatedMutation) -> Self {
        Self {
            inner: MemorySessions::default(),
            mutation,
            committed: Notify::new(),
            release: Semaphore::new(0),
            inserted_id: Mutex::new(None),
            removals: Mutex::new(Vec::new()),
        }
    }
    async fn hold_after_commit(&self, mutation: GatedMutation) {
        if self.mutation == mutation {
            self.committed.notify_one();
            let _permit = self.release.acquire().await.unwrap();
        }
    }
}
impl SessionStore for GatedStore {
    fn insert<'a>(
        &'a self,
        id: String,
        session: BrowserSessionState,
        prior: Option<String>,
        now: u64,
    ) -> PortFuture<'a, Option<(String, BrowserSessionState)>> {
        Box::pin(async move {
            let replaced = self.inner.insert(id.clone(), session, prior, now).await?;
            *self.inserted_id.lock().unwrap() = Some(id);
            self.hold_after_commit(GatedMutation::Insert).await;
            Ok(replaced)
        })
    }
    fn get<'a>(&'a self, id: String) -> PortFuture<'a, Option<BrowserSessionState>> {
        self.inner.get(id)
    }
    fn remove<'a>(
        &'a self,
        id: String,
        now: u64,
        reason: RemovalReason,
        initiator: Option<CredentialId>,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            self.inner.remove(id, now, reason, initiator).await?;
            self.removals.lock().unwrap().push(reason);
            self.hold_after_commit(GatedMutation::Remove).await;
            Ok(())
        })
    }
    fn renew<'a>(
        &'a self,
        id: String,
        now: u64,
        initiator: CredentialId,
    ) -> PortFuture<'a, BrowserSessionState> {
        Box::pin(async move {
            let renewed = self.inner.renew(id, now, initiator).await?;
            self.hold_after_commit(GatedMutation::Renew).await;
            Ok(renewed)
        })
    }
    fn abandon_login<'a>(
        &'a self,
        id: String,
        prior: Option<(String, BrowserSessionState)>,
        now: u64,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            self.inner.abandon_login(id, prior, now).await?;
            self.removals
                .lock()
                .unwrap()
                .push(RemovalReason::AbandonedLogin);
            Ok(())
        })
    }
}

async fn wait_for_removal(store: &GatedStore, reason: RemovalReason) {
    nessa_timer::clock::timeout(std::time::Duration::from_secs(1), async {
        loop {
            if store.removals.lock().unwrap().contains(&reason) {
                break;
            }
            nessa_timer::clock::sleep(std::time::Duration::from_millis(1)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test(start_paused = true)]
async fn timed_out_login_is_reclaimed_after_the_committed_insert_finishes() {
    let (mut state, _) = fixture(MembershipRole::Admin);
    state.settings = state
        .settings
        .with_deadlines(Some(std::time::Duration::from_millis(1)), None);
    let store = Arc::new(GatedStore::new(GatedMutation::Insert));
    set_browser_sessions(&mut state, store.clone());
    let login = tokio::spawn(entrypoint::login(
        State(state),
        headers(),
        Json(serde_json::from_value(json!({"token":"secret"})).unwrap()),
    ));
    store.committed.notified().await;
    assert_eq!(
        login.await.unwrap().status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    let id = store.inserted_id.lock().unwrap().clone().unwrap();
    assert!(store.inner.get(id.clone()).await.unwrap().is_some());
    store.release.add_permits(1);
    wait_for_removal(&store, RemovalReason::AbandonedLogin).await;
    assert!(store.inner.get(id).await.unwrap().is_none());
}

#[tokio::test(start_paused = true)]
async fn timed_out_replacement_login_atomically_restores_the_prior_cookie() {
    let (mut state, _) = fixture(MembershipRole::Admin);
    state.settings = state
        .settings
        .with_deadlines(Some(std::time::Duration::from_millis(1)), None);
    let store = Arc::new(GatedStore::new(GatedMutation::Insert));
    let prior_id = "6".repeat(64);
    let prior = BrowserSessionState::new(
        authenticate(&state).await.context().credential_id().clone(),
        session_origin("https://127.0.0.1:1443"),
        100,
    )
    .unwrap();
    store
        .inner
        .insert(prior_id.clone(), prior, None, 100)
        .await
        .unwrap();
    set_browser_sessions(&mut state, store.clone());
    let prior_cookie = format!("__Host-nessa-session={prior_id}");
    let login = tokio::spawn(entrypoint::login(
        State(state.clone()),
        with_cookie(&prior_cookie),
        Json(serde_json::from_value(json!({"token":"secret"})).unwrap()),
    ));
    store.committed.notified().await;
    assert_eq!(
        login.await.unwrap().status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert!(store.inner.get(prior_id.clone()).await.unwrap().is_none());
    let replacement = store.inserted_id.lock().unwrap().clone().unwrap();
    store.release.add_permits(1);
    wait_for_removal(&store, RemovalReason::AbandonedLogin).await;
    assert!(store.inner.get(replacement).await.unwrap().is_none());
    assert!(store.inner.get(prior_id).await.unwrap().is_some());
    let mut state = state;
    state.settings = state
        .settings
        .with_deadlines(Some(std::time::Duration::from_secs(1)), None);
    assert_eq!(
        entrypoint::check(State(state), with_cookie(&prior_cookie))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
}

#[tokio::test(start_paused = true)]
async fn timed_out_logout_finishes_the_exact_signout_transition() {
    let (state, _) = fixture(MembershipRole::Admin);
    let store = Arc::new(GatedStore::new(GatedMutation::Remove));
    let state = state.with_browser_sessions(store.clone());
    let login = entrypoint::login(
        State(state.clone()),
        headers(),
        Json(serde_json::from_value(json!({"token":"secret"})).unwrap()),
    )
    .await;
    let cookie = login.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .to_owned();
    let id = session_cookie(&with_cookie(&cookie)).unwrap();
    let mut timed = state;
    timed.settings = timed
        .settings
        .with_deadlines(Some(std::time::Duration::from_millis(1)), None);
    let logout = tokio::spawn(entrypoint::logout(State(timed), with_cookie(&cookie)));
    store.committed.notified().await;
    assert_eq!(
        logout.await.unwrap().status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert!(store.inner.get(id).await.unwrap().is_none());
    store.release.add_permits(1);
    wait_for_removal(&store, RemovalReason::SignOut).await;
}

#[tokio::test(start_paused = true)]
async fn timed_out_check_finishes_the_exact_renewal_transition() {
    let (mut state, authority) = fixture(MembershipRole::Admin);
    let store = Arc::new(GatedStore::new(GatedMutation::Renew));
    let id = "7".repeat(64);
    *authority.proof_expires_at.lock().unwrap() = None;
    let membership = authority.snapshot.lock().unwrap().membership.clone();
    authority.snapshot.lock().unwrap().credential = Credential::new(
        CredentialId::new("credential").unwrap(),
        PrincipalId::new("principal").unwrap(),
        OrganizationId::new("organization").unwrap(),
        AudienceId::new("gateway").unwrap(),
        100,
        None,
        vec![],
    )
    .unwrap();
    {
        let mut snapshot = authority.snapshot.lock().unwrap();
        snapshot.origin = test_product_origin(&snapshot.credential);
    }
    authority.snapshot.lock().unwrap().membership = membership;
    let credential_id = authenticate(&state).await.context().credential_id().clone();
    store
        .inner
        .insert(
            id.clone(),
            BrowserSessionState::new(credential_id, session_origin("https://127.0.0.1:1443"), 100)
                .unwrap(),
            None,
            100,
        )
        .await
        .unwrap();
    set_browser_sessions(&mut state, store.clone());
    state.settings = state
        .settings
        .with_deadlines(Some(std::time::Duration::from_millis(1)), None);
    authority.now.store(3_700, Ordering::SeqCst);
    let cookie = format!("__Host-nessa-session={id}");
    let check = tokio::spawn(entrypoint::check(State(state), with_cookie(&cookie)));
    store.committed.notified().await;
    assert_eq!(
        check.await.unwrap().status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(
        store.inner.get(id).await.unwrap().unwrap().renewed_at(),
        3_700
    );
    store.release.add_permits(1);
}

#[tokio::test]
async fn check_preserves_session_on_unavailable_and_reclaims_confirmed_invalid() {
    let (state, _) = fixture(MembershipRole::Admin);
    let state = state.with_browser_sessions(Arc::new(MemorySessions::default()));
    let body = Json(serde_json::from_value(json!({"token":"secret"})).unwrap());
    let login = entrypoint::login(State(state.clone()), headers(), body).await;
    let cookie = login.headers()[header::SET_COOKIE].to_str().unwrap();

    for error in [AccessError::Unavailable, AccessError::StaleRevision] {
        let mut unavailable = state.clone();
        unavailable.access = Arc::new(FailingAccess(error));
        assert_eq!(
            entrypoint::check(State(unavailable), with_cookie(cookie))
                .await
                .status(),
            StatusCode::SERVICE_UNAVAILABLE,
            "{error:?}"
        );
    }
    assert_eq!(
        entrypoint::check(State(state.clone()), with_cookie(cookie))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );

    let mut revoked = state.clone();
    revoked.access = Arc::new(FailingAccess(AccessError::CredentialRevoked));
    assert_eq!(
        entrypoint::check(State(revoked), with_cookie(cookie))
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        entrypoint::check(State(state), with_cookie(cookie))
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn logout_resolves_current_authority_before_attributing_sign_out() {
    let (state, _) = fixture(MembershipRole::Admin);
    let state = state.with_browser_sessions(Arc::new(MemorySessions::default()));
    let login = entrypoint::login(
        State(state.clone()),
        headers(),
        Json(serde_json::from_value(json!({"token":"secret"})).unwrap()),
    )
    .await;
    let cookie = login.headers()[header::SET_COOKIE].to_str().unwrap();

    let mut unavailable = state.clone();
    unavailable.access = Arc::new(FailingAccess(AccessError::Unavailable));
    assert_eq!(
        entrypoint::logout(State(unavailable), with_cookie(cookie))
            .await
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(
        entrypoint::check(State(state.clone()), with_cookie(cookie))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );

    let mut revoked = state.clone();
    revoked.access = Arc::new(FailingAccess(AccessError::CredentialRevoked));
    assert_eq!(
        entrypoint::logout(State(revoked), with_cookie(cookie))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        entrypoint::check(State(state), with_cookie(cookie))
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test(start_paused = true)]
async fn check_returns_service_unavailable_when_admission_or_deadline_is_exhausted() {
    let (state, _) = fixture(MembershipRole::Admin);
    let state = state.with_browser_sessions(Arc::new(MemorySessions::default()));
    let body = Json(serde_json::from_value(json!({"token":"secret"})).unwrap());
    let login = entrypoint::login(State(state.clone()), headers(), body).await;
    let cookie = login.headers()[header::SET_COOKIE].to_str().unwrap();
    let permits = state
        .admission
        .requests()
        .clone()
        .acquire_many_owned(128)
        .await
        .unwrap();
    assert_eq!(
        entrypoint::check(State(state.clone()), with_cookie(cookie))
            .await
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    drop(permits);
    let mut stalled = state.clone();
    stalled.settings = stalled
        .settings
        .with_deadlines(Some(std::time::Duration::from_millis(10)), None);
    stalled.browser.sessions = Some(Arc::new(PendingStore));
    let stalled_check = tokio::spawn(entrypoint::check(
        State(stalled.clone()),
        with_cookie(cookie),
    ));
    assert_eq!(
        nessa_timer::clock::timeout(
            std::time::Duration::from_millis(50),
            entrypoint::check(State(state.clone()), with_cookie(cookie)),
        )
        .await
        .unwrap()
        .status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        stalled_check.await.unwrap().status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    let body = Json(serde_json::from_value(json!({"token":"secret"})).unwrap());
    assert_eq!(
        entrypoint::login(State(stalled.clone()), headers(), body)
            .await
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(
        entrypoint::logout(State(stalled), with_cookie(cookie))
            .await
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    let mut elapsed = state;
    elapsed.settings = elapsed
        .settings
        .with_deadlines(Some(std::time::Duration::ZERO), None);
    elapsed.access = Arc::new(PendingAccess);
    assert_eq!(
        entrypoint::check(State(elapsed), with_cookie(cookie))
            .await
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
}

#[tokio::test]
async fn loopback_http_cookie_is_named_for_the_port_and_bound_to_the_exact_page() {
    let (state, _) = fixture(MembershipRole::Admin);
    let state = state.with_browser_sessions(Arc::new(MemorySessions::default()));
    for host in ["127.0.0.1:1420", "[::1]:1420"] {
        let origin = format!("http://{host}");
        let mut h = headers();
        h.insert(header::ORIGIN, origin.parse().unwrap());
        h.insert(header::HOST, host.parse().unwrap());
        let body = Json(serde_json::from_value(json!({"token":"secret"})).unwrap());
        let login = entrypoint::login(State(state.clone()), h.clone(), body).await;
        assert_eq!(login.status(), StatusCode::NO_CONTENT);
        let cookie = login.headers()[header::SET_COOKIE].to_str().unwrap();
        assert!(cookie.starts_with("nessa-local-session-1420="));
        assert!(!cookie.contains("Secure"));
        assert!(cookie.contains("HttpOnly; SameSite=Strict"));
        h.insert(
            header::COOKIE,
            cookie.split(';').next().unwrap().parse().unwrap(),
        );
        assert_eq!(
            entrypoint::check(State(state.clone()), h.clone())
                .await
                .status(),
            StatusCode::NO_CONTENT
        );
        let mut secure = h.clone();
        secure.insert(
            header::ORIGIN,
            origin.replacen("http:", "https:", 1).parse().unwrap(),
        );
        assert_eq!(
            entrypoint::check(State(state.clone()), secure)
                .await
                .status(),
            StatusCode::UNAUTHORIZED
        );
        let mut other_port = h.clone();
        other_port.insert(header::HOST, host.replace("1420", "1421").parse().unwrap());
        other_port.insert(
            header::ORIGIN,
            origin.replace("1420", "1421").parse().unwrap(),
        );
        assert_eq!(
            entrypoint::check(State(state.clone()), other_port)
                .await
                .status(),
            StatusCode::UNAUTHORIZED
        );
        let logout = entrypoint::logout(State(state.clone()), h.clone()).await;
        assert_eq!(logout.status(), StatusCode::NO_CONTENT);
        assert!(logout.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .starts_with("nessa-local-session-1420=;"));
        assert_eq!(
            entrypoint::check(State(state.clone()), h).await.status(),
            StatusCode::UNAUTHORIZED
        );
    }
    for (origin, host) in [
        ("http://127.0.0.1:3000", "127.0.0.1:1420"),
        ("http://localhost:1420", "localhost:1420"),
        ("http://evil:1420", "evil:1420"),
        ("https://evil.example", "127.0.0.1:1420"),
        ("http://192.168.1.2:1420", "192.168.1.2:1420"),
        ("http://127.0.0.1.evil.example", "127.0.0.1.evil.example"),
        ("http://127.0.0.1:1420@evil.example", "127.0.0.1:1420"),
        ("null", "127.0.0.1:1420"),
    ] {
        let mut h = headers();
        h.insert(header::ORIGIN, origin.parse().unwrap());
        h.insert(header::HOST, host.parse().unwrap());
        let body = Json(serde_json::from_value(json!({"token":"secret"})).unwrap());
        assert_eq!(
            entrypoint::login(State(state.clone()), h, body)
                .await
                .status(),
            StatusCode::FORBIDDEN,
            "{origin} at {host}"
        );
    }
    let mut no_host = headers();
    no_host.remove(header::HOST);
    let body = Json(serde_json::from_value(json!({"token":"secret"})).unwrap());
    assert_eq!(
        entrypoint::login(State(state), no_host, body)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
}

struct HostileStore {
    session: BrowserSessionState,
    removals: Mutex<Vec<RemovalReason>>,
}

struct RenewingStore {
    session: BrowserSessionState,
    renewals: Mutex<Vec<u64>>,
}
impl SessionStore for RenewingStore {
    fn insert<'a>(
        &'a self,
        _: String,
        _: BrowserSessionState,
        _: Option<String>,
        _: u64,
    ) -> PortFuture<'a, Option<(String, BrowserSessionState)>> {
        Box::pin(async { Err(AccessError::Unavailable) })
    }
    fn get<'a>(&'a self, _: String) -> PortFuture<'a, Option<BrowserSessionState>> {
        Box::pin(async { Ok(Some(self.session.clone())) })
    }
    fn remove<'a>(
        &'a self,
        _: String,
        _: u64,
        _: RemovalReason,
        _: Option<CredentialId>,
    ) -> PortFuture<'a, ()> {
        Box::pin(async { Err(AccessError::Unavailable) })
    }
    fn renew<'a>(
        &'a self,
        _: String,
        now: u64,
        _: CredentialId,
    ) -> PortFuture<'a, BrowserSessionState> {
        Box::pin(async move {
            self.renewals.lock().unwrap().push(now);
            self.session
                .renewed_for_check(now)
                .ok_or(AccessError::InvalidCredential)
        })
    }
    fn abandon_login<'a>(
        &'a self,
        _: String,
        _: Option<(String, BrowserSessionState)>,
        _: u64,
    ) -> PortFuture<'a, ()> {
        Box::pin(async { Err(AccessError::Unavailable) })
    }
}

struct AdvancingClock(AtomicU64);
impl Clock for AdvancingClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0.fetch_add(1, Ordering::SeqCst) * 1000
    }
}

#[tokio::test]
async fn check_uses_one_time_sample_for_expected_and_persisted_renewal() {
    let (mut state, authority) = fixture(MembershipRole::Admin);
    *authority.proof_expires_at.lock().unwrap() = None;
    let current = snapshot(MembershipRole::Admin, MembershipStatus::Active);
    let context = current.membership.clone();
    authority.snapshot.lock().unwrap().credential = Credential::new(
        CredentialId::new("credential").unwrap(),
        PrincipalId::new("principal").unwrap(),
        OrganizationId::new("organization").unwrap(),
        AudienceId::new("gateway").unwrap(),
        100,
        None,
        vec![],
    )
    .unwrap();
    {
        let mut snapshot = authority.snapshot.lock().unwrap();
        snapshot.origin = test_product_origin(&snapshot.credential);
    }
    authority.snapshot.lock().unwrap().membership = context;
    let credential_id = authenticate(&state).await.context().credential_id().clone();
    let store = Arc::new(RenewingStore {
        session: BrowserSessionState::new(
            credential_id,
            session_origin("https://127.0.0.1:1443"),
            100,
        )
        .unwrap(),
        renewals: Mutex::new(vec![]),
    });
    state.clock = Arc::new(AdvancingClock(AtomicU64::new(3_700)));
    set_browser_sessions(&mut state, store.clone());
    let cookie = format!("__Host-nessa-session={}", "a".repeat(64));

    assert_eq!(
        entrypoint::check(State(state), with_cookie(&cookie))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(store.renewals.lock().unwrap().len(), 1);
}
impl SessionStore for HostileStore {
    fn insert<'a>(
        &'a self,
        _: String,
        _: BrowserSessionState,
        _: Option<String>,
        _: u64,
    ) -> PortFuture<'a, Option<(String, BrowserSessionState)>> {
        Box::pin(async { Err(AccessError::Unavailable) })
    }
    fn get<'a>(&'a self, _: String) -> PortFuture<'a, Option<BrowserSessionState>> {
        Box::pin(async { Ok(Some(self.session.clone())) })
    }
    fn remove<'a>(
        &'a self,
        _: String,
        _: u64,
        reason: RemovalReason,
        _: Option<CredentialId>,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            self.removals.lock().unwrap().push(reason);
            Ok(())
        })
    }
    fn renew<'a>(
        &'a self,
        _: String,
        _: u64,
        _: CredentialId,
    ) -> PortFuture<'a, BrowserSessionState> {
        Box::pin(async { Err(AccessError::Unavailable) })
    }
    fn abandon_login<'a>(
        &'a self,
        _: String,
        _: Option<(String, BrowserSessionState)>,
        _: u64,
    ) -> PortFuture<'a, ()> {
        Box::pin(async { Err(AccessError::Unavailable) })
    }
}

#[tokio::test]
async fn current_identity_failures_keep_distinct_automatic_removal_causes() {
    for (error, expected) in [
        (
            AccessError::CredentialRevoked,
            RemovalReason::CredentialRevoked,
        ),
        (
            AccessError::CredentialExpired,
            RemovalReason::CredentialExpired,
        ),
        (
            AccessError::InactiveMembership,
            RemovalReason::InactiveMembership,
        ),
        (
            AccessError::IdentityMismatch,
            RemovalReason::IdentityMismatch,
        ),
        (
            AccessError::InvalidCredential,
            RemovalReason::InvalidCredential,
        ),
    ] {
        let (mut state, _) = fixture(MembershipRole::Admin);
        let identity = authenticate(&state).await;
        let store = Arc::new(HostileStore {
            session: BrowserSessionState::new(
                identity.context().credential_id().clone(),
                session_origin("https://127.0.0.1:1443"),
                100,
            )
            .unwrap(),
            removals: Mutex::new(vec![]),
        });
        set_browser_sessions(&mut state, store.clone());
        state.access = Arc::new(FailingAccess(error));
        let cookie = format!("__Host-nessa-session={}", "a".repeat(64));

        assert_eq!(
            entrypoint::check(State(state), with_cookie(&cookie))
                .await
                .status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(*store.removals.lock().unwrap(), vec![expected]);
    }
}

#[tokio::test]
async fn logout_attributes_only_current_verified_authority_as_explicit() {
    for (error, expected, status) in [
        (None, Some(RemovalReason::SignOut), StatusCode::NO_CONTENT),
        (
            Some(AccessError::CredentialRevoked),
            Some(RemovalReason::CredentialRevoked),
            StatusCode::NO_CONTENT,
        ),
        (
            Some(AccessError::CredentialExpired),
            Some(RemovalReason::CredentialExpired),
            StatusCode::NO_CONTENT,
        ),
        (
            Some(AccessError::InactiveMembership),
            Some(RemovalReason::InactiveMembership),
            StatusCode::NO_CONTENT,
        ),
        (
            Some(AccessError::IdentityMismatch),
            Some(RemovalReason::IdentityMismatch),
            StatusCode::NO_CONTENT,
        ),
        (
            Some(AccessError::InvalidCredential),
            Some(RemovalReason::InvalidCredential),
            StatusCode::NO_CONTENT,
        ),
        (
            Some(AccessError::Unavailable),
            None,
            StatusCode::SERVICE_UNAVAILABLE,
        ),
    ] {
        let (mut state, _) = fixture(MembershipRole::Admin);
        let identity = authenticate(&state).await;
        let store = Arc::new(HostileStore {
            session: BrowserSessionState::new(
                identity.context().credential_id().clone(),
                session_origin("https://127.0.0.1:1443"),
                100,
            )
            .unwrap(),
            removals: Mutex::new(vec![]),
        });
        set_browser_sessions(&mut state, store.clone());
        if let Some(error) = error {
            state.access = Arc::new(FailingAccess(error));
        }
        let cookie = format!("__Host-nessa-session={}", "a".repeat(64));

        assert_eq!(
            entrypoint::logout(State(state), with_cookie(&cookie))
                .await
                .status(),
            status
        );
        assert_eq!(store.removals.lock().unwrap().first().copied(), expected);
    }
}

#[tokio::test]
async fn hostile_store_cannot_restore_an_expired_domain_session() {
    let (mut state, clock) = fixture(MembershipRole::Admin);
    *clock.proof_expires_at.lock().unwrap() = None;
    clock.snapshot.lock().unwrap().credential = Credential::new(
        CredentialId::new("credential").unwrap(),
        PrincipalId::new("principal").unwrap(),
        OrganizationId::new("organization").unwrap(),
        AudienceId::new("gateway").unwrap(),
        100,
        None,
        vec![],
    )
    .unwrap();
    {
        let mut snapshot = clock.snapshot.lock().unwrap();
        snapshot.origin = test_product_origin(&snapshot.credential);
    }
    let identity = authenticate(&state).await;
    let expired = BrowserSessionState::restore(
        identity.context().credential_id().clone(),
        session_origin("https://127.0.0.1:1443"),
        100,
        100,
        100 + nessa_browser_sessions::domain::value_objects::IDLE_SECONDS,
    )
    .unwrap();
    let store = Arc::new(HostileStore {
        session: expired,
        removals: Mutex::new(vec![]),
    });
    set_browser_sessions(&mut state, store.clone());
    state.browser.session_id = Some("f".repeat(64));
    state.browser.session_origin = Some("https://127.0.0.1:1443".into());
    clock.now.store(
        100 + nessa_browser_sessions::domain::value_objects::IDLE_SECONDS,
        Ordering::SeqCst,
    );

    assert!(matches!(
        current_snapshot(&state, &identity).await,
        Err(AccessError::InvalidCredential)
    ));
    assert_eq!(
        *store.removals.lock().unwrap(),
        vec![RemovalReason::IdleExpired]
    );
}

#[derive(Default)]
struct IssuingWindows {
    issued: Mutex<Vec<nessa_auth::application::credential_admin::IssueWindowRequest>>,
}

impl nessa_auth::application::credential_admin::WindowCredentials for IssuingWindows {
    fn issue_window<'a>(
        &'a self,
        request: nessa_auth::application::credential_admin::IssueWindowRequest,
    ) -> PortFuture<
        'a,
        nessa_auth::application::credential_admin::IssueCredentialOutcome,
        nessa_auth::application::credential_admin::CredentialAdminError,
    > {
        Box::pin(async move {
            if request.minter_credential_id == "ended" {
                return Err(
                    nessa_auth::application::credential_admin::CredentialAdminError::NotFound,
                );
            }
            let metadata = nessa_auth::application::dto::CredentialMetadataDto {
                id: request.credential_id.clone(),
                principal_id: "surface:nessa-panel".into(),
                organization_id: "organization".into(),
                audience_id: "gateway".into(),
                issued_at: 0,
                expires_at: request.lifetime_seconds,
                revoked_at: None,
                grants: Vec::new(),
            };
            self.issued.lock().unwrap().push(request);
            Ok(
                nessa_auth::application::credential_admin::IssueCredentialOutcome::Issued {
                    metadata,
                    evidence: nessa_auth::application::ports::CredentialEvidence::new(
                        b"secret".to_vec(),
                    )
                    .unwrap(),
                    transitions: Vec::new(),
                },
            )
        })
    }
}

fn page_headers(origin: &str, host: &str) -> HeaderMap {
    let mut value = HeaderMap::new();
    value.insert(header::ORIGIN, origin.parse().unwrap());
    value.insert(header::HOST, host.parse().unwrap());
    value.insert("x-nessa-browser", "1".parse().unwrap());
    value
}

fn login_grant(credential: &str) -> nessa_browser_sessions::domain::value_objects::LoginGrant {
    nessa_browser_sessions::domain::value_objects::LoginGrant {
        credential_id: credential.into(),
        minter_credential_id: "minter".into(),
    }
}

fn claim_body(
    code: &nessa_browser_sessions::domain::value_objects::LoginCode,
) -> Json<entrypoint::Claim> {
    Json(serde_json::from_value(json!({ "code": code.as_str() })).unwrap())
}

#[tokio::test]
async fn a_login_code_signs_in_only_its_own_page_once_and_mints_the_browser_credential() {
    let (state, authority) = fixture(MembershipRole::Admin);
    let admin = Arc::new(IssuingWindows::default());
    let state = state
        .with_browser_sessions(Arc::new(MemorySessions::default()))
        .with_windows(admin.clone());
    let code = entrypoint::new_login_code().unwrap();
    let expires_at = state
        .browser
        .login_codes
        .mint(&code, 100, login_grant("browser-1"))
        .unwrap();
    assert_eq!(
        expires_at,
        100 + nessa_browser_sessions::domain::value_objects::LOGIN_CODE_SECONDS
    );

    for (origin, host) in [
        ("http://127.0.0.1:3000", "127.0.0.1:51235"),
        ("http://evil:51235", "evil:51235"),
        ("https://evil.example", "127.0.0.1:51235"),
    ] {
        assert_eq!(
            entrypoint::claim(
                State(state.clone()),
                page_headers(origin, host),
                claim_body(&code)
            )
            .await
            .status(),
            StatusCode::FORBIDDEN,
            "{origin} at {host}"
        );
    }
    assert!(admin.issued.lock().unwrap().is_empty());

    let ours = page_headers("http://127.0.0.1:51235", "127.0.0.1:51235");
    let claimed = entrypoint::claim(State(state.clone()), ours.clone(), claim_body(&code)).await;
    assert_eq!(claimed.status(), StatusCode::NO_CONTENT);
    let cookie = claimed.headers()[header::SET_COOKIE].to_str().unwrap();
    assert!(cookie.starts_with("nessa-local-session-51235="));
    assert!(!cookie.contains("Secure"));
    {
        let issued = admin.issued.lock().unwrap();
        assert_eq!(issued.len(), 1);
        let request = &issued[0];
        assert_eq!(request.credential_id, "browser-1");
        assert_eq!(request.minter_credential_id, "minter");
        assert_eq!(
            request.lifetime_seconds,
            Some(nessa_browser_sessions::domain::value_objects::WINDOW_CREDENTIAL_SECONDS)
        );
    }
    let mut signed_in = ours.clone();
    signed_in.insert(
        header::COOKIE,
        cookie.split(';').next().unwrap().parse().unwrap(),
    );
    assert_eq!(
        entrypoint::check(State(state.clone()), signed_in)
            .await
            .status(),
        StatusCode::NO_CONTENT
    );

    assert_eq!(
        entrypoint::claim(State(state.clone()), ours.clone(), claim_body(&code))
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(admin.issued.lock().unwrap().len(), 1);

    let late = entrypoint::new_login_code().unwrap();
    state
        .browser
        .login_codes
        .mint(&late, 100, login_grant("browser-2"))
        .unwrap();
    authority.now.store(expires_at, Ordering::SeqCst);
    assert_eq!(
        entrypoint::claim(State(state.clone()), ours.clone(), claim_body(&late))
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(admin.issued.lock().unwrap().len(), 1);

    assert_eq!(
        entrypoint::claim(
            State(state),
            ours,
            Json(serde_json::from_value(json!({ "code": "not-a-code" })).unwrap())
        )
        .await
        .status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn a_code_whose_minter_ended_signs_nobody_in() {
    let (state, _) = fixture(MembershipRole::Admin);
    let windows = Arc::new(IssuingWindows::default());
    let state = state
        .with_browser_sessions(Arc::new(MemorySessions::default()))
        .with_windows(windows.clone());
    let code = entrypoint::new_login_code().unwrap();
    let mut grant = login_grant("browser-1");
    grant.minter_credential_id = "ended".into();
    state.browser.login_codes.mint(&code, 100, grant).unwrap();
    let claimed = entrypoint::claim(
        State(state.clone()),
        page_headers("http://127.0.0.1:51235", "127.0.0.1:51235"),
        claim_body(&code),
    )
    .await;
    assert_eq!(claimed.status(), StatusCode::UNAUTHORIZED);
    assert!(claimed.headers().get(header::SET_COOKIE).is_none());
    assert!(windows.issued.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_claim_without_a_credential_store_answers_unavailable_and_keeps_the_code() {
    let (state, _) = fixture(MembershipRole::Admin);
    let state = state.with_browser_sessions(Arc::new(MemorySessions::default()));
    let code = entrypoint::new_login_code().unwrap();
    state
        .browser
        .login_codes
        .mint(&code, 100, login_grant("browser-1"))
        .unwrap();
    let ours = page_headers("http://127.0.0.1:51235", "127.0.0.1:51235");
    assert_eq!(
        entrypoint::claim(State(state.clone()), ours, claim_body(&code))
            .await
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert!(state.browser.login_codes.take(&code, 100).is_some());
}

#[test]
fn login_codes_wait_in_bounded_number_and_expired_ones_make_room() {
    let codes = nessa_browser_sessions::application::LoginCodes::default();
    let minted: Vec<_> = (0..nessa_browser_sessions::application::LOGIN_CODE_CAPACITY)
        .map(|n| {
            let code = entrypoint::new_login_code().unwrap();
            codes
                .mint(&code, 100, login_grant(&format!("b{n}")))
                .unwrap();
            code
        })
        .collect();
    let extra = entrypoint::new_login_code().unwrap();
    assert_eq!(
        codes.mint(&extra, 100, login_grant("extra")),
        Err(nessa_browser_sessions::application::LoginCodeRefusal::TooMany)
    );
    let later = 100 + nessa_browser_sessions::domain::value_objects::LOGIN_CODE_SECONDS;
    assert!(codes.mint(&extra, later, login_grant("extra")).is_ok());
    assert!(codes.take(&minted[0], later).is_none());
    assert_eq!(
        codes.take(&extra, later).map(|grant| grant.credential_id),
        Some("extra".to_owned())
    );
}

#[tokio::test]
async fn a_withdrawn_code_cannot_be_claimed_and_only_its_minter_withdraws_it() {
    let codes = nessa_browser_sessions::application::LoginCodes::default();
    let code = entrypoint::new_login_code().unwrap();
    codes.mint(&code, 100, login_grant("browser-a")).unwrap();
    assert!(!codes.withdraw("browser-a", "someone-else").await.withdrew);
    assert!(!codes.withdraw("browser-b", "minter").await.withdrew);
    assert!(codes.withdraw("browser-a", "minter").await.withdrew);
    assert!(codes.take(&code, 101).is_none());
}

#[tokio::test]
async fn a_withdrawal_waits_for_a_claim_under_way() {
    let codes = std::sync::Arc::new(nessa_browser_sessions::application::LoginCodes::default());
    let held = codes.withdraw("browser-x", "minter").await;
    let waiting = {
        let codes = codes.clone();
        tokio::spawn(async move { codes.withdraw("browser-x", "minter").await.withdrew })
    };
    tokio::task::yield_now().await;
    assert!(!waiting.is_finished());
    drop(held);
    assert!(!waiting.await.unwrap());
}

struct Seeded(u64);
impl Seeded {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % bound
    }
}

#[derive(Clone, Copy)]
struct ModelCode {
    expires_at: u64,
    spent: bool,
}

#[tokio::test]
async fn login_claims_in_random_order_follow_the_browser_login_claim_model() {
    use nessa_browser_sessions::application::{LoginCodeRefusal, LOGIN_CODE_CAPACITY};
    use nessa_browser_sessions::domain::value_objects::LOGIN_CODE_SECONDS;
    let ours = page_headers("http://127.0.0.1:51235", "127.0.0.1:51235");
    let refused = [
        page_headers("http://127.0.0.1:51236", "127.0.0.1:51235"),
        page_headers("http://evil.example:51235", "evil.example:51235"),
        page_headers("null", "127.0.0.1:51235"),
    ];
    for seed in 1..=150_u64 {
        let (state, authority) = fixture(MembershipRole::Admin);
        *authority.proof_expires_at.lock().unwrap() = None;
        {
            let mut snapshot = authority.snapshot.lock().unwrap();
            snapshot.credential = Credential::new(
                CredentialId::new("credential").unwrap(),
                PrincipalId::new("principal").unwrap(),
                OrganizationId::new("organization").unwrap(),
                AudienceId::new("gateway").unwrap(),
                100,
                None,
                vec![],
            )
            .unwrap();
            snapshot.origin = test_product_origin(&snapshot.credential);
        }
        let admin = Arc::new(IssuingWindows::default());
        let state = state
            .with_browser_sessions(Arc::new(MemorySessions::default()))
            .with_windows(admin.clone());
        let mut random = Seeded(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut now = 100_u64;
        let mut codes = Vec::new();
        let mut model: Vec<ModelCode> = Vec::new();
        let mut sessions = 0_usize;
        for _ in 0..60 {
            match random.below(4) {
                0 => {
                    let code = entrypoint::new_login_code().unwrap();
                    let waiting = model
                        .iter()
                        .filter(|each| !each.spent && now < each.expires_at)
                        .count();
                    let minted = state.browser.login_codes.mint(
                        &code,
                        now,
                        login_grant(&format!("browser-{}", codes.len())),
                    );
                    if waiting >= LOGIN_CODE_CAPACITY {
                        assert_eq!(minted, Err(LoginCodeRefusal::TooMany), "seed {seed}");
                    } else {
                        assert_eq!(minted, Ok(now + LOGIN_CODE_SECONDS), "seed {seed}");
                        codes.push(code);
                        model.push(ModelCode {
                            expires_at: now + LOGIN_CODE_SECONDS,
                            spent: false,
                        });
                    }
                }
                1 if !codes.is_empty() => {
                    let pick = random.below(codes.len() as u64) as usize;
                    let headers = refused[random.below(refused.len() as u64) as usize].clone();
                    let status =
                        entrypoint::claim(State(state.clone()), headers, claim_body(&codes[pick]))
                            .await
                            .status();
                    assert_eq!(status, StatusCode::FORBIDDEN, "seed {seed}");
                }
                2 if !codes.is_empty() => {
                    let pick = random.below(codes.len() as u64) as usize;
                    authority.now.store(now, Ordering::SeqCst);
                    let claimed = entrypoint::claim(
                        State(state.clone()),
                        ours.clone(),
                        claim_body(&codes[pick]),
                    )
                    .await;
                    let expected = &mut model[pick];
                    if !expected.spent && now < expected.expires_at {
                        assert_eq!(claimed.status(), StatusCode::NO_CONTENT, "seed {seed}");
                        let cookie = claimed.headers()[header::SET_COOKIE].to_str().unwrap();
                        assert!(
                            cookie.starts_with("nessa-local-session-51235="),
                            "seed {seed}"
                        );
                        sessions += 1;
                    } else {
                        assert_eq!(claimed.status(), StatusCode::UNAUTHORIZED, "seed {seed}");
                        assert!(claimed.headers().get(header::SET_COOKIE).is_none());
                    }
                    expected.spent = true;
                }
                _ => now += random.below(LOGIN_CODE_SECONDS),
            }
            let issued = admin.issued.lock().unwrap();
            assert_eq!(issued.len(), sessions, "seed {seed}");
            let mut ids: Vec<_> = issued
                .iter()
                .map(|each| each.credential_id.clone())
                .collect();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), sessions, "seed {seed}: one session per code");
        }
    }
}
