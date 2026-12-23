use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use nessa_auth_core::OrganizationId;
use nessa_telemetry::Run;
use serde_json::Value;
use tokio::sync::Mutex as AsyncMutex;
use url::Url;

use super::discovery::{self, DiscoverFailure, Discovered};
use super::ports::{
    AdmissionRefusal, AdmittedToken, AuditFailure, AuthClock, Entropy, OAuthCallFailure, OAuthHttp,
    RecordFailure,
};
use super::team_connectors::{ConnectorId, ConnectorKind, TeamConnector};
use super::team_credentials::{
    ConnectorCredentials, ConnectorPresence, Outbox, QueuedRevocation, RequestMemo, Revocation,
    SecretApplied, SecretRevision, TeamAuditRecord, TeamCredentialAudit, TokenHint,
};
use crate::domain::{
    Arrival, AttemptKey, AttemptNonce, AttemptPlan, CallbackRefusal, Confirmed, ConnectorGrant,
    ConnectorRow, ConsentAttempts, CredentialState, Delivery, Dropped, ExchangePlan, Exchanged,
    RefreshOutcome, RetireTicket, Secret32, StartRefused, Starting,
};
use sha2::{Digest, Sha256};

pub const REFRESH_SKEW_MS: u64 = 10_000;
pub const MAX_ACCOUNT_BYTES: usize = 256;
const CAS_ROUNDS: usize = 4;
const FLIGHTS_KEPT: usize = 256;
const REVOKE_BATCH: usize = 64;
pub const MAX_REVOKE_TRIES: u32 = 24;
const REVOKE_RETRY_MS: u64 = 30_000;
const REVOKE_RETRY_CAP_MS: u64 = 3_600_000;
const REVOKE_CLAIM_MS: u64 = 120_000;
const UNREADABLE_EXPIRY_S: u64 = 300;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConsentSite {
    pub deployment: String,
    pub origin: Url,
}

impl ConsentSite {
    pub fn redirect_uri(&self) -> Url {
        self.at("oauth/callback")
    }

    pub fn start_url(&self, start: &Secret32) -> Url {
        self.at(&format!("oauth/start/{}", start.text()))
    }

    pub fn confirm_url(&self, nonce: &AttemptNonce) -> Url {
        let mut url = self.at("oauth/confirm");
        url.query_pairs_mut().append_pair("attempt", &nonce.text());
        url
    }

    pub fn state(&self, nonce: &AttemptNonce) -> String {
        format!("{}.{}", self.deployment, nonce.text())
    }

    fn at(&self, path: &str) -> Url {
        let mut url = self.origin.clone();
        url.set_query(None);
        url.set_fragment(None);
        url.set_path(&format!("/{path}"));
        url
    }
}

#[derive(Clone, Eq, PartialEq)]
pub enum TeamAuthorize {
    NotRequired,
    Ready {
        generation: u64,
    },
    PendingConsent {
        attempt_id: String,
        start_url: String,
        deadline_ms: u64,
    },
}

