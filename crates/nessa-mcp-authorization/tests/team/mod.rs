use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use nessa_auth::domain::{GroupId, OrganizationId};
use url::Url;

use crate::application::team_connectors::{
    ConnectorId, ConnectorKind, ConnectorName, TeamConnector,
};
use crate::application::team_credentials::{ConnectorCredentials, SecretApplied, SecretRevision};
use crate::application::team_owner::{
    ConfirmAnswer, ConsentSite, TeamAuthorize, TeamConnectorOwner, TeamConnectorStatus, TeamRevoke,
};
use crate::application::{
    AdmissionRefusal, AuthClock, Entropy, OAuthCallFailure, OAuthHttp, OAuthResponse, TokenMaterial,
};
use crate::domain::{
    Arrival, AttemptNonce, CallbackRefusal, ConnectorGrant, ConnectorRow, CredentialState,
    RefreshClaim, RefreshOutcome, ATTEMPT_TTL_MS,
};
use crate::infrastructure::central_callback::{
    ConsentCallbackHost, ConsentCallbackQuery, ConsentState, OneDeployment, RoutedCallbackHost,
};
use crate::infrastructure::connector_credentials::{
    LocalKeySeal, MemoryConnectorCredentials, SqlConnectorCredentials, SCHEMA,
};
use crate::infrastructure::MemoryAuthorization;

const RESOURCE: &str = "https://mcp.example/mcp";
const TOKEN: &str = "https://as.example/token";

struct Counter(AtomicU8);

impl Entropy for Counter {
    fn bytes(&self, len: usize) -> Result<Vec<u8>, ()> {
        let seed = self.0.fetch_add(1, Ordering::SeqCst);
        Ok((0..len)
            .map(|index| seed.wrapping_mul(31).wrapping_add(index as u8))
            .collect())
    }
}

struct HeldTokens {
    inner: Arc<MemoryAuthorization>,
    hold: AtomicBool,
    entered: AtomicUsize,
}

#[async_trait]
impl OAuthHttp for HeldTokens {
    async fn get(&self, url: &str) -> Result<OAuthResponse, OAuthCallFailure> {
        self.inner.get(url).await
    }

