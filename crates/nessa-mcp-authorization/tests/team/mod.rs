use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use nessa_auth_core::{GroupId, OrganizationId};
use url::Url;

use crate::application::team_connectors::{
    ConnectorId, ConnectorKind, ConnectorName, TeamConnector,
};
use crate::application::team_credentials::{
    ConnectorCredentials, ConnectorPresence, SecretApplied, SecretRevision,
};
use crate::application::team_owner::{
    ConfirmAnswer, ConsentSite, StartFailure, Swept, TeamAuthorize, TeamAuthorizeRefusal,
    TeamConnectorOwner, TeamConnectorStatus, TeamRevoke, MAX_REVOKE_TRIES,
};
use crate::application::{
    AdmissionRefusal, OAuthCallFailure, OAuthHttp, OAuthResponse, TokenMaterial,
};
use crate::domain::{
    Arrival, AttemptNonce, CallbackRefusal, ConnectorGrant, ConnectorRow, CredentialState,
    RefreshClaim, RefreshOutcome, ATTEMPT_TTL_MS,
};
use crate::infrastructure::central_callback::{
    ConsentCallbackHost, ConsentCallbackQuery, ConsentState, OneDeployment, RoutedCallbackHost,
};
use crate::infrastructure::connector_credentials::{
    KeySeal, MemoryConnectorCredentials, MemoryTeamAudit, SqlConnectorCredentials, SCHEMA,
};
use crate::infrastructure::MemoryAuthorization;
use nessa_timer::{Entropy, EntropyError, WallClock};

const RESOURCE: &str = "https://mcp.example/mcp";
const TOKEN: &str = "https://as.example/token";

struct Counter(AtomicU8);

impl Entropy for Counter {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), EntropyError> {
        let seed = self.0.fetch_add(1, Ordering::SeqCst);
        for (index, slot) in bytes.iter_mut().enumerate() {
            *slot = seed.wrapping_mul(31).wrapping_add(index as u8);
        }
        Ok(())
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
    clock: Arc<dyn WallClock>,
    deployment: &str,
    seed: u8,
) -> Arc<TeamConnectorOwner> {
    audited_on(
        credentials,
        http,
        clock,
        deployment,
        seed,
        MemoryTeamAudit::new(),
    )
}

fn audited_on(
    credentials: Arc<dyn ConnectorCredentials>,
    http: Arc<dyn OAuthHttp>,
    clock: Arc<dyn WallClock>,
    deployment: &str,
    seed: u8,
    audit: MemoryTeamAudit,
) -> Arc<TeamConnectorOwner> {
    Arc::new(TeamConnectorOwner::new(
        credentials,
        http,
        clock,
        Arc::new(Counter(AtomicU8::new(seed))),
        Arc::new(audit),
        site(deployment),
    ))
}

async fn settle() {
    for _ in 0..32 {
        tokio::task::yield_now().await;
    }
}