impl std::fmt::Debug for TeamAuthorize {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotRequired => formatter.write_str("NotRequired"),
            Self::Ready { generation } => formatter
                .debug_struct("Ready")
                .field("generation", generation)
                .finish(),
            Self::PendingConsent {
                attempt_id,
                deadline_ms,
                ..
            } => formatter
                .debug_struct("PendingConsent")
                .field("attempt_id", attempt_id)
                .field("deadline_ms", deadline_ms)
                .finish_non_exhaustive(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StartFailure {
    Used,
    Unavailable,
}

pub const SYSTEM: &str = "system";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TeamAuthorizeRefusal {
    DiscoveryFailed,
    RegistrationUnsupported,
    StoreUnavailable,
    Capacity,
    Removed,
}

impl TeamAuthorizeRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::DiscoveryFailed => "connector_discovery_failed",
            Self::RegistrationUnsupported => "connector_registration_unsupported",
            Self::StoreUnavailable => "connector_store_unavailable",
            Self::Capacity => "connector_capacity",
            Self::Removed => "connector_not_found",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TeamConnectorStatus {
    Ready { generation: u64 },
    NeedsConsent,
    ConsentPending,
    NotRequired,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfirmAnswer {
    Stored { generation: u64 },
    NoSuchAttempt,
    StoreUnavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TeamRevoke {
    Removed,
    Absent,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Swept {
    pub removed: usize,
    pub revoked: usize,
}

#[derive(Clone)]
struct Wire {
    credentials: Arc<dyn ConnectorCredentials>,
    http: Arc<dyn OAuthHttp>,
    clock: Arc<dyn AuthClock>,
    audit: Arc<dyn TeamCredentialAudit>,
    sweeping: Arc<AsyncMutex<()>>,
    kicked: Arc<std::sync::atomic::AtomicBool>,
}

pub struct TeamConnectorOwner {
    core: Arc<OwnerCore>,
}

struct OwnerCore {
    wire: Wire,
    entropy: Arc<dyn Entropy>,
    site: ConsentSite,
    attempts: Arc<Mutex<ConsentAttempts>>,
    flights: Mutex<HashMap<AttemptKey, Arc<AsyncMutex<()>>>>,
}

impl TeamConnectorOwner {
    pub fn new(
        credentials: Arc<dyn ConnectorCredentials>,
        http: Arc<dyn OAuthHttp>,
        clock: Arc<dyn AuthClock>,
        entropy: Arc<dyn Entropy>,
        audit: Arc<dyn TeamCredentialAudit>,
        site: ConsentSite,
    ) -> Self {
        Self {
            core: Arc::new(OwnerCore::new(
                credentials,
                http,
                clock,
                entropy,
                audit,
                site,
            )),
        }
    }

    pub fn site(&self) -> &ConsentSite {
        &self.core.site
    }

    pub fn ticket(&self) -> RetireTicket {
        self.core.ticket()
    }

    pub fn starting(&self, start: &str) -> Option<Starting> {
        self.core.starting(start)
    }

    pub fn open_start(
        &self,
        start: &str,
    ) -> Result<(AttemptNonce, String, Secret32), StartFailure> {
        self.core.open_start(start)
    }

    pub fn arrive(&self, nonce: &AttemptNonce, binder: Option<&str>) -> Arrival {
        self.core.arrive(nonce, binder)
    }

    pub fn cancel(&self, nonce: &AttemptNonce, binder: &str) -> bool {
        self.core.cancel(nonce, binder)
    }

    pub async fn status(
        &self,
        organization: &OrganizationId,
        connector: &TeamConnector,
    ) -> TeamConnectorStatus {
        self.core.status(organization, connector).await
    }

    pub async fn authorize(
        &self,
        organization: &OrganizationId,
        connector: &TeamConnector,
        request: &str,
        ticket: RetireTicket,
        initiator: &str,
    ) -> Result<TeamAuthorize, TeamAuthorizeRefusal> {
        let core = self.core.clone();
        let (organization, connector) = (organization.clone(), connector.clone());
        let (request, initiator) = (request.to_owned(), initiator.to_owned());
        nessa_telemetry::spawn(async move {
            core.authorize(&organization, &connector, &request, ticket, &initiator)
                .await
        })
        .await
        .unwrap_or(Err(TeamAuthorizeRefusal::StoreUnavailable))
    }

    pub async fn deliver(
        &self,
        nonce: AttemptNonce,
        binder: Option<&str>,
        code: Option<String>,
        error: Option<String>,
    ) -> Result<Url, CallbackRefusal> {
        let core = self.core.clone();
        let binder = binder.and_then(Secret32::parse);
        nessa_telemetry::spawn(async move { core.deliver(nonce, binder, code, error).await })
            .await
            .unwrap_or(Err(CallbackRefusal::LeaderUnreachable))
    }

    pub async fn confirm(
        &self,
        nonce: &AttemptNonce,
        binder: &str,
        confirm: &str,
    ) -> ConfirmAnswer {
        let core = self.core.clone();
        let (nonce, binder, confirm) = (*nonce, binder.to_owned(), confirm.to_owned());
        nessa_telemetry::spawn(async move { core.confirm(&nonce, &binder, &confirm).await })
            .await
            .unwrap_or(ConfirmAnswer::StoreUnavailable)
    }

    pub async fn bearer(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        rejected: Option<u64>,
    ) -> Result<Option<AdmittedToken>, AdmissionRefusal> {
        let core = self.core.clone();
        let (organization, connector) = (organization.clone(), connector.clone());
        nessa_telemetry::spawn(
            async move { core.bearer(&organization, &connector, rejected).await },
        )
        .await
        .unwrap_or(Err(AdmissionRefusal::Unreachable))
    }

    pub async fn revoke(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        initiator: &str,
    ) -> Result<TeamRevoke, RecordFailure> {
        self.retire(organization, connector, initiator, false, None)
            .await
    }

    /// The connector answered 403 `insufficient_scope` to the bearer of
    /// `generation`: while the row still holds that bearer, it needs consent
    /// again, so no turn is handed it any more. A newer bearer is left as it
    /// is: its scope was not the one refused.
    pub async fn scope_refused(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        generation: u64,
    ) {
        let core = self.core.clone();
        let (organization, connector) = (organization.clone(), connector.clone());
        let _ = nessa_telemetry::spawn(async move {
            core.scope_refused(&organization, &connector, generation)
                .await
        })
        .await;
    }

    pub async fn revoke_once(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        initiator: &str,
        request: &str,
    ) -> Result<TeamRevoke, RecordFailure> {
        let request = request_key(organization, connector, request);
        self.retire(organization, connector, initiator, false, Some(request))
            .await
    }

    pub async fn remove(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        initiator: &str,
    ) -> Result<TeamRevoke, RecordFailure> {
        self.retire(organization, connector, initiator, true, None)
            .await
    }

    pub async fn sweep(&self, presence: Arc<dyn ConnectorPresence>) -> Swept {
        let core = self.core.clone();
        nessa_telemetry::spawn(async move { core.sweep(presence).await })
            .await
            .unwrap_or_default()
    }

    async fn retire(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        initiator: &str,
        removed: bool,
        request: Option<String>,
    ) -> Result<TeamRevoke, RecordFailure> {
        let core = self.core.clone();
        let (organization, connector) = (organization.clone(), connector.clone());
        let initiator = initiator.to_owned();
        nessa_telemetry::spawn(async move {
            core.revoke(&organization, &connector, &initiator, removed, request)
                .await
        })
        .await
        .unwrap_or(Err(RecordFailure::Unavailable))
    }
}

impl OwnerCore {
    async fn scope_refused(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        generation: u64,
    ) {
        let key = key(organization, connector);
        let lock = self.flight(&key);
        let held = lock.lock().await;
        let outcome = match self.wire.load(organization, connector).await {
            Ok((revision, Some(row)))
                if row.state == CredentialState::Ready
                    && row.claim.is_none()
                    && row.generation() == Some(generation) =>
            {
                match self
                    .wire
                    .credentials
                    .apply(organization, connector, revision, Some(row.needs_consent()))
                    .await
                {
                    Ok(SecretApplied::Applied(_)) => "needs_consent",
                    Ok(
                        SecretApplied::Stale(_)
                        | SecretApplied::Released
                        | SecretApplied::Repeated { .. },
                    ) => "stale",
                    Ok(SecretApplied::Deposed) | Err(_) => "store_unavailable",
                }
            }
            Ok(_) => "stale",
            Err(_) => "store_unavailable",
        };
        self.wire
            .note_outcome(&key, SYSTEM, "insufficient_scope", generation, outcome)
            .await;
        drop(held);
        self.prune(&key, &lock);
    }

    fn new(
        credentials: Arc<dyn ConnectorCredentials>,
        http: Arc<dyn OAuthHttp>,
        clock: Arc<dyn AuthClock>,
        entropy: Arc<dyn Entropy>,
        audit: Arc<dyn TeamCredentialAudit>,
        site: ConsentSite,
    ) -> Self {
        Self {
            wire: Wire {
                credentials,
                http,
                clock,
                audit,
                sweeping: Arc::new(AsyncMutex::new(())),
                kicked: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
            entropy,
            site,
            attempts: Arc::new(Mutex::new(ConsentAttempts::new())),
            flights: Mutex::new(HashMap::new()),
        }
    }

    pub fn ticket(&self) -> RetireTicket {
        self.with_attempts(|attempts| attempts.ticket())
    }

    pub async fn authorize(
        &self,
        organization: &OrganizationId,
        connector: &TeamConnector,
        request: &str,
        ticket: RetireTicket,
        initiator: &str,
    ) -> Result<TeamAuthorize, TeamAuthorizeRefusal> {
        let ConnectorKind::RemoteMcp { url } = &connector.kind else {
            return Ok(TeamAuthorize::NotRequired);
        };
        let replayed = self.with_attempts(|attempts| {
            attempts.replay(
                &key(organization, &connector.id),
                request,
                self.wire.clock.now_ms(),
            )
        });
        if let Some((nonce, start, deadline_ms)) = replayed {
            return Ok(TeamAuthorize::PendingConsent {
                attempt_id: nonce.text(),
                start_url: self.site.start_url(&start).to_string(),
                deadline_ms,
            });
        }
        let resource = url.as_str().to_owned();
        let probed = self.wire.http.probe(&resource).await;
        let unauthorized = matches!(&probed, Ok(response) if response.status == 401);
        let challenge = match probed {
            Ok(response) if response.status == 401 => response.www_authenticate,
            Ok(response) if response.status == 405 => None,
            Ok(response) if (200..300).contains(&response.status) => {
                return self
                    .not_required(organization, &connector.id, ticket, initiator)
                    .await;
            }
            Ok(_) | Err(_) => return Err(TeamAuthorizeRefusal::DiscoveryFailed),
        };
        let discovered =
            match discovery::discover(&self.wire.http, &resource, challenge.as_deref()).await {
                Ok(discovered) => discovered,
                Err(DiscoverFailure::Unprotected) if !unauthorized => {
                    return self
                        .not_required(organization, &connector.id, ticket, initiator)
                        .await;
                }
                Err(DiscoverFailure::UnsupportedRegistration) => {
                    return Err(TeamAuthorizeRefusal::RegistrationUnsupported)
                }
                Err(_) => return Err(TeamAuthorizeRefusal::DiscoveryFailed),
            };
        if !(discovered.pkce_s256 && discovered.resource_matches && discovered.issuer_matches) {
            return Err(TeamAuthorizeRefusal::DiscoveryFailed);
        }
        let attempt_key = key(organization, &connector.id);
        self.with_attempts(|attempts| {
            attempts.admits(&attempt_key, ticket, self.wire.clock.now_ms())
        })
        .map_err(refused)?;
        let mut scopes: Vec<String> =
            match challenge.as_deref().and_then(discovery::challenge_scope) {
                Some(scope) => scope.split_whitespace().map(str::to_owned).collect(),
                None => discovered.scopes.clone(),
            };
        if discovered.openid && !scopes.iter().any(|scope| scope == "openid") {
            scopes.push("openid".to_owned());
        }
        let redirect = self.site.redirect_uri().to_string();
        let client_id = self.register(&discovered, &redirect).await?;
        let verifier = URL_SAFE_NO_PAD.encode(self.random::<32>()?);
        let nonce = AttemptNonce::new(self.random::<16>()?);
        let start = Secret32::new(self.random::<32>()?);
        let consent_url = consent_url(
            &discovered,
            &scopes,
            &client_id,
            &redirect,
            &verifier,
            &self.site.state(&nonce),
            &resource,
        )
        .ok_or(TeamAuthorizeRefusal::DiscoveryFailed)?;
        let plan = AttemptPlan {
            connector_name: connector.name.as_str().to_owned(),
            started_by: initiator.to_owned(),
            request: request.to_owned(),
            consent_url,
            verifier,
            redirect_uri: redirect,
            grant: ConnectorGrant {
                resource,
                issuer: discovered.issuer.clone(),
                token_endpoint: discovered.token_endpoint.clone(),
                revocation_endpoint: discovered.revocation_endpoint.clone(),
                client_id,
                account: None,
            },
        };
        let (nonce, start, deadline_ms) = self
            .with_attempts(|attempts| {
                let now_ms = self.wire.clock.now_ms();
                if let Some(running) = attempts.replay(&attempt_key, request, now_ms) {
                    return Ok(running);
                }
                attempts
                    .start(attempt_key.clone(), plan, nonce, start, ticket, now_ms)
                    .map(|deadline_ms| (nonce, start, deadline_ms))
            })
            .map_err(refused)?;
        Ok(TeamAuthorize::PendingConsent {
            attempt_id: nonce.text(),
            start_url: self.site.start_url(&start).to_string(),
            deadline_ms,
        })
    }

    pub fn starting(&self, start: &str) -> Option<Starting> {
        let start = Secret32::parse(start)?;
        self.with_attempts(|attempts| attempts.starting(&start, self.wire.clock.now_ms()))
    }

    pub fn open_start(
        &self,
        start: &str,
    ) -> Result<(AttemptNonce, String, Secret32), StartFailure> {
        let start = Secret32::parse(start).ok_or(StartFailure::Used)?;
        let binder = Secret32::new(self.random::<32>().map_err(|_| StartFailure::Unavailable)?);
        let (nonce, consent) = self
            .with_attempts(|attempts| attempts.open(&start, binder, self.wire.clock.now_ms()))
            .ok_or(StartFailure::Used)?;
        Ok((nonce, consent, binder))
    }

    pub async fn deliver(
        &self,
        nonce: AttemptNonce,
        binder: Option<Secret32>,
        code: Option<String>,
        error: Option<String>,
    ) -> Result<Url, CallbackRefusal> {
        let denied = error.is_some() || code.is_none();
        let delivery = self.with_attempts(|attempts| {
            attempts.deliver(&nonce, binder.as_ref(), denied, self.wire.clock.now_ms())
        })?;
        if let (Delivery::Exchange(plan), Some(code)) = (delivery, code) {
            let ExchangePlan {
                key,
                deadline_ms,
                verifier,
                redirect_uri,
                grant,
            } = *plan;
            let mut exchanged = self
                .wire
                .exchange(&key, &code, &verifier, &redirect_uri, &grant)
                .await;
            if let Exchanged::Tokens {
                access_token,
                refresh_token,
                ..
            } = &exchanged
            {
                let tokens = Dropped {
                    key: key.clone(),
                    started_by: SYSTEM.to_owned(),
                    cause: "not_stored",
                    grant: grant.clone(),
                    access_token: Some(access_token.clone()),
                    refresh_token: refresh_token.clone(),
                };
                if !self.wire.park(&tokens, deadline_ms).await {
                    self.wire.drop_tokens(tokens).await;
                    exchanged = Exchanged::Failed;
                }
            }
            self.with_attempts(|attempts| attempts.exchanged(&nonce, key, grant, exchanged));
        }
        Ok(self.site.confirm_url(&nonce))
    }

    pub fn arrive(&self, nonce: &AttemptNonce, binder: Option<&str>) -> Arrival {
        let binder = binder.and_then(Secret32::parse);
        let Ok(confirm) = self.random::<32>() else {
            return Arrival::Unavailable;
        };
        self.with_attempts(|attempts| {
            attempts.arrive(
                nonce,
                binder.as_ref(),
                Secret32::new(confirm),
                self.wire.clock.now_ms(),
            )
        })
    }

    pub async fn confirm(
        &self,
        nonce: &AttemptNonce,
        binder: &str,
        confirm: &str,
    ) -> ConfirmAnswer {
        let (Some(binder), Some(confirm)) = (Secret32::parse(binder), Secret32::parse(confirm))
        else {
            return ConfirmAnswer::NoSuchAttempt;
        };
        let Some(key) = self.with_attempts(|attempts| attempts.key_of(nonce)) else {
            return ConfirmAnswer::NoSuchAttempt;
        };
        let (Some(organization), Some(connector)) = (
            OrganizationId::new(key.organization.clone()).ok(),
            ConnectorId::new(key.connector.clone()),
        ) else {
            return ConfirmAnswer::NoSuchAttempt;
        };
        let lock = self.flight(&key);
        let held = lock.lock().await;
        let Some(confirmed) = self.with_attempts(|attempts| {
            attempts.confirm(nonce, &binder, &confirm, self.wire.clock.now_ms())
        }) else {
            return ConfirmAnswer::NoSuchAttempt;
        };
        let (answer, discarded) = self
            .store_consent(&organization, &connector, &key, confirmed)
            .await;
        drop(held);
        if let Some(tokens) = discarded {
            self.wire.drop_tokens(tokens).await;
        }
        answer
    }

    async fn store_consent(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        key: &AttemptKey,
        confirmed: Confirmed,
    ) -> (ConfirmAnswer, Option<Dropped>) {
        let initiator = confirmed.started_by.as_str();
        let ours = Dropped {
            key: key.clone(),
            started_by: initiator.to_owned(),
            cause: "not_stored",
            grant: confirmed.grant.clone(),
            access_token: Some(confirmed.access_token.clone()),
            refresh_token: confirmed.refresh_token.clone(),
        };
        let release: Vec<String> = revocations(&ours)
            .into_iter()
            .map(|revocation| revocation.id)
            .collect();
        if self
            .wire
            .audit(key, initiator, "consent", true, 0, "asked")
            .await
            .is_err()
        {
            return (ConfirmAnswer::StoreUnavailable, Some(ours));
        }
        for _ in 0..CAS_ROUNDS {
            let Ok((expected, previous)) =
                self.wire.credentials.load(organization, connector).await
            else {
                break;
            };
            let row = ConnectorRow::consented(
                previous.as_ref(),
                confirmed.grant.clone(),
                confirmed.access_token.clone(),
                confirmed.refresh_token.clone(),
                confirmed.expires_at_ms,
            );
            let generation = row.generation().unwrap_or(1);
            let outbox = Outbox {
                revoke: previous
                    .as_ref()
                    .and_then(|previous| row_tokens(key, previous))
                    .map(|tokens| revocations(&tokens))
                    .unwrap_or_default(),
                release: release.clone(),
                now_ms: self.wire.clock.now_ms(),
                request: None,
            };
            let applied = self
                .wire
                .credentials
                .apply_with(organization, connector, expected, Some(row.clone()), outbox)
                .await;
            let stored = match applied {
                Ok(SecretApplied::Applied(_)) => true,
                Ok(SecretApplied::Stale(_)) => continue,
                Ok(SecretApplied::Released) => {
                    self.wire
                        .note_outcome(key, initiator, "consent", 0, "expired")
                        .await;
                    return (
                        ConfirmAnswer::NoSuchAttempt,
                        Some(Dropped {
                            cause: "expired",
                            ..ours
                        }),
                    );
                }
                Ok(SecretApplied::Deposed | SecretApplied::Repeated { .. }) => false,
                Err(_) => {
                    if self
                        .wire
                        .landed(organization, connector, &row)
                        .await
                        .is_none()
                    {
                        self.wire
                            .note_outcome(key, initiator, "consent", 0, "unknown")
                            .await;
                        return (ConfirmAnswer::StoreUnavailable, None);
                    }
                    true
                }
            };
            if !stored {
                break;
            }
            let audited = self
                .wire
                .audit_outcome(key, initiator, "consent", generation, "stored")
                .await;
            self.wire.kick();
            if audited.is_err() {
                return (ConfirmAnswer::StoreUnavailable, None);
            }
            return (ConfirmAnswer::Stored { generation }, None);
        }
        self.wire
            .note_outcome(key, initiator, "consent", 0, "store_unavailable")
            .await;
        (ConfirmAnswer::StoreUnavailable, Some(ours))
    }

    pub fn cancel(&self, nonce: &AttemptNonce, binder: &str) -> bool {
        Secret32::parse(binder)
            .is_some_and(|binder| self.with_attempts(|attempts| attempts.cancel(nonce, &binder)))
    }

    pub async fn status(
        &self,
        organization: &OrganizationId,
        connector: &TeamConnector,
    ) -> TeamConnectorStatus {
        if !matches!(connector.kind, ConnectorKind::RemoteMcp { .. }) {
            return TeamConnectorStatus::NotRequired;
        }
        let key = key(organization, &connector.id);
        let now = self.wire.clock.now_ms();
        let pending = self.with_attempts(|attempts| attempts.pending(&key, now));
        let status = match self
            .wire
            .credentials
            .load(organization, &connector.id)
            .await
        {
            Err(RecordFailure::Unavailable) => return TeamConnectorStatus::Unavailable,
            Ok((_, None)) => TeamConnectorStatus::NeedsConsent,
            Ok((_, Some(row))) => row_status(&row, now),
        };
        match status {
            TeamConnectorStatus::Ready { .. } | TeamConnectorStatus::NotRequired => status,
            _ if pending => TeamConnectorStatus::ConsentPending,
            _ => status,
        }
    }

    pub async fn bearer(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        rejected: Option<u64>,
    ) -> Result<Option<AdmittedToken>, AdmissionRefusal> {
        let (_, loaded) = self.wire.load(organization, connector).await?;
        if let Some(answer) = self.wire.settled(loaded.as_ref(), rejected) {
            return answer;
        }
        let lock = self.flight(&key(organization, connector));
        let _held = lock.lock().await;
        self.wire
            .bearer_held(organization, connector, rejected)
            .await
    }

    pub async fn revoke(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        initiator: &str,
        removed: bool,
        request: Option<String>,
    ) -> Result<TeamRevoke, RecordFailure> {
        let key = key(organization, connector);
        let lock = self.flight(&key);
        let held = lock.lock().await;
        if let Some(request) = &request {
            if let Some(applied) = self.wire.credentials.requested(request).await? {
                let answer = self.wire.replayed(&key, initiator, applied).await;
                drop(held);
                self.prune(&key, &lock);
                return answer;
            }
        }
        self.with_attempts(|attempts| attempts.forget(&key, self.wire.clock.now_ms(), removed));
        let answer = self
            .wire
            .retire(organization, connector, &key, initiator, removed, request)
            .await;
        drop(held);
        self.prune(&key, &lock);
        answer
    }

    pub async fn sweep(&self, presence: Arc<dyn ConnectorPresence>) -> Swept {
        let mut removed = 0;
        if let Ok(rows) = self.wire.credentials.rows().await {
            for (organization, connector) in rows {
                if !matches!(presence.present(&organization, &connector).await, Ok(false)) {
                    continue;
                }
                if let Ok(TeamRevoke::Removed) = self
                    .revoke(&organization, &connector, SYSTEM, true, None)
                    .await
                {
                    removed += 1;
                }
            }
        }
        Swept {
            removed,
            revoked: self.wire.sweep_due().await,
        }
    }

    async fn not_required(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        ticket: RetireTicket,
        initiator: &str,
    ) -> Result<TeamAuthorize, TeamAuthorizeRefusal> {
        Ok(
            match self
                .store_not_required(organization, connector, ticket, initiator)
                .await?
            {
                Some(generation) => TeamAuthorize::Ready { generation },
                None => TeamAuthorize::NotRequired,
            },
        )
    }

    async fn store_not_required(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        ticket: RetireTicket,
        initiator: &str,
    ) -> Result<Option<u64>, TeamAuthorizeRefusal> {
        let key = key(organization, connector);
        let lock = self.flight(&key);
        let _held = lock.lock().await;
        if self.with_attempts(|attempts| attempts.retired(&key, ticket)) {
            return Err(TeamAuthorizeRefusal::Removed);
        }
        if self
            .wire
            .audit(&key, initiator, "authorize", true, 0, "asked")
            .await
            .is_err()
        {
            return Err(TeamAuthorizeRefusal::StoreUnavailable);
        }
        for _ in 0..CAS_ROUNDS {
            let Ok((expected, previous)) =
                self.wire.credentials.load(organization, connector).await
            else {
                return Err(TeamAuthorizeRefusal::StoreUnavailable);
            };
            if let Some(generation) = previous
                .as_ref()
                .filter(|row| {
                    row.state == CredentialState::Ready
                        && row.holds_material()
                        && !row.stuck(self.wire.clock.now_ms())
                })
                .and_then(ConnectorRow::generation)
            {
                return self
                    .wire
                    .audit_outcome(&key, initiator, "authorize", generation, "already_ready")
                    .await
                    .map(|()| Some(generation))
                    .map_err(|_| TeamAuthorizeRefusal::StoreUnavailable);
            }
            let row = ConnectorRow::not_required(previous.as_ref());
            let outbox = Outbox {
                revoke: previous
                    .as_ref()
                    .and_then(|previous| row_tokens(&key, previous))
                    .map(|tokens| revocations(&tokens))
                    .unwrap_or_default(),
                release: Vec::new(),
                now_ms: self.wire.clock.now_ms(),
                request: None,
            };
            let stored = match self
                .wire
                .credentials
                .apply_with(organization, connector, expected, Some(row.clone()), outbox)
                .await
            {
                Ok(SecretApplied::Applied(_)) => true,
                Ok(SecretApplied::Stale(_)) => continue,
                Ok(
                    SecretApplied::Released
                    | SecretApplied::Deposed
                    | SecretApplied::Repeated { .. },
                ) => false,
                Err(_) => self
                    .wire
                    .landed(organization, connector, &row)
                    .await
                    .is_some(),
            };
            if !stored {
                return Err(TeamAuthorizeRefusal::StoreUnavailable);
            }
            let audited = self
                .wire
                .audit_outcome(&key, initiator, "authorize", 0, "not_required")
                .await;
            self.wire.kick();
            if audited.is_err() {
                return Err(TeamAuthorizeRefusal::StoreUnavailable);
            }
            return Ok(None);
        }
        Err(TeamAuthorizeRefusal::StoreUnavailable)
    }

    async fn register(
        &self,
        discovered: &Discovered,
        redirect: &str,
    ) -> Result<String, TeamAuthorizeRefusal> {
        let Some(endpoint) = &discovered.registration_endpoint else {
            return Err(TeamAuthorizeRefusal::RegistrationUnsupported);
        };
        if !discovery::https_url(endpoint) {
            return Err(TeamAuthorizeRefusal::DiscoveryFailed);
        }
        let body = serde_json::json!({
            "redirect_uris": [redirect],
            "grant_types": ["authorization_code", "refresh_token"],
            "response_types": ["code"],
            "token_endpoint_auth_method": "none",
            "client_name": "Nessa",
        })
        .to_string();
        match self.wire.http.post_json(endpoint, &body).await {
            Ok(response) if response.status == 201 || response.status == 200 => {
                serde_json::from_str::<Value>(&response.body)
                    .ok()
                    .and_then(|value| value.get("client_id")?.as_str().map(str::to_owned))
                    .ok_or(TeamAuthorizeRefusal::DiscoveryFailed)
            }
            Ok(_) => Err(TeamAuthorizeRefusal::RegistrationUnsupported),
            Err(_) => Err(TeamAuthorizeRefusal::DiscoveryFailed),
        }
    }

    fn flight(&self, key: &AttemptKey) -> Arc<AsyncMutex<()>> {
        let mut flights = self
            .flights
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if flights.len() >= FLIGHTS_KEPT {
            flights.retain(|_, lock| Arc::strong_count(lock) > 1);
        }
        flights.entry(key.clone()).or_default().clone()
    }

    fn prune(&self, key: &AttemptKey, lock: &Arc<AsyncMutex<()>>) {
        let mut flights = self
            .flights
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if Arc::strong_count(lock) <= 2 {
            flights.remove(key);
        }
    }

    fn with_attempts<T>(&self, work: impl FnOnce(&mut ConsentAttempts) -> T) -> T {
        on_attempts(&self.attempts, &self.wire, work)
    }

    fn random<const N: usize>(&self) -> Result<[u8; N], TeamAuthorizeRefusal> {
        self.entropy
            .bytes(N)
            .ok()
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or(TeamAuthorizeRefusal::StoreUnavailable)
    }
}

impl Wire {
    async fn exchange(
        &self,
        key: &AttemptKey,
        code: &str,
        verifier: &str,
        redirect: &str,
        grant: &ConnectorGrant,
    ) -> Exchanged {
        if !discovery::https_url(&grant.token_endpoint) {
            return Exchanged::Failed;
        }
        let body = discovery::form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect),
            ("client_id", &grant.client_id),
            ("code_verifier", verifier),
            ("resource", &grant.resource),
        ]);
        match self.http.post_form(&grant.token_endpoint, &body).await {
            Ok(response) if response.status == 200 => {
                match self.admitted(key, grant, &response.body).await {
                    Some(Issued {
                        access_token,
                        refresh_token,
                        expires_at_ms,
                        account,
                    }) => Exchanged::Tokens {
                        access_token,
                        refresh_token,
                        expires_at_ms,
                        account,
                    },
                    None => Exchanged::Failed,
                }
            }
            _ => Exchanged::Failed,
        }
    }

    async fn bearer_held(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        rejected: Option<u64>,
    ) -> Result<Option<AdmittedToken>, AdmissionRefusal> {
        let key = key(organization, connector);
        let (revision, Some(row)) = self.load(organization, connector).await? else {
            return Err(AdmissionRefusal::Unauthorized);
        };
        if row.claim.is_some() {
            if let Some(orphaned) = row.orphaned_claim() {
                let outcome = match self
                    .credentials
                    .apply(organization, connector, revision, Some(orphaned))
                    .await
                {
                    Ok(SecretApplied::Applied(_)) => "needs_consent",
                    Ok(
                        SecretApplied::Stale(_)
                        | SecretApplied::Released
                        | SecretApplied::Repeated { .. },
                    ) => "stale",
                    Ok(SecretApplied::Deposed) | Err(_) => "store_unavailable",
                };
                self.note_outcome(&key, SYSTEM, "takeover", row.issued(), outcome)
                    .await;
            }
            return Err(AdmissionRefusal::Unauthorized);
        }
        if let Some(answer) = self.settled(Some(&row), rejected) {
            return answer;
        }
        self.refresh(organization, connector, revision, row, rejected)
            .await
    }

    fn settled(
        &self,
        loaded: Option<&ConnectorRow>,
        rejected: Option<u64>,
    ) -> Option<Result<Option<AdmittedToken>, AdmissionRefusal>> {
        let Some(row) = loaded else {
            return Some(Err(AdmissionRefusal::Unauthorized));
        };
        match row.state {
            CredentialState::NotRequired => return Some(Ok(None)),
            CredentialState::NeedsConsent => return Some(Err(AdmissionRefusal::Unauthorized)),
            CredentialState::Ready => {}
        }
        let material = row.material.as_ref()?;
        let skew = if material.refresh_token.is_some() {
            REFRESH_SKEW_MS
        } else {
            0
        };
        (!rejects(rejected, material.generation) && row.usable(self.clock.now_ms(), skew)).then(
            || {
                Ok(Some(AdmittedToken {
                    access_token: material.access_token.clone(),
                    generation: material.generation,
                }))
            },
        )
    }

    async fn refresh(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        revision: SecretRevision,
        row: ConnectorRow,
        rejected: Option<u64>,
    ) -> Result<Option<AdmittedToken>, AdmissionRefusal> {
        let key = key(organization, connector);
        let refreshable = (
            row.claim(self.credentials.epoch()),
            row.grant
                .clone()
                .filter(|grant| discovery::https_url(&grant.token_endpoint)),
            row.material
                .as_ref()
                .and_then(|material| material.refresh_token.clone()),
        );
        let (Some(claimed), Some(grant), Some(refresh_token)) = refreshable else {
            if row.state == CredentialState::Ready {
                let outcome = match self
                    .credentials
                    .apply(organization, connector, revision, Some(row.needs_consent()))
                    .await
                {
                    Ok(SecretApplied::Applied(_)) => "needs_consent",
                    Ok(
                        SecretApplied::Stale(_)
                        | SecretApplied::Released
                        | SecretApplied::Repeated { .. },
                    ) => "stale",
                    Ok(SecretApplied::Deposed) | Err(_) => "store_unavailable",
                };
                self.note_outcome(&key, SYSTEM, "unrefreshable", row.issued(), outcome)
                    .await;
            }
            return Err(AdmissionRefusal::Unauthorized);
        };
        let Some(claim) = claimed.claim else {
            return Err(AdmissionRefusal::Unauthorized);
        };
        if self
            .audit(&key, SYSTEM, "refresh", true, row.issued(), "asked")
            .await
            .is_err()
        {
            return Err(AdmissionRefusal::Unreachable);
        }
        let claimed_at = match self
            .credentials
            .apply(organization, connector, revision, Some(claimed.clone()))
            .await
        {
            Ok(SecretApplied::Applied(revision)) => revision,
            Err(_) => match self.landed(organization, connector, &claimed).await {
                Some(revision) => revision,
                None => return Err(AdmissionRefusal::Unreachable),
            },
            Ok(_) => return Err(AdmissionRefusal::Unreachable),
        };
        let outcome = self.post_refresh(&key, &grant, &refresh_token).await;
        let named = refresh_name(&outcome);
        let rotated = match &outcome {
            RefreshOutcome::Rotated {
                access_token,
                refresh_token,
                ..
            } => Some(Dropped {
                key: key.clone(),
                started_by: SYSTEM.to_owned(),
                cause: "not_stored",
                grant: grant.clone(),
                access_token: Some(access_token.clone()),
                refresh_token: refresh_token.clone(),
            }),
            _ => None,
        };
        let Some(published) = claimed.publish(claim, outcome) else {
            return Err(AdmissionRefusal::Unauthorized);
        };
        let mut stored = false;
        for _ in 0..CAS_ROUNDS {
            match self
                .credentials
                .apply(organization, connector, claimed_at, Some(published.clone()))
                .await
            {
                Ok(SecretApplied::Applied(_)) => stored = true,
                Ok(_) => {}
                Err(_) => {
                    stored = self
                        .landed(organization, connector, &published)
                        .await
                        .is_some();
                    if !stored {
                        continue;
                    }
                }
            }
            break;
        }
        if !stored {
            self.note_outcome(&key, SYSTEM, "refresh", published.issued(), "not_stored")
                .await;
            if let Some(tokens) = rotated {
                self.drop_tokens(tokens).await;
            }
            return Err(AdmissionRefusal::Unauthorized);
        }
        if self
            .audit_outcome(&key, SYSTEM, "refresh", published.issued(), named)
            .await
            .is_err()
        {
            return Err(AdmissionRefusal::Unreachable);
        }
        match (&published.state, &published.material) {
            (CredentialState::Ready, Some(material))
                if published.usable(self.clock.now_ms(), 0)
                    && !rejects(rejected, material.generation) =>
            {
                Ok(Some(AdmittedToken {
                    access_token: material.access_token.clone(),
                    generation: material.generation,
                }))
            }
            (CredentialState::Ready, _) => Err(AdmissionRefusal::Unreachable),
            _ => Err(AdmissionRefusal::Unauthorized),
        }
    }

    async fn post_refresh(
        &self,
        key: &AttemptKey,
        grant: &ConnectorGrant,
        refresh_token: &str,
    ) -> RefreshOutcome {
        if !discovery::https_url(&grant.token_endpoint) {
            return RefreshOutcome::NotSent;
        }
        let body = discovery::form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id", &grant.client_id),
            ("resource", &grant.resource),
        ]);
        match self.http.post_form(&grant.token_endpoint, &body).await {
            Err(OAuthCallFailure::NotSent) => RefreshOutcome::NotSent,
            Err(OAuthCallFailure::Lost) => RefreshOutcome::Lost,
            Ok(response) if response.status == 200 => {
                match self.admitted(key, grant, &response.body).await {
                    Some(issued) => RefreshOutcome::Rotated {
                        access_token: issued.access_token,
                        refresh_token: issued.refresh_token,
                        expires_at_ms: issued.expires_at_ms,
                    },
                    None => RefreshOutcome::Lost,
                }
            }
            Ok(response) if response.status == 400 || response.status == 401 => {
                RefreshOutcome::Refused
            }
            Ok(_) => RefreshOutcome::Lost,
        }
    }

    async fn retire(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        key: &AttemptKey,
        initiator: &str,
        removed: bool,
        request: Option<String>,
    ) -> Result<TeamRevoke, RecordFailure> {
        let mut audited = false;
        for _ in 0..CAS_ROUNDS {
            let (revision, found) = self.credentials.load(organization, connector).await?;
            let retirable = found.as_ref().filter(|row| {
                removed || row.holds_material() || row.state == CredentialState::NotRequired
            });
            let Some(row) = retirable.cloned() else {
                let Some(request) = &request else {
                    return Ok(TeamRevoke::Absent);
                };
                let memo = RequestMemo {
                    key: request.clone(),
                    applied: false,
                };
                match self
                    .credentials
                    .remember(organization, connector, revision, memo, self.clock.now_ms())
                    .await?
                {
                    SecretApplied::Applied(_) => return Ok(TeamRevoke::Absent),
                    SecretApplied::Stale(_) => continue,
                    SecretApplied::Repeated { applied } => {
                        return self.replayed(key, initiator, applied).await
                    }
                    SecretApplied::Released | SecretApplied::Deposed => {
                        return Err(RecordFailure::Unavailable)
                    }
                }
            };
            if !audited {
                self.audit(key, initiator, "revoke", true, row.issued(), "asked")
                    .await
                    .map_err(|_| RecordFailure::Unavailable)?;
                audited = true;
            }
            let outbox = Outbox {
                revoke: row_tokens(key, &row)
                    .map(|tokens| revocations(&tokens))
                    .unwrap_or_default(),
                release: Vec::new(),
                now_ms: self.clock.now_ms(),
                request: request
                    .clone()
                    .map(|key| RequestMemo { key, applied: true }),
            };
            let next = (!removed).then(|| row.retired());
            let applied = self
                .credentials
                .apply_with(organization, connector, revision, next.clone(), outbox)
                .await;
            let applied = match (applied, &next) {
                (Ok(applied), _) => applied,
                (Err(failure), None) => {
                    match self.credentials.load(organization, connector).await {
                        Ok((_, None)) => SecretApplied::Applied(revision),
                        _ => return Err(failure),
                    }
                }
                (Err(failure), Some(retired)) => self
                    .landed(organization, connector, retired)
                    .await
                    .map(SecretApplied::Applied)
                    .ok_or(failure)?,
            };
            match applied {
                SecretApplied::Applied(_) => {
                    let audited = self
                        .audit_outcome(key, initiator, "revoke", row.issued(), "removed")
                        .await;
                    self.kick();
                    return audited
                        .map(|()| TeamRevoke::Removed)
                        .map_err(|_| RecordFailure::Unavailable);
                }
                SecretApplied::Stale(_) => continue,
                SecretApplied::Repeated { applied } => {
                    return self.replayed(key, initiator, applied).await
                }
                SecretApplied::Released | SecretApplied::Deposed => {
                    return Err(RecordFailure::Unavailable)
                }
            }
        }
        Err(RecordFailure::Unavailable)
    }

    async fn replayed(
        &self,
        key: &AttemptKey,
        initiator: &str,
        applied: bool,
    ) -> Result<TeamRevoke, RecordFailure> {
        if !applied {
            return Ok(TeamRevoke::Absent);
        }
        self.audit_outcome(key, initiator, "revoke", 0, "replayed")
            .await
            .map(|()| TeamRevoke::Removed)
            .map_err(|_| RecordFailure::Unavailable)
    }

    async fn landed(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        row: &ConnectorRow,
    ) -> Option<SecretRevision> {
        match self.credentials.load(organization, connector).await {
            Ok((revision, Some(found))) if &found == row => Some(revision),
            _ => None,
        }
    }

    async fn park(&self, tokens: &Dropped, due_ms: u64) -> bool {
        let Some((organization, connector)) = ids(&tokens.key) else {
            return false;
        };
        self.credentials
            .park(&organization, &connector, revocations(tokens), due_ms)
            .await
            .is_ok()
    }

    async fn drop_tokens(&self, tokens: Dropped) {
        self.note_outcome(
            &tokens.key,
            &tokens.started_by,
            "consent_ended",
            0,
            tokens.cause,
        )
        .await;
        if self.park(&tokens, self.clock.now_ms()).await {
            self.kick();
            return;
        }
        let Some((organization, connector)) = ids(&tokens.key) else {
            return;
        };
        let row = match self.credentials.load(&organization, &connector).await {
            Ok((_, row)) => row,
            Err(_) => {
                tracing::warn!(issuer = %tokens.grant.issuer, "a dropped connector token could not be queued or checked; it is left to expire");
                return;
            }
        };
        tracing::warn!(issuer = %tokens.grant.issuer, "a dropped connector token could not be queued; revoking it once");
        for revocation in revocations(&tokens) {
            if row
                .as_ref()
                .is_some_and(|row| holds(row, &revocation.token))
            {
                continue;
            }
            self.post_revocation(&revocation).await;
        }
    }

    fn kick(&self) {
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        if self.kicked.swap(true, Ordering::AcqRel) {
            return;
        }
        let wire = self.clone();
        let kicked = Kicked(self.kicked.clone());
        runtime.spawn(Run::of_work("tool_sign_in").carry(async move {
            let _sweeping = wire.sweeping.lock().await;
            drop(kicked);
            wire.sweep_held().await;
        }));
    }

    async fn sweep_due(&self) -> usize {
        let _sweeping = self.sweeping.lock().await;
        self.sweep_held().await
    }

    async fn sweep_held(&self) -> usize {
        let mut revoked = 0;
        loop {
            let Ok(taken) = self
                .credentials
                .take(self.clock.now_ms(), REVOKE_BATCH, REVOKE_CLAIM_MS)
                .await
            else {
                return revoked;
            };
            let full = taken.len() == REVOKE_BATCH;
            for queued in taken {
                let Some(next) = self.revoke_queued(&queued).await else {
                    continue;
                };
                if self
                    .credentials
                    .settle(&queued.id, queued.version, next)
                    .await
                    .is_err()
                {
                    return revoked;
                }
                revoked += usize::from(next.is_none());
            }
            if !full {
                return revoked;
            }
        }
    }

    async fn revoke_queued(&self, queued: &QueuedRevocation) -> Option<Option<u64>> {
        let key = AttemptKey {
            organization: queued.organization.clone(),
            connector: queued.connector.clone(),
        };
        let retry = || {
            Some(Some(
                self.clock
                    .now_ms()
                    .saturating_add(retry_after_ms(queued.tries)),
            ))
        };
        let Some(revocation) = &queued.revocation else {
            return self.settled_with(&key, 0, "unreadable", retry).await;
        };
        let Some((organization, connector)) = ids(&key) else {
            return self.settled_with(&key, 0, "unreadable", retry).await;
        };
        match self.credentials.load(&organization, &connector).await {
            Ok((_, Some(row))) if holds(&row, &revocation.token) => {
                return self
                    .settled_with(&key, row.issued(), "still_held", retry)
                    .await;
            }
            Ok(_) => {}
            Err(_) => return None,
        }
        let outcome = match self.post_revocation(revocation).await {
            Revoked::Done => "revoked",
            Revoked::Unrevocable => "unrevocable",
            Revoked::Failed if queued.tries.saturating_add(1) >= MAX_REVOKE_TRIES => "abandoned",
            Revoked::Failed => return retry(),
        };
        self.settled_with(&key, 0, outcome, retry).await
    }

    async fn settled_with(
        &self,
        key: &AttemptKey,
        generation: u64,
        outcome: &'static str,
        retry: impl Fn() -> Option<Option<u64>>,
    ) -> Option<Option<u64>> {
        match self
            .audit_outcome(key, SYSTEM, "provider_revoke", generation, outcome)
            .await
        {
            Ok(()) => Some(None),
            Err(_) => retry(),
        }
    }

    async fn post_revocation(&self, revocation: &Revocation) -> Revoked {
        let Some(endpoint) = revocation
            .endpoint
            .as_deref()
            .filter(|endpoint| discovery::https_url(endpoint))
        else {
            return Revoked::Unrevocable;
        };
        let body = discovery::form(&[
            ("token", &revocation.token),
            ("token_type_hint", revocation.hint.as_str()),
            ("client_id", &revocation.client_id),
        ]);
        match self.http.post_form(endpoint, &body).await {
            Ok(response) if (200..300).contains(&response.status) => Revoked::Done,
            Ok(response) if response.status == 400 && unsupported_type(&response.body) => {
                Revoked::Unrevocable
            }
            Ok(_) | Err(_) => Revoked::Failed,
        }
    }

    async fn admitted(
        &self,
        key: &AttemptKey,
        grant: &ConnectorGrant,
        body: &str,
    ) -> Option<Issued> {
        let Ok(value) = serde_json::from_str::<Value>(body) else {
            return None;
        };
        let token = |name: &str| {
            value
                .get(name)
                .and_then(Value::as_str)
                .filter(|token| !token.is_empty())
                .map(str::to_owned)
        };
        let (access_token, refresh_token) = (token("access_token"), token("refresh_token"));
        let bearer = match value.get("token_type") {
            None | Some(Value::Null) => true,
            Some(kind) => kind
                .as_str()
                .is_some_and(|kind| kind.eq_ignore_ascii_case("bearer")),
        };
        let usable = access_token.clone().filter(|_| bearer);
        let Some(access_token) = usable else {
            if access_token.is_some() || refresh_token.is_some() {
                self.drop_tokens(Dropped {
                    key: key.clone(),
                    started_by: SYSTEM.to_owned(),
                    cause: "unusable",
                    grant: grant.clone(),
                    access_token,
                    refresh_token,
                })
                .await;
            }
            return None;
        };
        let expires_at_ms = value
            .get("expires_in")
            .filter(|seconds| !seconds.is_null())
            .map(|seconds| seconds_of(seconds).unwrap_or(UNREADABLE_EXPIRY_S))
            .map(|seconds| {
                self.clock
                    .now_ms()
                    .saturating_add(seconds.saturating_mul(1000))
            });
        let account = value
            .get("id_token")
            .and_then(Value::as_str)
            .and_then(account_of);
        Some(Issued {
            access_token,
            refresh_token,
            expires_at_ms,
            account,
        })
    }

    async fn load(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
    ) -> Result<(SecretRevision, Option<ConnectorRow>), AdmissionRefusal> {
        self.credentials
            .load(organization, connector)
            .await
            .map_err(|_| AdmissionRefusal::Unreachable)
    }

    async fn audit(
        &self,
        key: &AttemptKey,
        initiator: &str,
        action: &'static str,
        intent: bool,
        generation: u64,
        outcome: &'static str,
    ) -> Result<(), AuditFailure> {
        self.audit
            .record_team(&TeamAuditRecord {
                organization: key.organization.clone(),
                connector: key.connector.clone(),
                initiator: initiator.to_owned(),
                action,
                intent,
                generation,
                outcome,
            })
            .await
    }

    async fn audit_outcome(
        &self,
        key: &AttemptKey,
        initiator: &str,
        action: &'static str,
        generation: u64,
        outcome: &'static str,
    ) -> Result<(), AuditFailure> {
        self.audit(key, initiator, action, false, generation, outcome)
            .await
    }

    async fn note_outcome(
        &self,
        key: &AttemptKey,
        initiator: &str,
        action: &'static str,
        generation: u64,
        outcome: &'static str,
    ) {
        if let Err(failure) = self
            .audit(key, initiator, action, false, generation, outcome)
            .await
        {
            tracing::warn!(
                ?failure,
                action,
                outcome,
                "a team credential outcome was not audited"
            );
        }
    }
}

fn on_attempts<T>(
    attempts: &Mutex<ConsentAttempts>,
    wire: &Wire,
    work: impl FnOnce(&mut ConsentAttempts) -> T,
) -> T {
    let (answer, dropped) = {
        let mut attempts = attempts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let answer = work(&mut attempts);
        (answer, attempts.take_dropped())
    };
    if !dropped.is_empty() {
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            let wire = wire.clone();
            let run = Run::current().unwrap_or_else(|| Run::of_work("tool_sign_in"));
            runtime.spawn(run.carry(async move {
                for tokens in dropped {
                    wire.drop_tokens(tokens).await;
                }
            }));
        }
    }
    answer
}