    async fn post_form(&self, url: &str, body: &str) -> Result<OAuthResponse, OAuthCallFailure> {
        if url == TOKEN {
            self.entered.fetch_add(1, Ordering::SeqCst);
            while self.hold.load(Ordering::SeqCst) {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        }
        self.inner.post_form(url, body).await
    }

    async fn post_json(&self, url: &str, body: &str) -> Result<OAuthResponse, OAuthCallFailure> {
        self.inner.post_json(url, body).await
    }
}

fn organization() -> OrganizationId {
    OrganizationId::new("org-1").unwrap()
}

fn connector() -> TeamConnector {
    TeamConnector {
        id: ConnectorId::new("cn_aaaaaaaaaa").unwrap(),
        owner: GroupId::new("org-1").unwrap(),
        kind: ConnectorKind::remote_mcp(RESOURCE).unwrap(),
        name: ConnectorName::new("Docs").unwrap(),
    }
}

fn site(deployment: &str) -> ConsentSite {
    ConsentSite {
        deployment: deployment.into(),
        origin: Url::parse("http://127.0.0.1:7777").unwrap(),
    }
}

fn owner_on(
    credentials: Arc<dyn ConnectorCredentials>,
    http: Arc<dyn OAuthHttp>,
    clock: Arc<dyn AuthClock>,
    deployment: &str,
    seed: u8,
) -> Arc<TeamConnectorOwner> {
    Arc::new(TeamConnectorOwner::new(
        credentials,
        http,
        clock,
        Arc::new(Counter(AtomicU8::new(seed))),
        site(deployment),
    ))
}

fn owner(
    memory: &Arc<MemoryAuthorization>,
    credentials: &MemoryConnectorCredentials,
) -> Arc<TeamConnectorOwner> {
    owner_on(
        Arc::new(credentials.clone()),
        memory.clone(),
        memory.clone(),
        "dep-a",
        1,
    )
}

fn answer(status: u16, body: &str) -> Result<OAuthResponse, OAuthCallFailure> {
    Ok(OAuthResponse {
        status,
        body: body.into(),
        www_authenticate: None,
    })
}

async fn push_discovery(memory: &MemoryAuthorization) {
    memory
        .push_route(
            RESOURCE,
            Ok(OAuthResponse {
                status: 401,
                body: String::new(),
                www_authenticate: Some(
                    "Bearer resource_metadata=\"https://mcp.example/.well-known/oauth-protected-resource\""
                        .into(),
                ),
            }),
        )
        .await;
    memory
        .push_route(
            "https://mcp.example/.well-known/oauth-protected-resource",
            answer(200, r#"{"resource":"https://mcp.example/mcp","authorization_servers":["https://as.example"],"scopes_supported":["mcp"]}"#),
        )
        .await;
    memory
        .push_route(
            "https://as.example/.well-known/oauth-authorization-server",
            answer(200, r#"{"issuer":"https://as.example","authorization_endpoint":"https://as.example/authorize","token_endpoint":"https://as.example/token","registration_endpoint":"https://as.example/register","revocation_endpoint":"https://as.example/revoke","code_challenge_methods_supported":["S256"]}"#),
        )
        .await;
    memory
        .push_route(
            "https://as.example/register",
            answer(201, r#"{"client_id":"client"}"#),
        )
        .await;
}

fn id_token(account: &str) -> String {
    let claims = URL_SAFE_NO_PAD.encode(format!(r#"{{"email":"{account}"}}"#));
    format!("e30.{claims}.sig")
}

fn tokens(access: &str, refresh: &str, account: &str) -> Result<OAuthResponse, OAuthCallFailure> {
    answer(
        200,
        &format!(
            r#"{{"access_token":"{access}","refresh_token":"{refresh}","expires_in":60,"id_token":"{}"}}"#,
            id_token(account)
        ),
    )
}

struct Started {
    nonce: AttemptNonce,
    consent_url: String,
    binder: String,
}

async fn start(owner: &TeamConnectorOwner, memory: &MemoryAuthorization) -> Started {
    push_discovery(memory).await;
    let TeamAuthorize::PendingConsent {
        attempt_id,
        start_url,
        ..
    } = owner
        .authorize(&organization(), &connector())
        .await
        .unwrap()
    else {
        panic!("expected consent");
    };
    let token = start_url.rsplit('/').next().unwrap();
    let (opened, consent_url, binder) = owner.open_start(token).expect("start link opens once");
    assert_eq!(opened.text(), attempt_id);
    assert!(owner.open_start(token).is_none());
    Started {
        nonce: AttemptNonce::parse(&attempt_id).unwrap(),
        consent_url,
        binder: binder.text(),
    }
}

async fn ready_row(owner: &TeamConnectorOwner, memory: &MemoryAuthorization) {
    let started = start(owner, memory).await;
    memory
        .push_route(TOKEN, tokens("access-1", "refresh-1", "admin@a"))
        .await;
    owner
        .deliver(started.nonce, Some("code".into()), None)
        .await
        .unwrap();
    let Arrival::Show { confirm, .. } = owner.arrive(&started.nonce, Some(&started.binder)) else {
        panic!("expected the confirm page");
    };
    assert_eq!(
        owner
            .confirm(&started.nonce, &started.binder, &confirm.text())
            .await,
        ConfirmAnswer::Stored { generation: 1 }
    );
}

fn query_param(url: &str, name: &str) -> Option<String> {
    Url::parse(url)
        .ok()?
        .query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
}

#[tokio::test]
async fn spec_conn_002_kept_after_confirm() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let started = start(&owner, &memory).await;
    assert_eq!(
        query_param(&started.consent_url, "state").unwrap(),
        format!("dep-a.{}", started.nonce.text())
    );
    memory
        .push_route(TOKEN, tokens("access-1", "refresh-1", "admin@a"))
        .await;
    let confirm_url = owner
        .deliver(started.nonce, Some("code".into()), None)
        .await
        .unwrap();
    assert_eq!(
        query_param(confirm_url.as_str(), "attempt").unwrap(),
        started.nonce.text()
    );
    assert!(credentials
        .load(&organization(), &connector().id)
        .await
        .unwrap()
        .1
        .is_none());
    let Arrival::Show {
        account, confirm, ..
    } = owner.arrive(&started.nonce, Some(&started.binder))
    else {
        panic!("expected the confirm page");
    };
    assert_eq!(account.as_deref(), Some("admin@a"));
    assert!(credentials
        .load(&organization(), &connector().id)
        .await
        .unwrap()
        .1
        .is_none());
    assert_eq!(
        owner
            .confirm(&started.nonce, &started.binder, &confirm.text())
            .await,
        ConfirmAnswer::Stored { generation: 1 }
    );
    assert_eq!(
        owner.status(&organization(), &connector()).await,
        TeamConnectorStatus::Ready { generation: 1 }
    );
    let posts = memory.posts().await;
    let exchange = posts.iter().find(|(url, _, _)| url == TOKEN).unwrap();
    assert!(exchange.2.contains("code_verifier="));
}

#[tokio::test]
async fn spec_conn_002_other_session_refused() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let started = start(&owner, &memory).await;
    memory
        .push_route(TOKEN, tokens("access-1", "refresh-1", "admin@a"))
        .await;
    owner
        .deliver(started.nonce, Some("code".into()), None)
        .await
        .unwrap();
    let stranger = crate::domain::Secret32::new([9; 32]).text();
    assert_eq!(
        owner.arrive(&started.nonce, Some(&stranger)),
        Arrival::Refused
    );
    assert_eq!(
        owner.arrive(&started.nonce, Some(&started.binder)),
        Arrival::NoSuchAttempt
    );
    assert_eq!(owner.arrive(&started.nonce, None), Arrival::NoSuchAttempt);
    assert!(credentials
        .load(&organization(), &connector().id)
        .await
        .unwrap()
        .1
        .is_none());
}

#[tokio::test]
async fn spec_conn_002_injected_account_shown() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let started = start(&owner, &memory).await;
    memory
        .push_route(TOKEN, tokens("access-m", "refresh-m", "mallory@b"))
        .await;
    owner
        .deliver(started.nonce, Some("injected".into()), None)
        .await
        .unwrap();
    let Arrival::Show { account, .. } = owner.arrive(&started.nonce, Some(&started.binder)) else {
        panic!("expected the confirm page");
    };
    assert_eq!(account.as_deref(), Some("mallory@b"));
    assert!(owner.cancel(&started.nonce, &started.binder));
    assert!(credentials
        .load(&organization(), &connector().id)
        .await
        .unwrap()
        .1
        .is_none());
    assert_eq!(
        owner.status(&organization(), &connector()).await,
        TeamConnectorStatus::NeedsConsent
    );
}

#[tokio::test]
async fn spec_conn_004_other_deployment() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner_a = owner(&memory, &credentials);
    let started = start(&owner_a, &memory).await;
    let host = RoutedCallbackHost::new(
        site("dep-a").redirect_uri(),
        Arc::new(OneDeployment::new("dep-a", owner_a.clone())),
    );
    let forged = ConsentCallbackQuery::from_query(&format!(
        "state=dep-b.{}&code=stolen",
        started.nonce.text()
    ))
    .unwrap();
    assert_eq!(
        host.deliver(forged).await,
        Err(CallbackRefusal::UnknownDeployment)
    );
    let owner_b = owner_on(
        Arc::new(MemoryConnectorCredentials::new()),
        memory.clone(),
        memory.clone(),
        "dep-b",
        90,
    );
    assert_eq!(
        owner_b
            .deliver(started.nonce, Some("stolen".into()), None)
            .await,
        Err(CallbackRefusal::NoSuchAttempt)
    );
    assert_eq!(
        host.redirect_uri().as_str(),
        "http://127.0.0.1:7777/oauth/callback"
    );
}

#[tokio::test]
async fn spec_conn_003_lure_ends_attempt() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let adversary = owner(&memory, &credentials);
    let started = start(&adversary, &memory).await;
    memory
        .push_route(TOKEN, tokens("access-v", "refresh-v", "victim@a"))
        .await;
    adversary
        .deliver(started.nonce, Some("lured".into()), None)
        .await
        .unwrap();
    assert_eq!(adversary.arrive(&started.nonce, None), Arrival::Refused);
    assert_eq!(
        adversary
            .deliver(started.nonce, Some("lured".into()), None)
            .await,
        Err(CallbackRefusal::NoSuchAttempt)
    );
    assert_eq!(
        adversary.arrive(&started.nonce, Some(&started.binder)),
        Arrival::NoSuchAttempt
    );
    assert!(credentials
        .load(&organization(), &connector().id)
        .await
        .unwrap()
        .1
        .is_none());
}

#[tokio::test]
async fn spec_conn_003_one_delivery() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let started = start(&owner, &memory).await;
    owner
        .deliver(started.nonce, None, Some("access_denied".into()))
        .await
        .unwrap();
    assert_eq!(
        owner
            .deliver(started.nonce, Some("code".into()), None)
            .await,
        Err(CallbackRefusal::NoSuchAttempt)
    );
    assert_eq!(
        owner.arrive(&started.nonce, Some(&started.binder)),
        Arrival::Failed
    );
    assert!(!memory.posts().await.iter().any(|(url, _, _)| url == TOKEN));
}

