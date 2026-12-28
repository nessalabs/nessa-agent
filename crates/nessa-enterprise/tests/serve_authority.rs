mod common;

use common::*;
use http::{header, Method, Request, StatusCode};
use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper::client::conn::http1;
use hyper_util::rt::TokioIo;
use nessa_auth::domain::org_statement::StatementKind;
use nessa_auth::domain::OrganizationId;
use nessa_auth::{
    adapters::oidc::test_support::Provider, adapters::oidc::test_support::Signer as OidcSigner,
};
use nessa_auth_pairing::adapters::pairing::NativeIdentity;
use nessa_auth_pairing::application::pairing::PrivateKeyMaterial;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_auth_pairing::{
    adapters::org_statement::SignerError, adapters::org_statement::StatementSigner,
};
use nessa_data::SqlStore;
use nessa_deployment::Epoch;
use nessa_enterprise::application::{
    AdminSessions, ApplyAnswer, AuthorityApply, AuthorityCalls, AuthorityFeed, EnterpriseIdSource,
    EnterpriseStore, FeedAnswer, JoinAnswer, JoinTarget, SessionRefused, StoreAnswer,
};
use nessa_enterprise::domain::{
    Acceptance, Actor, AuthorityAddress, Change, Digest, EnterpriseId, EnterpriseName,
    EnterpriseOfOne, EnterpriseRecord, IdentitySource, InviteId, JoiningPeople, Milliseconds,
    OrgKeys, OrgName, PinnedKeys, Refusal, Revision, ViewApplied, DEFAULT_MAX_AGE_MS,
};
use nessa_enterprise::infrastructure::cedar::CedarEnterprisePolicy;
use nessa_enterprise::infrastructure::served::caller::ServedCallerCheck;
use nessa_enterprise::infrastructure::served::client::ServedAuthority;
use nessa_enterprise::infrastructure::served::oidc::OidcAdminSessions;
use nessa_enterprise::infrastructure::served::server::{serve_on, ServeLimits, ServedEndpoint};
use nessa_enterprise::infrastructure::served::tls::{self, TlsRootPins};
use nessa_enterprise::infrastructure::signer::{receive, AuthoritySigner};
use nessa_enterprise::infrastructure::sql::{SqlEnterpriseStore, SCHEMA};
use nessa_secrets::application::{KeyWraps, SecretStore};
use nessa_secrets::domain::ScopeClass;
use nessa_secrets::infrastructure::{MemoryKeyWrap, SqlSealedRows, SQL_SCHEMA as SECRETS_SCHEMA};
use nessa_types::http_origin::HttpOrigin;
use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName};
use serde_json::json;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Arc;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio_rustls::TlsConnector;
use zeroize::Zeroizing;

const NOW: u64 = 1_700_000_000_000;
const ORIGIN: &str = "https://enterprise.example";

fn epoch(value: u64) -> Epoch {
    Epoch::new(value).unwrap()
}

fn origin() -> HttpOrigin {
    HttpOrigin::parse(ORIGIN).unwrap()
}

fn wraps() -> KeyWraps {
    KeyWraps::new(
        "org-1",
        Arc::new(MemoryKeyWrap::generate(ScopeClass::Org).unwrap()),
        "cell-1",
        Arc::new(MemoryKeyWrap::generate(ScopeClass::Cell).unwrap()),
    )
    .unwrap()
}

struct OrgSigner(NativeIdentity);

impl OrgSigner {
    fn from_seed(seed: u8) -> Self {
        Self(NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([seed; 32]))).unwrap())
    }

    fn key(&self) -> DeviceKey {
        self.0.device_key()
    }
}

impl StatementSigner for OrgSigner {
    fn public_key(&self) -> DeviceKey {
        self.0.device_key()
    }

    fn sign(&self, kind: StatementKind, body: &[u8]) -> Result<[u8; 64], SignerError> {
        self.0
            .sign_org_statement(kind, body)
            .map_err(|_| SignerError::Unavailable)
    }
}

struct Counter(AtomicU8);

impl EnterpriseIdSource for Counter {
    fn enterprise_id(&self) -> EnterpriseId {
        enterprise(&format!("solo-{}", self.0.fetch_add(1, Ordering::SeqCst)))
    }