struct Issued {
    access_token: String,
    refresh_token: Option<String>,
    expires_at_ms: Option<u64>,
    account: Option<String>,
}

enum Revoked {
    Done,
    Unrevocable,
    Failed,
}

fn retry_after_ms(tries: u32) -> u64 {
    REVOKE_RETRY_MS
        .saturating_mul(1u64 << tries.min(16))
        .min(REVOKE_RETRY_CAP_MS)
}

fn unsupported_type(body: &str) -> bool {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|value| value.get("error")?.as_str().map(str::to_owned))
        .is_some_and(|error| error == "unsupported_token_type")
}

fn seconds_of(value: &Value) -> Option<u64> {
    let seconds = match value {
        Value::Number(number) => {
            return number.as_u64().or_else(|| {
                number
                    .as_f64()
                    .filter(|seconds| seconds.is_finite())
                    .map(whole)
            });
        }
        Value::String(text) => text.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    seconds.is_finite().then(|| whole(seconds))
}

fn whole(seconds: f64) -> u64 {
    if seconds <= 0.0 {
        0
    } else {
        seconds as u64
    }
}

fn revocations(tokens: &Dropped) -> Vec<Revocation> {
    let mut queued = Vec::with_capacity(2);
    if let Some(refresh) = &tokens.refresh_token {
        queued.push(revocation(tokens, refresh, TokenHint::Refresh));
    }
    if let Some(access) = &tokens.access_token {
        queued.push(revocation(tokens, access, TokenHint::Access));
    }
    queued
}

fn revocation(tokens: &Dropped, token: &str, hint: TokenHint) -> Revocation {
    let mut digest = Sha256::new();
    for part in [
        tokens.key.organization.as_str(),
        tokens.key.connector.as_str(),
        hint.as_str(),
        token,
    ] {
        digest.update(part.as_bytes());
        digest.update([0u8]);
    }
    let id = digest.finalize()[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    Revocation {
        id: format!("rv_{id}"),
        endpoint: tokens.grant.revocation_endpoint.clone(),
        client_id: tokens.grant.client_id.clone(),
        issuer: tokens.grant.issuer.clone(),
        token: token.to_owned(),
        hint,
    }
}

struct Kicked(Arc<std::sync::atomic::AtomicBool>);

impl Drop for Kicked {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

fn request_key(organization: &OrganizationId, connector: &ConnectorId, request: &str) -> String {
    let mut digest = Sha256::new();
    for part in [organization.as_str(), connector.as_str(), "revoke", request] {
        digest.update(part.as_bytes());
        digest.update([0u8]);
    }
    digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn refused(refused: StartRefused) -> TeamAuthorizeRefusal {
    match refused {
        StartRefused::Full => TeamAuthorizeRefusal::Capacity,
        StartRefused::Retired => TeamAuthorizeRefusal::Removed,
    }
}

fn holds(row: &ConnectorRow, token: &str) -> bool {
    row.material.as_ref().is_some_and(|material| {
        material.access_token == token || material.refresh_token.as_deref() == Some(token)
    })
}

fn ids(key: &AttemptKey) -> Option<(OrganizationId, ConnectorId)> {
    Some((
        OrganizationId::new(key.organization.clone()).ok()?,
        ConnectorId::new(key.connector.clone())?,
    ))
}

fn row_status(row: &ConnectorRow, now_ms: u64) -> TeamConnectorStatus {
    if row.stuck(now_ms) {
        return TeamConnectorStatus::NeedsConsent;
    }
    match (row.state, row.generation()) {
        (CredentialState::NotRequired, _) => TeamConnectorStatus::NotRequired,
        (CredentialState::Ready, Some(generation)) => TeamConnectorStatus::Ready { generation },
        _ => TeamConnectorStatus::NeedsConsent,
    }
}

fn rejects(rejected: Option<u64>, generation: u64) -> bool {
    rejected.is_some_and(|rejected| rejected >= generation)
}

fn refresh_name(outcome: &RefreshOutcome) -> &'static str {
    match outcome {
        RefreshOutcome::Rotated { .. } => "rotated",
        RefreshOutcome::NotSent => "not_sent",
        RefreshOutcome::Refused => "refused",
        RefreshOutcome::Lost => "lost",
    }
}

fn row_tokens(key: &AttemptKey, row: &ConnectorRow) -> Option<Dropped> {
    let (grant, material) = (row.grant.as_ref()?, row.material.as_ref()?);
    Some(Dropped {
        key: key.clone(),
        started_by: SYSTEM.to_owned(),
        cause: "replaced",
        grant: grant.clone(),
        access_token: Some(material.access_token.clone()),
        refresh_token: material.refresh_token.clone(),
    })
}

fn key(organization: &OrganizationId, connector: &ConnectorId) -> AttemptKey {
    AttemptKey {
        organization: organization.as_str().to_owned(),
        connector: connector.as_str().to_owned(),
    }
}

fn consent_url(
    discovered: &Discovered,
    scopes: &[String],
    client_id: &str,
    redirect: &str,
    verifier: &str,
    state: &str,
    resource: &str,
) -> Option<String> {
    let challenge = discovery::s256(verifier);
    let scope = scopes.join(" ");
    let mut url = Url::parse(&discovered.authorization_endpoint).ok()?;
    url.set_fragment(None);
    {
        let mut pairs = url.query_pairs_mut();
        pairs
            .append_pair("response_type", "code")
            .append_pair("client_id", client_id)
            .append_pair("redirect_uri", redirect)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", state)
            .append_pair("resource", resource)
            .append_pair("prompt", "consent");
        if !scope.is_empty() {
            pairs.append_pair("scope", &scope);
        }
    }
    Some(url.into())
}

fn account_of(id_token: &str) -> Option<String> {
    let payload = id_token.split('.').nth(1)?;
    let bytes = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
    let claims: Value = serde_json::from_slice(&bytes).ok()?;
    let verified = claims.get("email_verified").and_then(Value::as_bool) == Some(true);
    let email = claims
        .get("email")
        .and_then(Value::as_str)
        .filter(|_| verified);
    email
        .or_else(|| claims.get("sub").and_then(Value::as_str))
        .filter(|account| !account.is_empty())
        .map(|account| {
            let mut end = account.len().min(MAX_ACCOUNT_BYTES);
            while !account.is_char_boundary(end) {
                end -= 1;
            }
            account[..end].to_owned()
        })
}