fn revoked(posts: &[(String, bool, String)], token: &str) -> bool {
    posts.iter().any(|(url, _, body)| {
        url == "https://as.example/revoke" && body.contains(&format!("token={token}&"))
    })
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
    let claims = URL_SAFE_NO_PAD.encode(format!(
        r#"{{"email":"{account}","email_verified":true,"sub":"subject-1"}}"#
    ));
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

static REQUESTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn start(owner: &TeamConnectorOwner, memory: &MemoryAuthorization) -> Started {
    push_discovery(memory).await;
    let ticket = owner.ticket();
    let request = format!(
        "request-{}",
        REQUESTS.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    );
    let TeamAuthorize::PendingConsent {
        attempt_id,
        start_url,
        ..
    } = owner
        .authorize(
            &organization(),
            &connector(),
            &request,
            ticket,
            "principal:admin",
        )
        .await
        .unwrap()
    else {
        panic!("expected consent");
    };
    let token = start_url.rsplit('/').next().unwrap();
    let shown = owner
        .starting(token)
        .expect("the start page names the connector");
    assert_eq!(shown.connector_name, "Docs");
    assert_eq!(shown.resource, RESOURCE);
    assert!(owner.starting(token).is_some());
    let (opened, consent_url, binder) = owner.open_start(token).expect("start link opens once");
    assert_eq!(opened.text(), attempt_id);
    assert_eq!(owner.open_start(token).err(), Some(StartFailure::Used));
    Started {
        nonce: AttemptNonce::parse(&attempt_id).unwrap(),
        consent_url,
        binder: binder.text(),
    }
}

async fn ready_row(owner: &TeamConnectorOwner, memory: &MemoryAuthorization) {
    ready_row_at(owner, memory, 1).await;
}

async fn ready_row_at(owner: &TeamConnectorOwner, memory: &MemoryAuthorization, generation: u64) {
    let started = start(owner, memory).await;
    memory
        .push_route(
            TOKEN,
            tokens(
                &format!("access-{generation}"),
                &format!("refresh-{generation}"),
                "admin@a",
            ),
        )
        .await;
    owner
        .deliver(
            started.nonce,
            Some(&started.binder),
            Some("code".into()),
            None,
        )
        .await
        .unwrap();
    let Arrival::Show { confirm, .. } = owner.arrive(&started.nonce, Some(&started.binder)) else {
        panic!("expected the confirm page");
    };
    assert_eq!(
        owner
            .confirm(&started.nonce, &started.binder, &confirm.text())
            .await,
        ConfirmAnswer::Stored { generation }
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
        .deliver(
            started.nonce,
            Some(&started.binder),
            Some("code".into()),
            None,
        )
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
    assert_eq!(account, "admin@a");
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
        .deliver(
            started.nonce,
            Some(&started.binder),
            Some("code".into()),
            None,
        )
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
        .deliver(
            started.nonce,
            Some(&started.binder),
            Some("injected".into()),
            None,
        )
        .await
        .unwrap();
    let Arrival::Show { account, .. } = owner.arrive(&started.nonce, Some(&started.binder)) else {
        panic!("expected the confirm page");
    };
    assert_eq!(account, "mallory@b");
    assert!(owner.cancel(&started.nonce, &started.binder));
    settle().await;
    assert!(revoked(&memory.posts().await, "refresh-m"));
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
            .deliver(
                started.nonce,
                Some(&started.binder),
                Some("stolen".into()),
                None
            )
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
    assert_eq!(
        adversary
            .deliver(started.nonce, None, Some("lured".into()), None)
            .await,
        Err(CallbackRefusal::OtherBrowser)
    );
    assert!(!memory.posts().await.iter().any(|(url, _, _)| url == TOKEN));
    assert_eq!(
        adversary
            .deliver(
                started.nonce,
                Some(&started.binder),
                Some("lured".into()),
                None
            )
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
        .deliver(
            started.nonce,
            Some(&started.binder),
            None,
            Some("access_denied".into()),
        )
        .await
        .unwrap();
    assert_eq!(
        owner
            .deliver(
                started.nonce,
                Some(&started.binder),
                Some("code".into()),
                None
            )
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
        owner
            .deliver(first.nonce, None, Some("code".into()), None)
            .await,
        Err(CallbackRefusal::NoSuchAttempt)
    );
    memory.advance_to(1_000 + ATTEMPT_TTL_MS).await;
    assert_eq!(
        owner
            .deliver(second.nonce, None, Some("code".into()), None)
            .await,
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
        floor: 0,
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
    let held = Arc::new(HeldTokens {
        inner: memory.clone(),
        hold: AtomicBool::new(true),
        entered: AtomicUsize::new(0),
    });
    let owner = owner_on(
        Arc::new(credentials.clone()),
        held.clone(),
        memory.clone(),
        "dep-a",
        1,
    );
    let callers: Vec<_> = (0..4)
        .map(|_| {
            let owner = owner.clone();
            tokio::spawn(async move { owner.bearer(&organization(), &connector().id, None).await })
        })
        .collect();
    while held.entered.load(Ordering::SeqCst) == 0 {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert_eq!(held.entered.load(Ordering::SeqCst), 1);
    assert!(callers.iter().all(|caller| !caller.is_finished()));
    held.hold.store(false, Ordering::SeqCst);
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
        owner
            .revoke(&organization(), &connector().id, "principal:admin")
            .await,
        Ok(TeamRevoke::Removed)
    );
    assert_eq!(
        owner
            .revoke(&organization(), &connector().id, "principal:admin")
            .await,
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

const ROW_KEY: [u8; 32] = [7; 32];

fn sqlite_store(path: &std::path::Path, epoch: u64, key: &[u8]) -> SqlConnectorCredentials {
    SqlConnectorCredentials::new(
        nessa_data::SqlStore::sqlite(path, SCHEMA, nessa_data::Epoch::new(epoch).unwrap()).unwrap(),
        Arc::new(KeySeal::new(key).unwrap()),
    )
}

#[tokio::test]
async fn spec_conn_007_sqlite_fence() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("connector-credentials.sqlite3");
    let key = ROW_KEY;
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

async fn shown(owner: &TeamConnectorOwner, memory: &MemoryAuthorization) -> (Started, String) {
    let started = start(owner, memory).await;
    memory
        .push_route(TOKEN, tokens("access-1", "refresh-1", "admin@a"))
        .await;
    owner
        .deliver(
            started.nonce,
            Some(&started.binder),
            Some("code".into()),
            None,
        )
        .await
        .unwrap();
    let Arrival::Show { confirm, .. } = owner.arrive(&started.nonce, Some(&started.binder)) else {
        panic!("expected the confirm page");
    };
    (started, confirm.text())
}

#[tokio::test]
async fn spec_conn_007_confirm_after_remove() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let (started, confirm) = shown(&owner, &memory).await;
    assert_eq!(
        owner
            .revoke(&organization(), &connector().id, "principal:admin")
            .await,
        Ok(TeamRevoke::Absent)
    );
    assert_eq!(
        owner
            .confirm(&started.nonce, &started.binder, &confirm)
            .await,
        ConfirmAnswer::NoSuchAttempt
    );
    settle().await;
    assert!(revoked(&memory.posts().await, "refresh-1"));
    assert!(credentials
        .load(&organization(), &connector().id)
        .await
        .unwrap()
        .1
        .is_none());
}

#[tokio::test]
async fn spec_conn_007_authorize_after_remove() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let ticket = owner.ticket();
    owner
        .remove(&organization(), &connector().id, "principal:admin")
        .await
        .unwrap();
    push_discovery(&memory).await;
    assert_eq!(
        owner
            .authorize(
                &organization(),
                &connector(),
                "request-1",
                ticket,
                "principal:admin"
            )
            .await,
        Err(TeamAuthorizeRefusal::Removed)
    );
    assert_eq!(
        owner.status(&organization(), &connector()).await,
        TeamConnectorStatus::NeedsConsent
    );
}

#[tokio::test]
async fn spec_conn_001_probe_keeps_sign_in() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    ready_row(&owner, &memory).await;
    for status in [503, 429, 403, 404] {
        memory.push_route(RESOURCE, answer(status, "")).await;
        let ticket = owner.ticket();
        assert_eq!(
            owner
                .authorize(
                    &organization(),
                    &connector(),
                    "request-1",
                    ticket,
                    "principal:admin"
                )
                .await,
            Err(TeamAuthorizeRefusal::DiscoveryFailed)
        );
    }
    memory.push_route(RESOURCE, answer(200, "")).await;
    let ticket = owner.ticket();
    assert_eq!(
        owner
            .authorize(
                &organization(),
                &connector(),
                "request-1",
                ticket,
                "principal:admin"
            )
            .await,
        Ok(TeamAuthorize::Ready { generation: 1 })
    );
    assert_eq!(
        owner.status(&organization(), &connector()).await,
        TeamConnectorStatus::Ready { generation: 1 }
    );
    assert!(!revoked(&memory.posts().await, "refresh-1"));
}

#[tokio::test]
async fn spec_conn_006_generation_after_reconsent() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    ready_row(&owner, &memory).await;
    owner
        .revoke(&organization(), &connector().id, "principal:admin")
        .await
        .unwrap();
    ready_row_at(&owner, &memory, 2).await;
    let token = owner
        .bearer(&organization(), &connector().id, Some(1))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(token.generation, 2);
    ready_row_at(&owner, &memory, 3).await;
    settle().await;
    assert!(revoked(&memory.posts().await, "refresh-2"));
}

#[tokio::test]
async fn spec_conn_006_dropped_caller() {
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
    let held = Arc::new(HeldTokens {
        inner: memory.clone(),
        hold: AtomicBool::new(true),
        entered: AtomicUsize::new(0),
    });
    let owner = owner_on(
        Arc::new(credentials.clone()),
        held.clone(),
        memory.clone(),
        "dep-a",
        1,
    );
    let caller = {
        let owner = owner.clone();
        tokio::spawn(async move { owner.bearer(&organization(), &connector().id, None).await })
    };
    while held.entered.load(Ordering::SeqCst) == 0 {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    caller.abort();
    held.hold.store(false, Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(20)).await;
    let row = credentials
        .load(&organization(), &connector().id)
        .await
        .unwrap()
        .1
        .unwrap();
    assert_eq!(row.state, CredentialState::Ready);
    assert!(row.claim.is_none());
    assert_eq!(row.generation(), Some(2));
}

#[tokio::test]
async fn spec_conn_006_server_error_ends_claim() {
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
    memory.push_route(TOKEN, answer(503, "")).await;
    let owner = owner(&memory, &credentials);
    assert_eq!(
        owner.bearer(&organization(), &connector().id, None).await,
        Err(AdmissionRefusal::Unauthorized)
    );
    let row = credentials
        .load(&organization(), &connector().id)
        .await
        .unwrap()
        .1
        .unwrap();
    assert_eq!(row.state, CredentialState::NeedsConsent);
    assert!(row.claim.is_none());
    assert_eq!(
        owner.bearer(&organization(), &connector().id, None).await,
        Err(AdmissionRefusal::Unauthorized)
    );
    assert_eq!(refresh_posts(&memory.posts().await).len(), 1);
}

#[tokio::test]
async fn spec_conn_006_rejected_not_handed_back() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    ready_row(&owner, &memory).await;
    assert_eq!(
        owner
            .bearer(&organization(), &connector().id, Some(1))
            .await,
        Err(AdmissionRefusal::Unreachable)
    );
}

#[tokio::test]
async fn spec_conn_006_stuck_needs_consent() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let mut row = seeded(1, 500);
    if let Some(material) = row.material.as_mut() {
        material.refresh_token = None;
    }
    credentials
        .apply(
            &organization(),
            &connector().id,
            SecretRevision::ABSENT,
            Some(row),
        )
        .await
        .unwrap();
    let owner = owner(&memory, &credentials);
    assert_eq!(
        owner.status(&organization(), &connector()).await,
        TeamConnectorStatus::NeedsConsent
    );
}

#[tokio::test]
async fn spec_conn_003_unbound_delivery() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    push_discovery(&memory).await;
    let ticket = owner.ticket();
    let TeamAuthorize::PendingConsent { attempt_id, .. } = owner
        .authorize(
            &organization(),
            &connector(),
            "request-1",
            ticket,
            "principal:admin",
        )
        .await
        .unwrap()
    else {
        panic!("expected consent");
    };
    let nonce = AttemptNonce::parse(&attempt_id).unwrap();
    memory
        .push_route(TOKEN, tokens("access-v", "refresh-v", "victim@a"))
        .await;
    assert_eq!(
        owner.deliver(nonce, None, Some("lured".into()), None).await,
        Err(CallbackRefusal::NoSuchAttempt)
    );
    assert!(!memory.posts().await.iter().any(|(url, _, _)| url == TOKEN));
    assert_eq!(owner.arrive(&nonce, None), Arrival::NoSuchAttempt);
}