    fn invite_id(&self) -> InviteId {
        invite(&format!("inv-{}", self.0.fetch_add(1, Ordering::SeqCst)))
    }
}

struct Pki {
    server_chain_pem: Vec<u8>,
    server_key_pem: Vec<u8>,
    root_spki: Digest,
}

fn make_pki() -> Pki {
    let mut server_ca_params = CertificateParams::new(Vec::new()).unwrap();
    server_ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    server_ca_params
        .distinguished_name
        .push(DnType::CommonName, "Server CA");
    let server_ca_key = KeyPair::generate().unwrap();
    let server_ca_cert = server_ca_params.self_signed(&server_ca_key).unwrap();
    let server_ca_issuer = Issuer::from_params(&server_ca_params, &server_ca_key);

    let server_leaf_params = CertificateParams::new(vec!["enterprise.example".to_owned()]).unwrap();
    let server_leaf_key = KeyPair::generate().unwrap();
    let server_leaf_cert = server_leaf_params
        .signed_by(&server_leaf_key, &server_ca_issuer)
        .unwrap();

    let server_chain_pem =
        format!("{}\n{}", server_leaf_cert.pem(), server_ca_cert.pem()).into_bytes();
    let root_spki = tls::root_spki_sha256(&server_chain_pem).unwrap();
    Pki {
        server_chain_pem,
        server_key_pem: server_leaf_key.serialize_pem().into_bytes(),
        root_spki,
    }
}

struct RunningReplica {
    addr: SocketAddr,
    leading: Arc<AtomicBool>,
    shutdown: Option<oneshot::Sender<()>>,
    task: tokio::task::JoinHandle<()>,
    view_key: DeviceKey,
    store: Arc<SqlEnterpriseStore>,
}

impl RunningReplica {
    async fn stop(mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
        let _ = self.task.await;
    }
}

async fn start_replica(
    dir: &Path,
    ep: u64,
    wraps: KeyWraps,
    pki: &Pki,
    clock: Arc<TestClock>,
) -> RunningReplica {
    start_limited_replica(dir, ep, wraps, pki, clock, ServeLimits::default()).await
}