#[tokio::test]
async fn spec_conn_004_latest_only() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let first = start(&owner, &memory).await;
    let second = start(&owner, &memory).await;
    assert_ne!(first.nonce, second.nonce);
    assert_eq!(
        owner.deliver(first.nonce, Some("code".into()), None).await,
        Err(CallbackRefusal::NoSuchAttempt)
    );
    memory.advance_to(1_000 + ATTEMPT_TTL_MS).await;
    assert_eq!(
        owner.deliver(second.nonce, Some("code".into()), None).await,
        Err(CallbackRefusal::Expired)
    );
}

#[tokio::test]
async fn spec_conn_005_consent_prompt() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    for _ in 0..3 {
        let started = start(&owner, &memory).await;
        assert_eq!(
            query_param(&started.consent_url, "prompt").as_deref(),
            Some("consent")
        );
        assert_eq!(
            query_param(&started.consent_url, "code_challenge_method").as_deref(),
            Some("S256")
        );
        assert!(query_param(&started.consent_url, "code_verifier").is_none());
    }
}

#[test]
fn spec_conn_004_state_parse() {
    let nonce = AttemptNonce::new([5; 16]);
    let state = ConsentState::parse(&format!("dep.with.dots.{}", nonce.text())).unwrap();
    assert_eq!(state.deployment, "dep.with.dots");
    assert_eq!(state.nonce, nonce);
    assert!(ConsentState::parse(&nonce.text()).is_none());
    assert!(ConsentState::parse("dep.notanonce").is_none());
    assert!(ConsentCallbackQuery::from_query("state=a.b&code=1&code=2").is_none());
    assert!(ConsentCallbackQuery::from_query(&format!("state=d.{}", nonce.text())).is_none());
    assert!(
        ConsentCallbackQuery::from_query(&format!("state=d.{}&code=1&error=x", nonce.text()))
            .is_none()
    );
}