#[tokio::test]
async fn spec_conn_002_audited() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let audit = MemoryTeamAudit::new();
    let owner = audited_on(
        Arc::new(credentials.clone()),
        memory.clone(),
        memory.clone(),
        "dep-a",
        1,
        audit.clone(),
    );
    ready_row(&owner, &memory).await;
    owner
        .revoke(&organization(), &connector().id, "principal:admin")
        .await
        .unwrap();
    assert!(audit
        .records()
        .iter()
        .all(|record| record.initiator == "principal:admin"));
    let seen: Vec<(&str, bool, &str)> = audit
        .records()
        .iter()
        .map(|record| (record.action, record.intent, record.outcome))
        .collect();
    assert_eq!(
        seen,
        vec![
            ("consent", true, "asked"),
            ("consent", false, "stored"),
            ("revoke", true, "asked"),
            ("revoke", false, "removed"),
        ]
    );
    ready_row_at(&owner, &memory, 2).await;
    audit.fail(true);
    assert_eq!(
        owner
            .revoke(&organization(), &connector().id, "principal:admin")
            .await,
        Err(crate::application::RecordFailure::Unavailable)
    );
    assert_eq!(
        owner.status(&organization(), &connector()).await,
        TeamConnectorStatus::Ready { generation: 2 }
    );
    let (started, confirm) = shown(&owner, &memory).await;
    assert_eq!(
        owner
            .confirm(&started.nonce, &started.binder, &confirm)
            .await,
        ConfirmAnswer::StoreUnavailable
    );
    assert_eq!(
        owner.status(&organization(), &connector()).await,
        TeamConnectorStatus::Ready { generation: 2 }
    );
}

#[test]
fn spec_conn_004_attempts_per_organization() {
    use crate::domain::{
        AttemptKey, AttemptPlan, ConsentAttempts, Secret32, StartRefused,
        MAX_ATTEMPTS_PER_ORGANIZATION,
    };
    let plan = || AttemptPlan {
        connector_name: "Docs".into(),
        started_by: "principal:admin".into(),
        request: "request-1".into(),
        consent_url: "https://as.example/authorize".into(),
        verifier: "v".into(),
        redirect_uri: "http://127.0.0.1:7777/oauth/callback".into(),
        grant: seeded(1, 500).grant.unwrap(),
    };
    let key = |organization: &str, index: usize| AttemptKey {
        organization: organization.into(),
        connector: format!("cn_{index}"),
    };
    let mut attempts = ConsentAttempts::new();
    let mut seed = 0u8;
    let mut begin = |attempts: &mut ConsentAttempts, key: AttemptKey| {
        seed = seed.wrapping_add(1);
        let ticket = attempts.ticket();
        attempts.start(
            key,
            plan(),
            AttemptNonce::new([seed; 16]),
            Secret32::new([seed; 32]),
            ticket,
            1_000,
        )
    };
    for index in 0..MAX_ATTEMPTS_PER_ORGANIZATION {
        assert!(begin(&mut attempts, key("org-a", index)).is_ok());
    }
    assert_eq!(
        begin(&mut attempts, key("org-a", 999)),
        Err(StartRefused::Full)
    );
    assert!(begin(&mut attempts, key("org-b", 0)).is_ok());
    let removed = key("org-b", 1);
    let ticket = attempts.ticket();
    attempts.forget(&removed, 1_000, true);
    assert_eq!(
        attempts.start(
            removed,
            plan(),
            AttemptNonce::new([200; 16]),
            Secret32::new([200; 32]),
            ticket,
            1_000,
        ),
        Err(StartRefused::Retired)
    );
}

#[tokio::test]
async fn spec_conn_002_confirm_needs_both_secrets() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let (started, confirm) = shown(&owner, &memory).await;
    let stranger = crate::domain::Secret32::new([9; 32]).text();
    assert_eq!(
        owner.confirm(&started.nonce, &stranger, &confirm).await,
        ConfirmAnswer::NoSuchAttempt
    );
    assert_eq!(
        owner
            .confirm(&started.nonce, &started.binder, &stranger)
            .await,
        ConfirmAnswer::NoSuchAttempt
    );
    assert!(credentials
        .load(&organization(), &connector().id)
        .await
        .unwrap()
        .1
        .is_none());
    assert_eq!(
        owner
            .confirm(&started.nonce, &started.binder, &confirm)
            .await,
        ConfirmAnswer::Stored { generation: 1 }
    );
}

#[tokio::test]
async fn spec_conn_005_verifier_matches_challenge() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let (started, _) = shown(&owner, &memory).await;
    let posts = memory.posts().await;
    let exchange = &posts.iter().find(|(url, _, _)| url == TOKEN).unwrap().2;
    let verifier = url::form_urlencoded::parse(exchange.as_bytes())
        .find(|(key, _)| key == "code_verifier")
        .map(|(_, value)| value.into_owned())
        .unwrap();
    assert_eq!(
        query_param(&started.consent_url, "code_challenge").unwrap(),
        crate::application::s256(&verifier)
    );
}

#[tokio::test]
async fn spec_conn_002_unverified_email_not_shown() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let started = start(&owner, &memory).await;
    let claims = URL_SAFE_NO_PAD.encode(r#"{"email":"admin@a","sub":"mallory-7"}"#);
    memory
        .push_route(
            TOKEN,
            answer(
                200,
                &format!(
                    r#"{{"access_token":"a","refresh_token":"r","id_token":"e30.{claims}.sig"}}"#
                ),
            ),
        )
        .await;
    owner
        .deliver(
            started.nonce,
            Some(&started.binder),
            Some("code".into()),
            None,
        )
        .await
        .unwrap();
    let Arrival::Show {
        account, issuer, ..
    } = owner.arrive(&started.nonce, Some(&started.binder))
    else {
        panic!("expected the confirm page");
    };
    assert_eq!(account, "mallory-7");
    assert_eq!(issuer, "https://as.example");
}

#[tokio::test]
async fn spec_conn_006_ready_wins_over_pending() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    ready_row(&owner, &memory).await;
    let _ = start(&owner, &memory).await;
    assert_eq!(
        owner.status(&organization(), &connector()).await,
        TeamConnectorStatus::Ready { generation: 1 }
    );
}

#[tokio::test]
async fn spec_conn_006_unrefreshable_needs_consent() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let mut row = seeded(1, 500);
    row.expires_at_ms = None;
    if let Some(material) = row.material.as_mut() {
        material.refresh_token = None;
    }
    credentials
        .apply(
            &organization(),
            &connector().id,
            SecretRevision::ABSENT,
            Some(row),
        )
        .await
        .unwrap();
    let owner = owner(&memory, &credentials);
    assert_eq!(
        owner
            .bearer(&organization(), &connector().id, Some(1))
            .await,
        Err(AdmissionRefusal::Unauthorized)
    );
    assert_eq!(
        owner.status(&organization(), &connector()).await,
        TeamConnectorStatus::NeedsConsent
    );
}