async fn start_limited_replica(
    dir: &Path,
    ep: u64,
    wraps: KeyWraps,
    pki: &Pki,
    clock: Arc<TestClock>,
    limits: ServeLimits,
) -> RunningReplica {
    let state_dir = dir.join("enterprise");
    nessa_local_storage::create_directory(&state_dir).unwrap();
    let ent_sql =
        SqlStore::sqlite(&state_dir.join("enterprise.sqlite3"), SCHEMA, epoch(ep)).unwrap();
    let store = Arc::new(SqlEnterpriseStore::new(
        ent_sql,
        DEFAULT_MAX_AGE_MS,
        clock.clone(),
    ));
    let sec_sql = SqlStore::sqlite(
        &state_dir.join("secrets.sqlite3"),
        SECRETS_SCHEMA,
        epoch(ep),
    )
    .unwrap();
    let secrets = SecretStore::new(Arc::new(SqlSealedRows::new(sec_sql)), wraps);
    let signer = Arc::new(AuthoritySigner::ensure(secrets, epoch(ep)).unwrap());
    let view_key = signer.key().unwrap();

    let (accepting, root_spki) =
        tls::accepting_any_client(&pki.server_chain_pem, &pki.server_key_pem).unwrap();
    let address = AuthorityAddress::new(origin(), root_spki);
    let calls = Arc::new(AuthorityCalls::new(
        store.clone(),
        store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(Counter(AtomicU8::new(1))),
        Arc::new(signer),
        address,
    ));
    let provider = Provider::serving(&[]);
    let checker = Arc::new(ServedCallerCheck::for_term(
        origin(),
        store.clone(),
        Arc::new(OidcAdminSessions::new(provider)),
    ));
    let leading = Arc::new(AtomicBool::new(true));
    let leading_flag = leading.clone();
    let endpoint = Arc::new(ServedEndpoint {
        checker,
        calls,
        clock,
        leading: Arc::new(move || leading_flag.load(Ordering::SeqCst)),
        limits,
        #[cfg(feature = "eval")]
        eval_boot: None,
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (tx, rx) = oneshot::channel();
    let task = tokio::spawn(serve_on(listener, accepting, endpoint, rx));
    RunningReplica {
        addr,
        leading,
        shutdown: Some(tx),
        task,
        view_key,
        store,
    }
}

fn client_for(
    pki: &Pki,
    addr: SocketAddr,
    signer: Arc<OrgSigner>,
    organization: OrganizationId,
    clock: Arc<TestClock>,
) -> ServedAuthority {
    let address = AuthorityAddress::new(origin(), pki.root_spki);
    ServedAuthority::new(
        address,
        TlsRootPins::single(pki.root_spki),
        signer,
        organization,
        clock,
    )
    .with_connect_addr(addr)
}

async fn seed_and_join(
    store: &SqlEnterpriseStore,
    org_a: &OrganizationId,
    signer_a: &OrgSigner,
    client: &ServedAuthority,
) {
    assert!(matches!(
        EnterpriseStore::found(
            store,
            served("ent-e", person(1), "founder-sub"),
            &Actor::Authority
        )
        .await,
        StoreAnswer::Committed(_)
    ));
    let of_one = EnterpriseRecord::of_one(EnterpriseOfOne {
        id: enterprise("solo-a"),
        name: EnterpriseName::new("Solo A").unwrap(),
        identity: identity(),
        organization: org_a.clone(),
        organization_name: OrgName::new("Org A").unwrap(),
        keys: OrgKeys::new(vec![signer_a.key()]).unwrap(),
        origin: None,
    });
    assert!(matches!(
        EnterpriseStore::found(store, of_one, &Actor::Authority).await,
        StoreAnswer::Committed(_)
    ));
    let inv = invite("inv-first");
    assert!(matches!(
        EnterpriseStore::apply(
            store,
            &enterprise("ent-e"),
            Revision::new(1).unwrap(),
            &Change::Invite {
                invite: inv.clone(),
                organization_name: OrgName::new("Org A").unwrap(),
                expires_at_ms: Milliseconds::new(NOW + 60_000).unwrap(),
            },
            nessa_enterprise::application::StoreFacts {
                actor: &Actor::Person(person(1)),
                permission: nessa_enterprise::domain::Permission {
                    allowed: true,
                    checked_at: Revision::new(1).unwrap(),
                },
            },
        )
        .await,
        StoreAnswer::Committed(_)
    ));
    let joined = client
        .join(Acceptance {
            invite: inv,
            enterprise: enterprise("ent-e"),
            organization: org_a.clone(),
            current_enterprise: enterprise("solo-a"),
            keys: OrgKeys::new(vec![signer_a.key()]).unwrap(),
            origin: None,
            people: JoiningPeople::new(Vec::new()).unwrap(),
            accepted_by: person(1),
        })
        .await;
    assert!(matches!(joined, JoinAnswer::Joined { .. }));
}

#[tokio::test]
async fn spec_entorg_025_restart_keeps_records() {
    let dir = TempDir::new().unwrap();
    let wraps = wraps();
    let pki = make_pki();
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let org_a = org("org-a");
    let signer_a = Arc::new(OrgSigner::from_seed(10));

    let r1 = start_replica(dir.path(), 1, wraps.clone(), &pki, clock.clone()).await;
    let c1 = client_for(
        &pki,
        r1.addr,
        signer_a.clone(),
        org_a.clone(),
        clock.clone(),
    );
    seed_and_join(r1.store.as_ref(), &org_a, &signer_a, &c1).await;
    let key1 = r1.view_key;
    let audit1 = EnterpriseStore::audit(r1.store.as_ref(), &enterprise("ent-e"))
        .await
        .unwrap();
    r1.stop().await;

    let r2 = start_replica(dir.path(), 2, wraps, &pki, clock.clone()).await;
    assert_eq!(r2.view_key, key1);
    let audit2 = EnterpriseStore::audit(r2.store.as_ref(), &enterprise("ent-e"))
        .await
        .unwrap();
    assert_eq!(audit2, audit1);
    let c2 = client_for(&pki, r2.addr, signer_a, org_a.clone(), clock);
    let FeedAnswer::View(signed) = c2.view(&org_a, None).await else {
        panic!("expected view after restart");
    };
    let pinned = PinnedKeys::new(enterprise("ent-e"), org_a, [key1]);
    assert!(matches!(
        receive(None, &signed, &pinned).view,
        ViewApplied::Applied(_)
    ));
    r2.stop().await;
}

#[tokio::test]
async fn spec_entorg_025_deposed_replica_writes_nothing() {
    let dir = TempDir::new().unwrap();
    let wraps = wraps();
    let pki = make_pki();
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let org_a = org("org-a");
    let signer_a = Arc::new(OrgSigner::from_seed(10));

    let r1 = start_replica(dir.path(), 1, wraps.clone(), &pki, clock.clone()).await;
    let c1 = client_for(
        &pki,
        r1.addr,
        signer_a.clone(),
        org_a.clone(),
        clock.clone(),
    );
    seed_and_join(r1.store.as_ref(), &org_a, &signer_a, &c1).await;
    let rev_before = EnterpriseStore::read(r1.store.as_ref(), &enterprise("ent-e"))
        .await
        .unwrap()
        .unwrap()
        .revision();

    let r2 = start_replica(dir.path(), 2, wraps, &pki, clock.clone()).await;
    assert_eq!(
        c1.apply(
            &org_a,
            Change::Leave {
                organization: org_a.clone(),
            },
        )
        .await,
        ApplyAnswer::Unreachable
    );
    let rev_mid = EnterpriseStore::read(r2.store.as_ref(), &enterprise("ent-e"))
        .await
        .unwrap()
        .unwrap()
        .revision();
    assert_eq!(rev_mid, rev_before);

    r1.leading.store(false, Ordering::SeqCst);
    assert_eq!(
        c1.apply(
            &org_a,
            Change::Leave {
                organization: org_a.clone(),
            },
        )
        .await,
        ApplyAnswer::Unreachable
    );
    let rev_after = EnterpriseStore::read(r2.store.as_ref(), &enterprise("ent-e"))
        .await
        .unwrap()
        .unwrap()
        .revision();
    assert_eq!(rev_after, rev_before);
    r1.stop().await;
    r2.stop().await;
}

#[tokio::test]
async fn spec_entorg_025_standby_takes_over() {
    let dir = TempDir::new().unwrap();
    let wraps = wraps();
    let pki = make_pki();
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let org_a = org("org-a");
    let signer_a = Arc::new(OrgSigner::from_seed(10));

    let r1 = start_replica(dir.path(), 1, wraps.clone(), &pki, clock.clone()).await;
    let c1 = client_for(
        &pki,
        r1.addr,
        signer_a.clone(),
        org_a.clone(),
        clock.clone(),
    );
    seed_and_join(r1.store.as_ref(), &org_a, &signer_a, &c1).await;
    r1.stop().await;

    let r2 = start_replica(dir.path(), 2, wraps, &pki, clock.clone()).await;
    let c2 = client_for(&pki, r2.addr, signer_a, org_a.clone(), clock);
    assert_eq!(
        c2.apply(
            &org_a,
            Change::Leave {
                organization: org_a.clone(),
            },
        )
        .await,
        ApplyAnswer::Committed
    );
    r2.stop().await;
}

#[tokio::test]
async fn spec_entorg_025_found_once() {
    let dir = TempDir::new().unwrap();
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let state_dir = dir.path().join("enterprise");
    nessa_local_storage::create_directory(&state_dir).unwrap();
    let sql = SqlStore::sqlite(&state_dir.join("enterprise.sqlite3"), SCHEMA, epoch(1)).unwrap();
    let store = SqlEnterpriseStore::new(sql, DEFAULT_MAX_AGE_MS, clock);
    assert!(matches!(
        EnterpriseStore::found(
            &store,
            served("ent-e", person(1), "sub-1"),
            &Actor::Authority
        )
        .await,
        StoreAnswer::Committed(_)
    ));
    assert_eq!(
        EnterpriseStore::found(
            &store,
            served("ent-e", person(2), "sub-2"),
            &Actor::Authority
        )
        .await,
        StoreAnswer::Refused(Refusal::EnterpriseIdTaken)
    );
}

#[tokio::test]
async fn spec_entorg_025_views_signed_by_the_keyring() {
    let dir = TempDir::new().unwrap();
    let wraps = wraps();
    let pki = make_pki();
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let org_a = org("org-a");
    let signer_a = Arc::new(OrgSigner::from_seed(10));

    let r1 = start_replica(dir.path(), 1, wraps, &pki, clock.clone()).await;
    let c1 = client_for(&pki, r1.addr, signer_a, org_a.clone(), clock);
    seed_and_join(r1.store.as_ref(), &org_a, &OrgSigner::from_seed(10), &c1).await;
    let FeedAnswer::View(signed) = c1.view(&org_a, None).await else {
        panic!("expected view");
    };
    let pinned = PinnedKeys::new(enterprise("ent-e"), org_a, [r1.view_key]);
    assert!(matches!(
        receive(None, &signed, &pinned).view,
        ViewApplied::Applied(_)
    ));
    r1.stop().await;
}

#[tokio::test]
async fn spec_entorg_025_http_answers_per_case() {
    let dir = TempDir::new().unwrap();
    let wraps = wraps();
    let pki = make_pki();
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let org_a = org("org-a");
    let signer_a = Arc::new(OrgSigner::from_seed(10));

    let r1 = start_replica(dir.path(), 1, wraps, &pki, clock.clone()).await;
    let c1 = client_for(
        &pki,
        r1.addr,
        signer_a.clone(),
        org_a.clone(),
        clock.clone(),
    );
    seed_and_join(r1.store.as_ref(), &org_a, &signer_a, &c1).await;

    let dialing = tls::dialing_pinned(TlsRootPins::single(pki.root_spki)).unwrap();
    let tcp = TcpStream::connect(r1.addr).await.unwrap();
    let tls_stream = TlsConnector::from(dialing.config)
        .connect(
            ServerName::try_from("enterprise.example".to_owned()).unwrap(),
            tcp,
        )
        .await
        .unwrap();
    let (mut sender, conn) = http1::handshake(TokioIo::new(tls_stream)).await.unwrap();
    let driver = tokio::spawn(async move {
        let _ = conn.await;
    });
    let bad_req = Request::builder()
        .method(Method::POST)
        .uri("/call")
        .header(header::HOST, "enterprise.example")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Full::new(Bytes::from_static(b"{not-a-frame")))
        .unwrap();
    let bad_resp = sender.send_request(bad_req).await.unwrap();
    assert_eq!(bad_resp.status(), StatusCode::BAD_REQUEST);
    let _ = bad_resp.into_body().collect().await;

    let unauth_body = json!({
        "id": "raw-unauth",
        "method": "enterprise.leave",
        "params": { "organization": "org-a" },
        "proof": {
            "statement": "e30.c2ln",
            "nonce": "AAAAAAAAAAAAAAAAAAAAAA"
        }
    })
    .to_string();
    let unauth_req = Request::builder()
        .method(Method::POST)
        .uri("/call")
        .header(header::HOST, "enterprise.example")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Full::new(Bytes::from(unauth_body)))
        .unwrap();
    let unauth_resp = sender.send_request(unauth_req).await.unwrap();
    assert_eq!(unauth_resp.status(), StatusCode::OK);
    let unauth_json: serde_json::Value =
        serde_json::from_slice(&unauth_resp.into_body().collect().await.unwrap().to_bytes())
            .unwrap();
    assert_eq!(unauth_json["id"], "raw-unauth");
    assert_eq!(unauth_json["error"]["code"], "unauthenticated");

    r1.leading.store(false, Ordering::SeqCst);
    let unavail_body = json!({
        "id": "raw-unavail",
        "method": "enterprise.leave",
        "params": { "organization": "org-a" },
        "proof": {
            "statement": "e30.c2ln",
            "nonce": "AAAAAAAAAAAAAAAAAAAAAA"
        }
    })
    .to_string();
    let unavail_req = Request::builder()
        .method(Method::POST)
        .uri("/call")
        .header(header::HOST, "enterprise.example")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Full::new(Bytes::from(unavail_body)))
        .unwrap();
    let unavail_resp = sender.send_request(unavail_req).await.unwrap();
    assert_eq!(unavail_resp.status(), StatusCode::OK);
    let unavail_json: serde_json::Value =
        serde_json::from_slice(&unavail_resp.into_body().collect().await.unwrap().to_bytes())
            .unwrap();
    assert_eq!(unavail_json["id"], "raw-unavail");
    assert_eq!(unavail_json["error"]["code"], "unavailable");
    driver.abort();
    r1.leading.store(true, Ordering::SeqCst);

    let mut roots = rustls::RootCertStore::empty();
    for cert in CertificateDer::pem_slice_iter(&pki.server_chain_pem) {
        let _ = roots.add(cert.unwrap());
    }
    let nameless = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_root_certificates(roots)
    .with_no_client_auth();
    let tcp = TcpStream::connect(r1.addr).await.unwrap();
    let answered = match TlsConnector::from(Arc::new(nameless))
        .connect(
            ServerName::try_from("enterprise.example".to_owned()).unwrap(),
            tcp,
        )
        .await
    {
        Ok(mut stream) => {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let _ = stream.write_all(b"POST /call HTTP/1.1\r\n\r\n").await;
            matches!(stream.read(&mut [0u8; 1]).await, Ok(1))
        }
        Err(_) => false,
    };
    assert!(!answered, "a connection with no client certificate");

    let wrong_client = client_for(
        &pki,
        r1.addr,
        Arc::new(OrgSigner::from_seed(99)),
        org_a.clone(),
        clock.clone(),
    );
    assert_eq!(
        wrong_client
            .apply(
                &org_a,
                Change::Leave {
                    organization: org_a.clone(),
                },
            )
            .await,
        ApplyAnswer::Refused(Refusal::NotPermitted)
    );

    assert_eq!(
        c1.apply(
            &org_a,
            Change::Leave {
                organization: org("org-b"),
            },
        )
        .await,
        ApplyAnswer::Refused(Refusal::NotPermitted)
    );

    r1.stop().await;
}