fn seeded(generation: u64, expires_at_ms: u64) -> ConnectorRow {
    ConnectorRow {
        grant: Some(ConnectorGrant {
            resource: RESOURCE.into(),
            issuer: "https://as.example".into(),
            token_endpoint: TOKEN.into(),
            revocation_endpoint: Some("https://as.example/revoke".into()),
            client_id: "client".into(),
            account: Some("admin@a".into()),
        }),
        material: Some(TokenMaterial {
            access_token: format!("access-{generation}"),
            refresh_token: Some(format!("refresh-{generation}")),
            generation,
        }),
        expires_at_ms: Some(expires_at_ms),
        claim: None,
        state: CredentialState::Ready,
    }
}

fn refresh_posts(posts: &[(String, bool, String)]) -> Vec<String> {
    posts
        .iter()
        .filter(|(url, _, body)| url == TOKEN && body.contains("grant_type=refresh_token"))
        .map(|(_, _, body)| body.clone())
        .collect()
}

#[tokio::test]
async fn spec_conn_006_leader_change() {
    let memory = Arc::new(MemoryAuthorization::new());
    let first = MemoryConnectorCredentials::new();
    first
        .apply(
            &organization(),
            &connector().id,
            SecretRevision::ABSENT,
            Some(seeded(1, 500)),
        )
        .await
        .unwrap();
    let held = Arc::new(HeldTokens {
        inner: memory.clone(),
        hold: AtomicBool::new(true),
        entered: AtomicUsize::new(0),
    });
    let zombie = owner_on(
        Arc::new(first.clone()),
        held.clone(),
        memory.clone(),
        "dep-a",
        1,
    );
    memory
        .push_route(TOKEN, tokens("access-2", "refresh-2", "admin@a"))
        .await;
    let pending = {
        let zombie = zombie.clone();
        tokio::spawn(async move { zombie.bearer(&organization(), &connector().id, None).await })
    };
    while held.entered.load(Ordering::SeqCst) == 0 {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    let second = first.at_epoch(2).await;
    let leader = owner_on(
        Arc::new(second.clone()),
        memory.clone(),
        memory.clone(),
        "dep-a",
        50,
    );
    assert_eq!(
        leader.bearer(&organization(), &connector().id, None).await,
        Err(AdmissionRefusal::Unauthorized)
    );
    held.hold.store(false, Ordering::SeqCst);
    assert_eq!(pending.await.unwrap(), Err(AdmissionRefusal::Unauthorized));
    let posts = refresh_posts(&memory.posts().await);
    assert_eq!(posts.len(), 1);
    assert!(posts[0].contains("refresh_token=refresh-1&"));
    let row = second
        .load(&organization(), &connector().id)
        .await
        .unwrap()
        .1
        .unwrap();
    assert_eq!(row.state, CredentialState::NeedsConsent);
    assert!(row.claim.is_none());
    assert_eq!(
        leader.bearer(&organization(), &connector().id, None).await,
        Err(AdmissionRefusal::Unauthorized)
    );
    assert_eq!(refresh_posts(&memory.posts().await).len(), 1);
}

#[tokio::test]
async fn spec_conn_006_single_flight() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    credentials
        .apply(
            &organization(),
            &connector().id,
            SecretRevision::ABSENT,
            Some(seeded(1, 500)),
        )
        .await
        .unwrap();
    memory
        .push_route(TOKEN, tokens("access-2", "refresh-2", "admin@a"))
        .await;
    let owner = owner(&memory, &credentials);
    let callers: Vec<_> = (0..4)
        .map(|_| {
            let owner = owner.clone();
            tokio::spawn(async move { owner.bearer(&organization(), &connector().id, None).await })
        })
        .collect();
    for caller in callers {
        let token = caller.await.unwrap().unwrap().unwrap();
        assert_eq!(token.generation, 2);
        assert_eq!(token.access_token, "access-2");
    }
    assert_eq!(refresh_posts(&memory.posts().await).len(), 1);
}