#[tokio::test]
async fn spec_conn_001_not_required_clears_dead_sign_in() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let mut row = seeded(1, 500);
    row.state = CredentialState::NeedsConsent;
    credentials
        .apply(
            &organization(),
            &connector().id,
            SecretRevision::ABSENT,
            Some(row),
        )
        .await
        .unwrap();
    let owner = owner(&memory, &credentials);
    memory.push_route(RESOURCE, answer(200, "")).await;
    let ticket = owner.ticket();
    assert_eq!(
        owner
            .authorize(
                &organization(),
                &connector(),
                "request-1",
                ticket,
                "principal:admin"
            )
            .await,
        Ok(TeamAuthorize::NotRequired)
    );
    assert_eq!(
        owner.status(&organization(), &connector()).await,
        TeamConnectorStatus::NotRequired
    );
    assert!(revoked(&memory.posts().await, "refresh-1"));
}

#[tokio::test]
async fn spec_conn_007_plain_revoke_keeps_authorize() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let ticket = owner.ticket();
    owner
        .revoke(&organization(), &connector().id, "principal:admin")
        .await
        .unwrap();
    push_discovery(&memory).await;
    assert!(matches!(
        owner
            .authorize(
                &organization(),
                &connector(),
                "request-1",
                ticket,
                "principal:admin"
            )
            .await,
        Ok(TeamAuthorize::PendingConsent { .. })
    ));
}

#[tokio::test]
async fn spec_conn_004_retried_authorize_keeps_attempt() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    push_discovery(&memory).await;
    let ask = || async {
        owner
            .authorize(
                &organization(),
                &connector(),
                "request-7",
                owner.ticket(),
                "principal:admin",
            )
            .await
            .unwrap()
    };
    let (
        TeamAuthorize::PendingConsent {
            attempt_id: first,
            start_url: one,
            ..
        },
        TeamAuthorize::PendingConsent {
            attempt_id: again,
            start_url: two,
            ..
        },
    ) = (ask().await, ask().await)
    else {
        panic!("expected consent twice");
    };
    assert_eq!(first, again);
    assert_eq!(one, two);
}

#[tokio::test]
async fn spec_conn_002_unnamed_account_refused() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let started = start(&owner, &memory).await;
    memory
        .push_route(
            TOKEN,
            answer(
                200,
                r#"{"access_token":"a-x","refresh_token":"r-x","expires_in":60}"#,
            ),
        )
        .await;
    owner
        .deliver(
            started.nonce,
            Some(&started.binder),
            Some("code".into()),
            None,
        )
        .await
        .unwrap();
    assert_eq!(
        owner.arrive(&started.nonce, Some(&started.binder)),
        Arrival::Unnamed
    );
    settle().await;
    assert!(revoked(&memory.posts().await, "r-x"));
    assert!(credentials
        .load(&organization(), &connector().id)
        .await
        .unwrap()
        .1
        .is_none());
}

#[tokio::test]
async fn spec_conn_005_openid_asked_when_offered() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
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
            answer(200, r#"{"issuer":"https://as.example","authorization_endpoint":"https://as.example/authorize","token_endpoint":"https://as.example/token","registration_endpoint":"https://as.example/register","code_challenge_methods_supported":["S256"],"scopes_supported":["mcp","openid"]}"#),
        )
        .await;
    memory
        .push_route(
            "https://as.example/register",
            answer(201, r#"{"client_id":"client"}"#),
        )
        .await;
    let TeamAuthorize::PendingConsent { start_url, .. } = owner
        .authorize(
            &organization(),
            &connector(),
            "request-1",
            owner.ticket(),
            "principal:admin",
        )
        .await
        .unwrap()
    else {
        panic!("expected consent");
    };
    let token = start_url.rsplit('/').next().unwrap();
    let (_, consent_url, _) = owner.open_start(token).unwrap();
    assert_eq!(
        query_param(&consent_url, "scope").as_deref(),
        Some("mcp openid")
    );
}

#[tokio::test]
async fn spec_conn_007_unreadable_row_needs_consent() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("connector-credentials.sqlite3");
    let first = sqlite_store(&path, 1, &[1; 32]);
    first
        .apply(
            &organization(),
            &connector().id,
            SecretRevision::ABSENT,
            Some(seeded(3, 500)),
        )
        .await
        .unwrap();
    drop(first);
    let second = Arc::new(sqlite_store(&path, 1, &[2; 32]));
    let memory = Arc::new(MemoryAuthorization::new());
    let owner = owner_on(second.clone(), memory.clone(), memory.clone(), "dep-a", 1);
    assert_eq!(
        owner.status(&organization(), &connector()).await,
        TeamConnectorStatus::NeedsConsent
    );
    ready_row_at(&owner, &memory, 2).await;
}

#[tokio::test]
async fn spec_conn_007_empty_revoke_keeps_an_unreadable_row() {
    use crate::application::team_credentials::RequestMemo;
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("connector-credentials.sqlite3");
    let first = sqlite_store(&path, 1, &[1; 32]);
    first
        .apply(
            &organization(),
            &connector().id,
            SecretRevision::ABSENT,
            Some(seeded(3, 500)),
        )
        .await
        .unwrap();
    drop(first);
    let second = Arc::new(sqlite_store(&path, 1, &[2; 32]));
    let memory = Arc::new(MemoryAuthorization::new());
    let owner = owner_on(second.clone(), memory.clone(), memory.clone(), "dep-a", 1);
    assert_eq!(
        owner
            .revoke_once(&organization(), &connector().id, "principal:admin", "r1")
            .await,
        Ok(TeamRevoke::Absent)
    );
    assert_eq!(
        second
            .remember(
                &organization(),
                &connector().id,
                SecretRevision::new(1),
                RequestMemo {
                    key: "other".into(),
                    applied: false
                },
                1_000
            )
            .await
            .unwrap(),
        SecretApplied::Applied(SecretRevision::new(1)),
        "a memo leaves the row's revision alone"
    );
    assert_eq!(second.requested("other").await.unwrap(), Some(false));
    assert_eq!(
        owner
            .revoke_once(&organization(), &connector().id, "principal:admin", "r1")
            .await,
        Ok(TeamRevoke::Absent),
        "the repeat gets the first answer from the SQL store"
    );
    drop(owner);
    drop(second);
    let reopened = sqlite_store(&path, 1, &[1; 32]);
    assert_eq!(
        reopened
            .load(&organization(), &connector().id)
            .await
            .unwrap()
            .1
            .and_then(|row| row.generation()),
        Some(3),
        "the sealed sign-in is still there under its own key"
    );
}

struct Presence(bool);

#[async_trait]
impl ConnectorPresence for Presence {
    async fn present(
        &self,
        _organization: &OrganizationId,
        _connector: &ConnectorId,
    ) -> Result<bool, crate::application::RecordFailure> {
        Ok(self.0)
    }
}

async fn queued_tokens(credentials: &MemoryConnectorCredentials) -> Vec<(String, u64)> {
    credentials
        .queued()
        .await
        .into_iter()
        .map(|(queued, due)| (queued.revocation.unwrap().token, due))
        .collect()
}