#[tokio::test]
async fn oidc_admin_sessions_checks_nonce_iat_exp_and_issuer() {
    let oidc_signer = OidcSigner::new("k1");
    let issuer = "https://idp.example";
    let provider = Provider::serving_as(issuer, &[&oidc_signer]);
    let sessions = OidcAdminSessions::new(provider);
    let source = IdentitySource {
        issuer: nessa_enterprise::domain::Issuer::new(issuer).unwrap(),
        client: nessa_enterprise::domain::ClientId::new("client-1").unwrap(),
        membership: nessa_enterprise::domain::MembershipSource::TokenClaim,
    };
    let now_secs = NOW / 1_000;
    let good_token = oidc_signer.sign(json!({
        "iss": issuer,
        "aud": "client-1",
        "sub": "admin-1",
        "nonce": "expected-nonce",
        "iat": now_secs - 30,
        "exp": now_secs + 300,
    }));
    let binding = sessions
        .verify(&source, &good_token, "expected-nonce", NOW)
        .await
        .unwrap();
    assert_eq!(binding.subject.as_str(), "admin-1");

    assert_eq!(
        sessions
            .verify(&source, &good_token, "wrong-nonce", NOW)
            .await,
        Err(SessionRefused::Invalid)
    );

    let stale_iat = oidc_signer.sign(json!({
        "iss": issuer,
        "aud": "client-1",
        "sub": "admin-1",
        "nonce": "expected-nonce",
        "iat": now_secs - 601,
        "exp": now_secs + 300,
    }));
    assert_eq!(
        sessions
            .verify(&source, &stale_iat, "expected-nonce", NOW)
            .await,
        Err(SessionRefused::Invalid)
    );

    let future_iat = oidc_signer.sign(json!({
        "iss": issuer,
        "aud": "client-1",
        "sub": "admin-1",
        "nonce": "expected-nonce",
        "iat": now_secs + 120,
        "exp": now_secs + 300,
    }));
    assert_eq!(
        sessions
            .verify(&source, &future_iat, "expected-nonce", NOW)
            .await,
        Err(SessionRefused::Invalid)
    );

    let wrong_azp = oidc_signer.sign(json!({
        "iss": issuer,
        "aud": "client-1",
        "azp": "other-client",
        "sub": "admin-1",
        "nonce": "expected-nonce",
        "iat": now_secs - 30,
        "exp": now_secs + 300,
    }));
    assert_eq!(
        sessions
            .verify(&source, &wrong_azp, "expected-nonce", NOW)
            .await,
        Err(SessionRefused::Invalid)
    );

    let malformed_nbf = oidc_signer.sign(json!({
        "iss": issuer,
        "aud": "client-1",
        "sub": "admin-1",
        "nonce": "expected-nonce",
        "iat": now_secs - 30,
        "nbf": "not-a-number",
        "exp": now_secs + 300,
    }));
    assert_eq!(
        sessions
            .verify(&source, &malformed_nbf, "expected-nonce", NOW)
            .await,
        Err(SessionRefused::Invalid)
    );

    let expired = oidc_signer.sign(json!({
        "iss": issuer,
        "aud": "client-1",
        "sub": "admin-1",
        "nonce": "expected-nonce",
        "iat": now_secs - 100,
        "exp": now_secs,
    }));
    assert_eq!(
        sessions
            .verify(&source, &expired, "expected-nonce", NOW)
            .await,
        Err(SessionRefused::Invalid)
    );

    let wrong_issuer_source = IdentitySource {
        issuer: nessa_enterprise::domain::Issuer::new("https://other.example").unwrap(),
        client: source.client.clone(),
        membership: source.membership,
    };
    assert_eq!(
        sessions
            .verify(&wrong_issuer_source, &good_token, "expected-nonce", NOW)
            .await,
        Err(SessionRefused::Unavailable)
    );
}