#[tokio::test]
async fn spec_conn_006_lost_refresh() {
    for lost in [true, false] {
        let memory = Arc::new(MemoryAuthorization::new());
        let credentials = MemoryConnectorCredentials::new();
        credentials
            .apply(
                &organization(),
                &connector().id,
                SecretRevision::ABSENT,
                Some(seeded(1, 500)),
            )
            .await
            .unwrap();
        let reply = if lost {
            Err(OAuthCallFailure::Lost)
        } else {
            answer(400, r#"{"error":"invalid_grant"}"#)
        };
        memory.push_route(TOKEN, reply).await;
        let owner = owner(&memory, &credentials);
        assert_eq!(
            owner.bearer(&organization(), &connector().id, None).await,
            Err(AdmissionRefusal::Unauthorized)
        );
        assert_eq!(
            owner.status(&organization(), &connector()).await,
            TeamConnectorStatus::NeedsConsent
        );
        assert_eq!(
            owner.bearer(&organization(), &connector().id, None).await,
            Err(AdmissionRefusal::Unauthorized)
        );
        assert_eq!(refresh_posts(&memory.posts().await).len(), 1);
    }
}

#[tokio::test]
async fn spec_conn_006_not_sent() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    credentials
        .apply(
            &organization(),
            &connector().id,
            SecretRevision::ABSENT,
            Some(seeded(1, 500)),
        )
        .await
        .unwrap();
    let owner = owner(&memory, &credentials);
    assert_eq!(
        owner.bearer(&organization(), &connector().id, None).await,
        Err(AdmissionRefusal::Unreachable)
    );
    let row = credentials
        .load(&organization(), &connector().id)
        .await
        .unwrap()
        .1
        .unwrap();
    assert_eq!(row.state, CredentialState::Ready);
    assert!(row.claim.is_none());
}

#[tokio::test]
async fn spec_conn_006_rejected_generation() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    ready_row(&owner, &memory).await;
    let handed = owner
        .bearer(&organization(), &connector().id, None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(handed.generation, 1);
    memory
        .push_route(TOKEN, tokens("access-2", "refresh-2", "admin@a"))
        .await;
    let replaced = owner
        .bearer(&organization(), &connector().id, Some(1))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(replaced.generation, 2);
    let again = owner
        .bearer(&organization(), &connector().id, Some(1))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(again.generation, 2);
    assert_eq!(refresh_posts(&memory.posts().await).len(), 1);
}