#[tokio::test]
async fn spec_conn_007_revocation_retried_until_answered() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    ready_row(&owner, &memory).await;
    memory
        .push_route("https://as.example/revoke", answer(503, ""))
        .await;
    memory
        .push_route("https://as.example/revoke", answer(503, ""))
        .await;
    assert_eq!(
        owner
            .revoke(&organization(), &connector().id, "principal:admin")
            .await,
        Ok(TeamRevoke::Removed)
    );
    settle().await;
    let waiting = credentials.queued().await;
    assert_eq!(waiting.len(), 2, "both tokens stay queued after a 503");
    assert!(waiting
        .iter()
        .all(|(queued, due)| queued.tries == 1 && *due > 1_000));
    memory.advance_to(1_000 + 3_600_000).await;
    memory
        .push_route("https://as.example/revoke", answer(200, ""))
        .await;
    memory
        .push_route("https://as.example/revoke", answer(200, ""))
        .await;
    assert_eq!(
        owner.sweep(Arc::new(Presence(true))).await,
        Swept {
            removed: 0,
            revoked: 2
        }
    );
    assert!(credentials.queued().await.is_empty());
}

#[tokio::test]
async fn spec_conn_007_revocation_abandoned_after_its_tries() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let audit = MemoryTeamAudit::new();
    let owner = audited_on(
        Arc::new(credentials.clone()),
        memory.clone(),
        memory.clone(),
        "dep-a",
        1,
        audit.clone(),
    );
    ready_row(&owner, &memory).await;
    owner
        .revoke(&organization(), &connector().id, "principal:admin")
        .await
        .unwrap();
    let mut now = 1_000;
    for _ in 0..MAX_REVOKE_TRIES + 1 {
        now += 3_600_000;
        memory.advance_to(now).await;
        owner.sweep(Arc::new(Presence(true))).await;
    }
    assert!(credentials.queued().await.is_empty());
    assert!(audit
        .records()
        .iter()
        .any(|record| record.action == "provider_revoke" && record.outcome == "abandoned"));
}

#[tokio::test]
async fn spec_conn_007_exchanged_tokens_parked_until_confirm() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let (started, confirm) = shown(&owner, &memory).await;
    let parked = queued_tokens(&credentials).await;
    assert_eq!(
        parked.len(),
        2,
        "the exchanged pair is parked before it is shown"
    );
    assert!(parked.iter().all(|(_, due)| *due == 1_000 + ATTEMPT_TTL_MS));
    assert_eq!(
        owner.sweep(Arc::new(Presence(true))).await,
        Swept::default()
    );
    assert_eq!(
        owner
            .confirm(&started.nonce, &started.binder, &confirm)
            .await,
        ConfirmAnswer::Stored { generation: 1 }
    );
    assert!(
        credentials.queued().await.is_empty(),
        "confirm releases the parked pair in the same write"
    );
}

#[tokio::test]
async fn spec_conn_007_parked_tokens_survive_a_restart() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let first = owner(&memory, &credentials);
    let _shown = shown(&first, &memory).await;
    drop(first);
    let restarted = owner(&memory, &credentials);
    memory.advance_to(1_000 + ATTEMPT_TTL_MS).await;
    memory
        .push_route("https://as.example/revoke", answer(200, ""))
        .await;
    memory
        .push_route("https://as.example/revoke", answer(200, ""))
        .await;
    assert_eq!(restarted.sweep(Arc::new(Presence(true))).await.revoked, 2);
    let posts = memory.posts().await;
    assert!(revoked(&posts, "refresh-1"));
    assert!(revoked(&posts, "access-1"));
}

#[tokio::test]
async fn spec_conn_007_confirm_after_parked_tokens_came_due() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let (started, confirm) = shown(&owner, &memory).await;
    let claimed = credentials
        .take(1_000 + ATTEMPT_TTL_MS, 8, 60_000)
        .await
        .unwrap();
    assert_eq!(
        claimed.len(),
        2,
        "the sweep claims the parked pair once it is due"
    );
    assert_eq!(
        owner
            .confirm(&started.nonce, &started.binder, &confirm)
            .await,
        ConfirmAnswer::NoSuchAttempt
    );
    assert!(credentials
        .load(&organization(), &connector().id)
        .await
        .unwrap()
        .1
        .is_none());
}

#[tokio::test]
async fn spec_conn_007_sweep_removes_rows_of_removed_connectors() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    ready_row(&owner, &memory).await;
    assert_eq!(owner.sweep(Arc::new(Presence(true))).await.removed, 0);
    assert!(owner
        .bearer(&organization(), &connector().id, None)
        .await
        .unwrap()
        .is_some());
    memory
        .push_route("https://as.example/revoke", answer(200, ""))
        .await;
    memory
        .push_route("https://as.example/revoke", answer(200, ""))
        .await;
    assert_eq!(
        owner.sweep(Arc::new(Presence(false))).await,
        Swept {
            removed: 1,
            revoked: 2
        }
    );
    assert!(credentials
        .load(&organization(), &connector().id)
        .await
        .unwrap()
        .1
        .is_none());
    assert!(revoked(&memory.posts().await, "refresh-1"));
}

#[tokio::test]
async fn spec_conn_004_retried_authorize_after_continue_keeps_attempt() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    push_discovery(&memory).await;
    let (organization, connector) = (organization(), connector());
    let ask = || {
        owner.authorize(
            &organization,
            &connector,
            "retried",
            owner.ticket(),
            "principal:admin",
        )
    };
    let Ok(TeamAuthorize::PendingConsent {
        attempt_id,
        start_url,
        ..
    }) = ask().await
    else {
        panic!("expected consent");
    };
    let (nonce, _, binder) = owner
        .open_start(start_url.rsplit('/').next().unwrap())
        .unwrap();
    let Ok(TeamAuthorize::PendingConsent {
        attempt_id: again, ..
    }) = ask().await
    else {
        panic!("expected the same attempt");
    };
    assert_eq!(again, attempt_id);
    memory
        .push_route(TOKEN, tokens("access-1", "refresh-1", "admin@a"))
        .await;
    assert!(owner
        .deliver(nonce, Some(&binder.text()), Some("code".into()), None)
        .await
        .is_ok());
}

#[tokio::test]
async fn spec_conn_006_expiry_as_text() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let started = start(&owner, &memory).await;
    memory
        .push_route(
            TOKEN,
            answer(
                200,
                &format!(
                    r#"{{"access_token":"a","refresh_token":"r","expires_in":"60","id_token":"{}"}}"#,
                    id_token("admin@a")
                ),
            ),
        )
        .await;
    owner
        .deliver(
            started.nonce,
            Some(&started.binder),
            Some("code".into()),
            None,
        )
        .await
        .unwrap();
    let Arrival::Show { confirm, .. } = owner.arrive(&started.nonce, Some(&started.binder)) else {
        panic!("expected the confirm page");
    };
    owner
        .confirm(&started.nonce, &started.binder, &confirm.text())
        .await;
    let row = credentials
        .load(&organization(), &connector().id)
        .await
        .unwrap()
        .1
        .unwrap();
    assert_eq!(row.expires_at_ms, Some(1_000 + 60_000));
}