#[tokio::test]
async fn leadership_lost_mid_view_returns_unavailable() {
    struct DeposingSigner {
        inner: Arc<AuthoritySigner>,
        leading: Arc<AtomicBool>,
    }

    #[async_trait::async_trait]
    impl nessa_enterprise::application::EnterpriseSigner for DeposingSigner {
        async fn sign(
            &self,
            view: nessa_enterprise::domain::EnterpriseView,
        ) -> Result<
            nessa_enterprise::application::SignedView,
            nessa_enterprise::application::SignerFault,
        > {
            let signed = self.inner.sign(view).await?;
            self.leading.store(false, Ordering::SeqCst);
            Ok(signed)
        }

        async fn current_key(
            &self,
        ) -> Result<DeviceKey, nessa_enterprise::application::SignerFault> {
            self.inner.current_key().await
        }
    }

    let dir = TempDir::new().unwrap();
    let wraps = wraps();
    let pki = make_pki();
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let org_a = org("org-a");
    let signer_a = Arc::new(OrgSigner::from_seed(17));

    let state_dir = dir.path().join("enterprise");
    nessa_local_storage::create_directory(&state_dir).unwrap();
    let ent_sql =
        SqlStore::sqlite(&state_dir.join("enterprise.sqlite3"), SCHEMA, epoch(1)).unwrap();
    let store = Arc::new(SqlEnterpriseStore::new(
        ent_sql,
        DEFAULT_MAX_AGE_MS,
        clock.clone(),
    ));
    let sec_sql =
        SqlStore::sqlite(&state_dir.join("secrets.sqlite3"), SECRETS_SCHEMA, epoch(1)).unwrap();
    let secrets = SecretStore::new(Arc::new(SqlSealedRows::new(sec_sql)), wraps);
    let authority_signer = Arc::new(AuthoritySigner::ensure(secrets, epoch(1)).unwrap());
    let leading = Arc::new(AtomicBool::new(true));
    let deposing_signer = Arc::new(DeposingSigner {
        inner: authority_signer,
        leading: leading.clone(),
    });

    let (accepting, root_spki) =
        tls::accepting_any_client(&pki.server_chain_pem, &pki.server_key_pem).unwrap();
    let address = AuthorityAddress::new(origin(), root_spki);
    let calls = Arc::new(AuthorityCalls::new(
        store.clone(),
        store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(Counter(AtomicU8::new(1))),
        deposing_signer,
        address,
    ));
    let provider = Provider::serving(&[]);
    let checker = Arc::new(ServedCallerCheck::for_term(
        origin(),
        store.clone(),
        Arc::new(OidcAdminSessions::new(provider)),
    ));
    let leading_flag = leading.clone();
    let endpoint = Arc::new(ServedEndpoint {
        checker,
        calls,
        clock: clock.clone(),
        leading: Arc::new(move || leading_flag.load(Ordering::SeqCst)),
        limits: ServeLimits::default(),
        #[cfg(feature = "eval")]
        eval_boot: None,
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (tx, rx) = oneshot::channel();
    let task = tokio::spawn(serve_on(listener, accepting, endpoint, rx));

    let client = client_for(&pki, addr, signer_a.clone(), org_a.clone(), clock);
    seed_and_join(store.as_ref(), &org_a, &signer_a, &client).await;

    let fetched = client.view(&org_a, None).await;
    assert_eq!(fetched, FeedAnswer::Unreachable);
    assert!(!leading.load(Ordering::SeqCst));

    let _ = tx.send(());
    let _ = task.await;
}

async fn stranger(
    pki: &Pki,
    addr: SocketAddr,
) -> tokio_rustls::client::TlsStream<tokio::net::TcpStream> {
    let dialing = tls::dialing_pinned(TlsRootPins::single(pki.root_spki)).unwrap();
    let tcp = tokio::net::TcpStream::connect(addr).await.unwrap();
    tokio_rustls::TlsConnector::from(dialing.config)
        .connect("enterprise.example".try_into().unwrap(), tcp)
        .await
        .unwrap()
}

async fn answered(stream: &mut tokio_rustls::client::TlsStream<tokio::net::TcpStream>) -> String {
    let mut out = Vec::new();
    let _ = stream.read_to_end(&mut out).await;
    String::from_utf8_lossy(&out).into_owned()
}

#[tokio::test]
async fn spec_entorg_025_stalled_stranger_is_dropped() {
    let dir = TempDir::new().unwrap();
    let pki = make_pki();
    let replica = start_limited_replica(
        dir.path(),
        1,
        wraps(),
        &pki,
        Arc::new(TestClock::default()),
        ServeLimits {
            connections: 1,
            connection_time: std::time::Duration::from_millis(400),
            ..ServeLimits::default()
        },
    )
    .await;
    let mut stalled = stranger(&pki, replica.addr).await;
    stalled
        .write_all(b"POST /call HTTP/1.1\r\nhost: a\r\ncontent-length: 10\r\n\r\n{")
        .await
        .unwrap();
    let mut second = tokio::net::TcpStream::connect(replica.addr).await.unwrap();
    assert!(matches!(second.read(&mut [0u8; 1]).await, Ok(0) | Err(_)));
    assert_eq!(answered(&mut stalled).await, "");
    let mut third = stranger(&pki, replica.addr).await;
    third
        .write_all(b"GET / HTTP/1.1\r\nhost: a\r\nconnection: close\r\n\r\n")
        .await
        .unwrap();
    assert!(answered(&mut third).await.starts_with("HTTP/1.1 404"));
    replica.stop().await;
}

#[tokio::test]
async fn spec_entorg_025_bodies_at_once_are_bounded() {
    let dir = TempDir::new().unwrap();
    let pki = make_pki();
    let replica = start_limited_replica(
        dir.path(),
        1,
        wraps(),
        &pki,
        Arc::new(TestClock::default()),
        ServeLimits {
            body_bytes_at_once: 8,
            ..ServeLimits::default()
        },
    )
    .await;
    for (body, status) in [("12345678", "400"), ("123456789", "503"), ("{}", "400")] {
        let mut stream = stranger(&pki, replica.addr).await;
        let length = body.len();
        stream
            .write_all(
                format!("POST /call HTTP/1.1\r\nhost: a\r\nconnection: close\r\ncontent-length: {length}\r\n\r\n{body}")
                    .as_bytes(),
            )
            .await
            .unwrap();
        let answer = answered(&mut stream).await;
        assert!(
            answer.starts_with(&format!("HTTP/1.1 {status}")),
            "{answer}"
        );
    }
    replica.stop().await;
}