#[tokio::test]
async fn spec_conn_007_revoke() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    ready_row(&owner, &memory).await;
    assert_eq!(
        owner.revoke(&organization(), &connector().id).await,
        Ok(TeamRevoke::Removed)
    );
    assert_eq!(
        owner.revoke(&organization(), &connector().id).await,
        Ok(TeamRevoke::Absent)
    );
    assert!(memory.posts().await.iter().any(
        |(url, _, body)| url == "https://as.example/revoke" && body.contains("token=refresh-1")
    ));
    assert_eq!(
        owner.bearer(&organization(), &connector().id, None).await,
        Err(AdmissionRefusal::Unauthorized)
    );
}

#[test]
fn spec_conn_006_own_claim() {
    let row = seeded(3, 500);
    let claimed = row.claim(2).unwrap();
    assert!(claimed.claim(2).is_none());
    let rotated = RefreshOutcome::Rotated {
        access_token: "a".into(),
        refresh_token: None,
        expires_at_ms: None,
    };
    assert!(claimed
        .publish(
            RefreshClaim {
                epoch: 1,
                generation: 3
            },
            rotated.clone()
        )
        .is_none());
    assert!(row
        .publish(
            RefreshClaim {
                epoch: 2,
                generation: 3
            },
            rotated.clone()
        )
        .is_none());
    let published = claimed
        .publish(
            RefreshClaim {
                epoch: 2,
                generation: 3,
            },
            rotated,
        )
        .unwrap();
    assert_eq!(published.generation(), Some(4));
    assert_eq!(
        published.material.unwrap().refresh_token.as_deref(),
        Some("refresh-3")
    );
    let orphaned = claimed.orphaned_claim().unwrap();
    assert_eq!(orphaned.state, CredentialState::NeedsConsent);
    assert!(orphaned.claim(5).is_none());
}

fn sqlite_store(
    path: &std::path::Path,
    epoch: u64,
    key: &std::path::Path,
) -> SqlConnectorCredentials {
    SqlConnectorCredentials::new(
        nessa_sql::SqlStore::sqlite(path, SCHEMA, nessa_sql::Epoch::new(epoch).unwrap()).unwrap(),
        Arc::new(LocalKeySeal::open(key).unwrap()),
    )
}

#[tokio::test]
async fn spec_conn_007_sqlite_fence() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("connector-credentials.sqlite3");
    let key = private.join("connector-keys");
    let first = sqlite_store(&path, 1, &key);
    let (org, id) = (organization(), connector().id);
    assert_eq!(
        first
            .apply(&org, &id, SecretRevision::ABSENT, Some(seeded(1, 500)))
            .await
            .unwrap(),
        SecretApplied::Applied(SecretRevision::new(1))
    );
    assert_eq!(
        first
            .apply(&org, &id, SecretRevision::ABSENT, Some(seeded(1, 500)))
            .await
            .unwrap(),
        SecretApplied::Stale(SecretRevision::new(1))
    );
    let claimed = seeded(1, 500).claim(1).unwrap();
    assert_eq!(
        first
            .apply(&org, &id, SecretRevision::new(1), Some(claimed.clone()))
            .await
            .unwrap(),
        SecretApplied::Applied(SecretRevision::new(2))
    );
    let raw = std::fs::read(&path).unwrap();
    assert!(!raw.windows(8).any(|window| window == b"access-1"));
    let second = sqlite_store(&path, 2, &key);
    let (revision, kept) = second.load(&org, &id).await.unwrap();
    let kept = kept.unwrap();
    assert_eq!(revision, SecretRevision::new(2));
    assert_eq!(kept.claim, claimed.claim);
    assert_eq!(
        first
            .apply(&org, &id, SecretRevision::new(2), None)
            .await
            .unwrap(),
        SecretApplied::Deposed
    );
    assert_eq!(
        second
            .apply(&org, &id, SecretRevision::new(2), None)
            .await
            .unwrap(),
        SecretApplied::Applied(SecretRevision::new(3))
    );
    assert_eq!(
        second.load(&org, &id).await.unwrap(),
        (SecretRevision::new(3), None)
    );
    assert_eq!(
        second
            .apply(&org, &id, SecretRevision::ABSENT, Some(seeded(1, 500)))
            .await
            .unwrap(),
        SecretApplied::Stale(SecretRevision::new(3))
    );
}