#[tokio::test]
async fn spec_conn_007_sqlite_queue() {
    use crate::application::team_credentials::{Outbox, Revocation, TokenHint};
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = sqlite_store(&private.join("connector-credentials.sqlite3"), 1, &ROW_KEY);
    let (org, id) = (organization(), connector().id);
    let token = |id: &str, token: &str| Revocation {
        id: id.into(),
        endpoint: Some("https://as.example/revoke".into()),
        client_id: "client".into(),
        issuer: "https://as.example".into(),
        token: token.into(),
        hint: TokenHint::Refresh,
    };
    store
        .park(&org, &id, vec![token("rv_parked", "parked")], 5_000)
        .await
        .unwrap();
    assert!(store.take(4_999, 8, 1_000).await.unwrap().is_empty());
    let applied = store
        .apply_with(
            &org,
            &id,
            SecretRevision::ABSENT,
            Some(ConnectorRow::not_required(None)),
            Outbox {
                revoke: vec![token("rv_old", "old")],
                release: vec!["rv_parked".into()],
                now_ms: 4_000,
                request: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(applied, SecretApplied::Applied(SecretRevision::new(1)));
    let taken = store.take(4_000, 8, 1_000).await.unwrap();
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].revocation, Some(token("rv_old", "old")));
    assert!(
        store.take(4_999, 8, 1_000).await.unwrap().is_empty(),
        "a taken entry is claimed until its claim runs out"
    );
    store.settle("rv_old", 0, Some(9_000)).await.unwrap();
    assert!(store.take(8_999, 8, 1_000).await.unwrap().is_empty());
    assert_eq!(store.take(9_000, 8, 1_000).await.unwrap()[0].tries, 1);
    store.settle("rv_old", 0, None).await.unwrap();
    store
        .park(&org, &id, vec![token("rv_late", "late")], 20_000)
        .await
        .unwrap();
    assert_eq!(store.take(20_000, 8, 1_000).await.unwrap().len(), 1);
    assert_eq!(
        store
            .apply_with(
                &org,
                &id,
                SecretRevision::new(1),
                None,
                Outbox {
                    revoke: vec![token("rv_never", "never")],
                    release: vec!["rv_late".into()],
                    now_ms: 5_000,
                    request: None,
                },
            )
            .await
            .unwrap(),
        SecretApplied::Released,
        "a claimed entry is not released, whatever the caller's clock says"
    );
    assert!(
        store
            .take(30_000, 8, 1_000)
            .await
            .unwrap()
            .iter()
            .all(|queued| queued.id != "rv_never"),
        "a refused release writes nothing"
    );
    store
        .park(&org, &id, vec![token("rv_late", "late")], 40_000)
        .await
        .unwrap();
    store.settle("rv_late", 0, None).await.unwrap();
    let again = store.take(40_000, 8, 1_000).await.unwrap();
    assert_eq!(
        again
            .iter()
            .map(|queued| (queued.id.as_str(), queued.version))
            .collect::<Vec<_>>(),
        vec![("rv_late", 1)],
        "an entry queued again after it was taken outlives the settle of the old take"
    );
    store
        .park(&org, &id, vec![token("rv_late", "late")], 40_500)
        .await
        .unwrap();
    assert!(
        store.take(40_600, 8, 1_000).await.unwrap().is_empty(),
        "parking a token whose revocation is in flight keeps its claim"
    );
    assert_eq!(
        store
            .apply_with(
                &org,
                &id,
                SecretRevision::new(1),
                None,
                Outbox {
                    revoke: Vec::new(),
                    release: vec!["rv_late".into()],
                    now_ms: 40_600,
                    request: None,
                },
            )
            .await
            .unwrap(),
        SecretApplied::Released,
        "a token being revoked is not released to a new sign-in"
    );
    store.settle("rv_late", 2, None).await.unwrap();
    assert_eq!(store.rows().await.unwrap(), vec![(org, id)]);
}

#[tokio::test]
async fn spec_conn_003_callback_needs_the_bound_browser() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let started = start(&owner, &memory).await;
    let other = crate::domain::Secret32::new([9; 32]).text();
    assert_eq!(
        owner
            .deliver(started.nonce, Some(&other), Some("lured".into()), None)
            .await,
        Err(CallbackRefusal::OtherBrowser)
    );
    assert!(!memory.posts().await.iter().any(|(url, _, _)| url == TOKEN));
    assert_eq!(
        owner.arrive(&started.nonce, Some(&started.binder)),
        Arrival::NoSuchAttempt
    );
}

#[tokio::test]
async fn spec_conn_007_sweep_keeps_a_held_token() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let audit = MemoryTeamAudit::new();
    let owner = audited_on(
        Arc::new(credentials.clone()),
        memory.clone(),
        memory.clone(),
        "dep-a",
        1,
        audit.clone(),
    );
    ready_row(&owner, &memory).await;
    let held = crate::application::team_credentials::Revocation {
        id: "rv_held".into(),
        endpoint: Some("https://as.example/revoke".into()),
        client_id: "client".into(),
        issuer: "https://as.example".into(),
        token: "refresh-1".into(),
        hint: crate::application::team_credentials::TokenHint::Refresh,
    };
    credentials
        .park(&organization(), &connector().id, vec![held], 1_000)
        .await
        .unwrap();
    assert_eq!(owner.sweep(Arc::new(Presence(true))).await.revoked, 1);
    assert!(!revoked(&memory.posts().await, "refresh-1"));
    assert!(credentials.queued().await.is_empty());
    assert!(audit
        .records()
        .iter()
        .any(|record| record.action == "provider_revoke" && record.outcome == "still_held"));
}

#[tokio::test]
async fn spec_conn_007_rotation_revokes_nothing_of_its_grant() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    ready_row(&owner, &memory).await;
    memory.advance_to(1_000 + 61_000).await;
    memory
        .push_route(TOKEN, tokens("access-2", "refresh-2", "admin@a"))
        .await;
    let admitted = owner
        .bearer(&organization(), &connector().id, None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(admitted.access_token, "access-2");
    settle().await;
    let posts = memory.posts().await;
    assert!(
        !revoked(&posts, "access-1") && !revoked(&posts, "refresh-1"),
        "revoking a replaced token can end the whole grant at some providers"
    );
    assert!(credentials.queued().await.is_empty());
}

#[tokio::test]
async fn spec_conn_002_foreign_browser_at_a_shown_page_ends_it() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let audit = MemoryTeamAudit::new();
    let owner = audited_on(
        Arc::new(credentials.clone()),
        memory.clone(),
        memory.clone(),
        "dep-a",
        1,
        audit.clone(),
    );
    let (started, confirm) = shown(&owner, &memory).await;
    let other = crate::domain::Secret32::new([9; 32]).text();
    assert_eq!(owner.arrive(&started.nonce, Some(&other)), Arrival::Refused);
    assert_eq!(
        owner
            .confirm(&started.nonce, &started.binder, &confirm)
            .await,
        ConfirmAnswer::NoSuchAttempt
    );
    settle().await;
    assert!(revoked(&memory.posts().await, "refresh-1"));
    assert!(audit
        .records()
        .iter()
        .any(|record| record.action == "consent_ended"
            && record.outcome == "other_browser"
            && record.initiator == "principal:admin"));
}

#[tokio::test]
async fn spec_conn_001_method_not_allowed_is_not_a_public_server() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    ready_row(&owner, &memory).await;
    memory.push_route(RESOURCE, answer(405, "")).await;
    memory
        .push_route(
            "https://mcp.example:443/.well-known/oauth-protected-resource/mcp",
            answer(404, ""),
        )
        .await;
    memory
        .push_route(
            "https://mcp.example:443/.well-known/oauth-protected-resource",
            answer(200, r#"{"resource":"https://mcp.example/mcp","authorization_servers":["https://as.example"],"scopes_supported":["mcp"]}"#),
        )
        .await;
    push_discovery(&memory).await;
    let ticket = owner.ticket();
    let answer = owner
        .authorize(
            &organization(),
            &connector(),
            "request-405",
            ticket,
            "principal:admin",
        )
        .await;
    assert!(
        matches!(answer, Ok(TeamAuthorize::PendingConsent { .. })),
        "{answer:?}"
    );
    assert_eq!(
        owner.status(&organization(), &connector()).await,
        TeamConnectorStatus::Ready { generation: 1 }
    );
}

#[tokio::test]
async fn spec_conn_004_removed_start_registers_no_client() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let removed = owner.ticket();
    owner
        .remove(&organization(), &connector().id, "principal:admin")
        .await
        .unwrap();
    push_discovery(&memory).await;
    assert_eq!(
        owner
            .authorize(
                &organization(),
                &connector(),
                "request-removed",
                removed,
                "principal:admin",
            )
            .await,
        Err(TeamAuthorizeRefusal::Removed)
    );
    assert!(
        !memory
            .posts()
            .await
            .iter()
            .any(|(url, _, _)| url == "https://as.example/register"),
        "a refused start registers no client"
    );
}

#[tokio::test]
async fn spec_conn_006_negative_expiry_as_text() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let started = start(&owner, &memory).await;
    memory
        .push_route(
            TOKEN,
            answer(
                200,
                &format!(
                    r#"{{"access_token":"a","refresh_token":"r","expires_in":"-5","id_token":"{}"}}"#,
                    id_token("admin@a")
                ),
            ),
        )
        .await;
    owner
        .deliver(
            started.nonce,
            Some(&started.binder),
            Some("code".into()),
            None,
        )
        .await
        .unwrap();
    let Arrival::Show { confirm, .. } = owner.arrive(&started.nonce, Some(&started.binder)) else {
        panic!("expected the confirm page");
    };
    owner
        .confirm(&started.nonce, &started.binder, &confirm.text())
        .await;
    let row = credentials
        .load(&organization(), &connector().id)
        .await
        .unwrap()
        .1
        .unwrap();
    assert_eq!(row.expires_at_ms, Some(1_000));
}

#[tokio::test]
async fn spec_conn_001_public_server_answering_405_needs_no_sign_in() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    memory.push_route(RESOURCE, answer(405, "")).await;
    for metadata in [
        "https://mcp.example:443/.well-known/oauth-protected-resource/mcp",
        "https://mcp.example:443/.well-known/oauth-protected-resource",
    ] {
        memory.push_route(metadata, answer(404, "")).await;
    }
    let ticket = owner.ticket();
    assert_eq!(
        owner
            .authorize(
                &organization(),
                &connector(),
                "request-public",
                ticket,
                "principal:admin",
            )
            .await,
        Ok(TeamAuthorize::NotRequired)
    );
}

#[tokio::test]
async fn spec_conn_001_expired_sign_in_is_not_ready() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let mut row = seeded(1, 500);
    row.material.as_mut().unwrap().refresh_token = None;
    credentials
        .apply(
            &organization(),
            &connector().id,
            SecretRevision::ABSENT,
            Some(row),
        )
        .await
        .unwrap();
    let owner = owner(&memory, &credentials);
    memory.push_route(RESOURCE, answer(200, "")).await;
    let ticket = owner.ticket();
    assert_eq!(
        owner
            .authorize(
                &organization(),
                &connector(),
                "request-stuck",
                ticket,
                "principal:admin",
            )
            .await,
        Ok(TeamAuthorize::NotRequired)
    );
}

#[tokio::test]
async fn spec_conn_004_same_request_twice_is_one_attempt() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    push_discovery(&memory).await;
    push_discovery(&memory).await;
    let (org, conn) = (organization(), connector());
    let (one, two) = (owner.ticket(), owner.ticket());
    let (first, second) = tokio::join!(
        owner.authorize(&org, &conn, "request-twice", one, "principal:admin"),
        owner.authorize(&org, &conn, "request-twice", two, "principal:admin"),
    );
    let attempt = |answer: Result<TeamAuthorize, TeamAuthorizeRefusal>| match answer {
        Ok(TeamAuthorize::PendingConsent { attempt_id, .. }) => attempt_id,
        other => panic!("expected consent, got {other:?}"),
    };
    assert_eq!(attempt(first), attempt(second));
}

#[tokio::test]
async fn spec_conn_007_repeated_revoke_keeps_a_later_sign_in() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    ready_row(&owner, &memory).await;
    let (org, id) = (organization(), connector().id);
    assert_eq!(
        owner
            .revoke_once(&org, &id, "principal:admin", "revoke-1")
            .await,
        Ok(TeamRevoke::Removed)
    );
    ready_row_at(&owner, &memory, 2).await;
    assert_eq!(
        owner
            .revoke_once(&org, &id, "principal:admin", "revoke-1")
            .await,
        Ok(TeamRevoke::Removed),
        "a repeated request is answered as before"
    );
    assert_eq!(
        owner.status(&org, &connector()).await,
        TeamConnectorStatus::Ready { generation: 2 },
        "a repeated revoke does not end the sign-in made after it"
    );
    assert_eq!(
        owner
            .revoke_once(&org, &id, "principal:admin", "revoke-2")
            .await,
        Ok(TeamRevoke::Removed)
    );
    assert_eq!(
        owner.status(&org, &connector()).await,
        TeamConnectorStatus::NeedsConsent
    );
}

async fn fallback_with(access: &str, refresh: &str) -> Vec<(String, bool, String)> {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    ready_row(&owner, &memory).await;
    let started = start(&owner, &memory).await;
    memory
        .push_route(TOKEN, tokens(access, refresh, "admin@a"))
        .await;
    for _ in 0..2 {
        memory
            .push_route("https://as.example/revoke", answer(200, ""))
            .await;
    }
    credentials.fail_parking(true).await;
    owner
        .deliver(
            started.nonce,
            Some(&started.binder),
            Some("code".into()),
            None,
        )
        .await
        .unwrap();
    settle().await;
    memory.posts().await
}

#[tokio::test]
async fn spec_conn_007_fallback_keeps_the_held_refresh_token() {
    let posts = fallback_with("access-x", "refresh-1").await;
    assert!(
        !revoked(&posts, "refresh-1"),
        "the team's refresh token is not revoked"
    );
    assert!(revoked(&posts, "access-x"));
}

#[tokio::test]
async fn spec_conn_007_fallback_revokes_a_distinct_refresh_token() {
    let posts = fallback_with("access-1", "refresh-x").await;
    assert!(revoked(&posts, "refresh-x"));
    assert!(!revoked(&posts, "access-1"));
}

#[tokio::test]
async fn spec_conn_001_401_without_a_challenge_needs_sign_in() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    memory.push_route(RESOURCE, answer(401, "")).await;
    for metadata in [
        "https://mcp.example:443/.well-known/oauth-protected-resource/mcp",
        "https://mcp.example:443/.well-known/oauth-protected-resource",
    ] {
        memory.push_route(metadata, answer(404, "")).await;
    }
    let ticket = owner.ticket();
    assert_eq!(
        owner
            .authorize(
                &organization(),
                &connector(),
                "request-401",
                ticket,
                "principal:admin",
            )
            .await,
        Err(TeamAuthorizeRefusal::DiscoveryFailed)
    );
    assert!(credentials
        .load(&organization(), &connector().id)
        .await
        .unwrap()
        .1
        .is_none());
}

async fn exchange_body(body: &str) -> Arrival {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let started = start(&owner, &memory).await;
    memory.push_route(TOKEN, answer(200, body)).await;
    owner
        .deliver(
            started.nonce,
            Some(&started.binder),
            Some("code".into()),
            None,
        )
        .await
        .unwrap();
    owner.arrive(&started.nonce, Some(&started.binder))
}

#[tokio::test]
async fn spec_conn_002_token_response_needs_a_bearer_token() {
    let named = id_token("admin@a");
    assert_eq!(
        exchange_body(&format!(
            r#"{{"access_token":"","refresh_token":"r","id_token":"{named}"}}"#
        ))
        .await,
        Arrival::Failed
    );
    assert_eq!(
        exchange_body(&format!(
            r#"{{"access_token":"a","token_type":"DPoP","id_token":"{named}"}}"#
        ))
        .await,
        Arrival::Failed
    );
    assert!(matches!(
        exchange_body(&format!(
            r#"{{"access_token":"a","token_type":"Bearer","id_token":"{named}"}}"#
        ))
        .await,
        Arrival::Show { .. }
    ));
}

#[tokio::test]
async fn spec_conn_006_refresh_with_an_empty_token_keeps_the_sign_in() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    ready_row(&owner, &memory).await;
    memory.advance_to(1_000 + 61_000).await;
    memory
        .push_route(
            TOKEN,
            answer(200, r#"{"access_token":"","refresh_token":"refresh-2"}"#),
        )
        .await;
    let admitted = owner.bearer(&organization(), &connector().id, None).await;
    assert!(
        !matches!(&admitted, Ok(Some(token)) if token.access_token.is_empty()),
        "an empty token is never handed out"
    );
    let row = credentials
        .load(&organization(), &connector().id)
        .await
        .unwrap()
        .1
        .unwrap();
    assert_eq!(
        row.generation(),
        Some(1),
        "no ready generation is published"
    );
    settle().await;
    assert!(
        revoked(&memory.posts().await, "refresh-2"),
        "a refresh token in an unusable answer still reaches revocation"
    );
    assert!(!revoked(&memory.posts().await, "refresh-1"));
}

#[tokio::test]
async fn spec_conn_007_unusable_exchange_revokes_what_it_issued() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let started = start(&owner, &memory).await;
    memory
        .push_route(
            TOKEN,
            answer(
                200,
                r#"{"access_token":"access-mac","token_type":"mac","refresh_token":"refresh-mac"}"#,
            ),
        )
        .await;
    owner
        .deliver(
            started.nonce,
            Some(&started.binder),
            Some("code".into()),
            None,
        )
        .await
        .unwrap();
    settle().await;
    let posts = memory.posts().await;
    assert!(revoked(&posts, "access-mac"));
    assert!(revoked(&posts, "refresh-mac"));
    assert!(credentials
        .load(&organization(), &connector().id)
        .await
        .unwrap()
        .1
        .is_none());
}

#[tokio::test]
async fn spec_conn_007_repeated_empty_revoke_keeps_a_later_sign_in() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let owner = owner(&memory, &credentials);
    let (org, id) = (organization(), connector().id);
    assert_eq!(
        owner
            .revoke_once(&org, &id, "principal:admin", "revoke-1")
            .await,
        Ok(TeamRevoke::Absent)
    );
    ready_row(&owner, &memory).await;
    assert_eq!(
        owner
            .revoke_once(&org, &id, "principal:admin", "revoke-1")
            .await,
        Ok(TeamRevoke::Absent),
        "a repeated request is answered as before: nothing applied"
    );
    assert_eq!(
        owner.status(&org, &connector()).await,
        TeamConnectorStatus::Ready { generation: 1 },
        "the sign-in made after the first request stays"
    );
}

#[tokio::test]
async fn spec_conn_007_lost_outcome_audit_fails_the_revoke() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    let audit = MemoryTeamAudit::new();
    let owner = audited_on(
        Arc::new(credentials.clone()),
        memory.clone(),
        memory.clone(),
        "dep-a",
        1,
        audit.clone(),
    );
    ready_row(&owner, &memory).await;
    let (org, id) = (organization(), connector().id);
    for _ in 0..4 {
        memory
            .push_route("https://as.example/revoke", answer(200, ""))
            .await;
    }
    audit.fail_outcomes(true);
    assert_eq!(
        owner
            .revoke_once(&org, &id, "principal:admin", "revoke-1")
            .await,
        Err(crate::application::RecordFailure::Unavailable),
        "no success without its outcome record"
    );
    assert_eq!(
        owner.status(&org, &connector()).await,
        TeamConnectorStatus::NeedsConsent,
        "the sign-in is still retired"
    );
    settle().await;
    assert_eq!(
        credentials.queued().await.len(),
        2,
        "the sweep keeps what it could not record"
    );
    audit.fail_outcomes(false);
    assert_eq!(
        owner
            .revoke_once(&org, &id, "principal:admin", "revoke-1")
            .await,
        Ok(TeamRevoke::Removed)
    );
    let outcomes: Vec<(&str, &str)> = audit
        .records()
        .iter()
        .filter(|record| !record.intent)
        .map(|record| (record.action, record.outcome))
        .collect();
    assert!(outcomes.contains(&("revoke", "replayed")));
    assert!(revoked(&memory.posts().await, "refresh-1"));
    memory.advance_to(10_000_000).await;
    assert_eq!(owner.sweep(Arc::new(Presence(true))).await.revoked, 2);
    assert!(credentials.queued().await.is_empty());
}

#[tokio::test]
async fn spec_conn_007_sqlite_remembers_revoke_requests() {
    use crate::application::team_credentials::{Outbox, RequestMemo};
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = sqlite_store(&private.join("connector-credentials.sqlite3"), 1, &ROW_KEY);
    let (org, id) = (organization(), connector().id);
    let outbox = |request: &str| Outbox {
        revoke: Vec::new(),
        release: Vec::new(),
        now_ms: 1_000,
        request: Some(RequestMemo {
            key: request.into(),
            applied: true,
        }),
    };
    assert_eq!(store.requested("revoke-1").await.unwrap(), None);
    assert_eq!(
        store
            .apply_with(
                &org,
                &id,
                SecretRevision::ABSENT,
                Some(seeded(1, 500)),
                outbox("revoke-1")
            )
            .await
            .unwrap(),
        SecretApplied::Applied(SecretRevision::new(1))
    );
    assert_eq!(store.requested("revoke-1").await.unwrap(), Some(true));
    assert_eq!(
        store
            .apply_with(&org, &id, SecretRevision::new(1), None, outbox("revoke-1"))
            .await
            .unwrap(),
        SecretApplied::Repeated { applied: true }
    );
    assert!(
        store.load(&org, &id).await.unwrap().1.is_some(),
        "a repeated request writes nothing"
    );
}

#[tokio::test]
async fn spec_conn_008_insufficient_scope_needs_consent() {
    let memory = Arc::new(MemoryAuthorization::new());
    let credentials = MemoryConnectorCredentials::new();
    credentials
        .apply(
            &organization(),
            &connector().id,
            SecretRevision::ABSENT,
            Some(seeded(2, u64::MAX / 2)),
        )
        .await
        .unwrap();
    let owner = owner(&memory, &credentials);
    owner
        .scope_refused(&organization(), &connector().id, 1)
        .await;
    assert_eq!(
        owner.status(&organization(), &connector()).await,
        TeamConnectorStatus::Ready { generation: 2 },
        "a refusal of an older bearer leaves the newer one"
    );
    owner
        .scope_refused(&organization(), &connector().id, 2)
        .await;
    assert_eq!(
        owner.status(&organization(), &connector()).await,
        TeamConnectorStatus::NeedsConsent
    );
    assert_eq!(
        owner.bearer(&organization(), &connector().id, None).await,
        Err(AdmissionRefusal::Unauthorized)
    );
}
