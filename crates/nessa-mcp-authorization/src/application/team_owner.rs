use std::collections::HashMap;
use std::sync::Arc;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use nessa_auth::domain::OrganizationId;
use serde_json::Value;
use tokio::sync::Mutex as AsyncMutex;
use url::Url;

use super::discovery::{self, DiscoverFailure, Discovered};
use super::ports::{
    AdmissionRefusal, AdmittedToken, AuthClock, Entropy, OAuthCallFailure, OAuthHttp, RecordFailure,
};
use super::team_connectors::{ConnectorId, ConnectorKind, TeamConnector};
use super::team_credentials::{ConnectorCredentials, SecretApplied, SecretRevision};
use crate::domain::{
    Arrival, AttemptKey, AttemptNonce, AttemptPlan, CallbackRefusal, ConnectorGrant, ConnectorRow,
    ConsentAttempts, CredentialState, Delivery, Exchanged, RefreshOutcome, Secret32,
};

pub const REFRESH_SKEW_MS: u64 = 10_000;
pub const MAX_ACCOUNT_BYTES: usize = 256;
const CAS_ROUNDS: usize = 4;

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

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TeamAuthorize {
    NotRequired,
    PendingConsent {
        attempt_id: String,
        start_url: String,
        deadline_ms: u64,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TeamAuthorizeRefusal {
    DiscoveryFailed,
    RegistrationUnsupported,
    StoreUnavailable,
    Busy,
}

impl TeamAuthorizeRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::DiscoveryFailed => "connector_discovery_failed",
            Self::RegistrationUnsupported => "connector_registration_unsupported",
            Self::StoreUnavailable => "connector_store_unavailable",
            Self::Busy => "connector_busy",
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

pub struct TeamConnectorOwner {
    credentials: Arc<dyn ConnectorCredentials>,
    http: Arc<dyn OAuthHttp>,
    clock: Arc<dyn AuthClock>,
    entropy: Arc<dyn Entropy>,
    site: ConsentSite,
    attempts: std::sync::Mutex<ConsentAttempts>,
    flights: AsyncMutex<HashMap<AttemptKey, Arc<AsyncMutex<()>>>>,
}

impl TeamConnectorOwner {
    pub fn new(
        credentials: Arc<dyn ConnectorCredentials>,
        http: Arc<dyn OAuthHttp>,
        clock: Arc<dyn AuthClock>,
        entropy: Arc<dyn Entropy>,
        site: ConsentSite,
    ) -> Self {
        Self {
            credentials,
            http,
            clock,
            entropy,
            site,
            attempts: std::sync::Mutex::new(ConsentAttempts::new()),
            flights: AsyncMutex::new(HashMap::new()),
        }
    }

    pub fn site(&self) -> &ConsentSite {
        &self.site
    }

    pub async fn authorize(
        &self,
        organization: &OrganizationId,
        connector: &TeamConnector,
    ) -> Result<TeamAuthorize, TeamAuthorizeRefusal> {
        let ConnectorKind::RemoteMcp { url } = &connector.kind else {
            return Ok(TeamAuthorize::NotRequired);
        };
        let resource = url.as_str().to_owned();
        let challenge = match self.http.get(&resource).await {
            Ok(response) if response.status == 401 => response.www_authenticate,
            Ok(_) => {
                self.store_not_required(organization, &connector.id).await?;
                return Ok(TeamAuthorize::NotRequired);
            }
            Err(_) => return Err(TeamAuthorizeRefusal::DiscoveryFailed),
        };
        let discovered = discovery::discover(&self.http, &resource, challenge.as_deref())
            .await
            .map_err(|failure| match failure {
                DiscoverFailure::UnsupportedRegistration => {
                    TeamAuthorizeRefusal::RegistrationUnsupported
                }
                _ => TeamAuthorizeRefusal::DiscoveryFailed,
            })?;
        if !(discovered.pkce_s256 && discovered.resource_matches && discovered.issuer_matches) {
            return Err(TeamAuthorizeRefusal::DiscoveryFailed);
        }
        let scopes: Vec<String> = match challenge.as_deref().and_then(discovery::challenge_scope) {
            Some(scope) => scope.split_whitespace().map(str::to_owned).collect(),
            None => discovered.scopes.clone(),
        };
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
        );
        let plan = AttemptPlan {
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
        let deadline_ms = self
            .with_attempts(|attempts| {
                attempts.start(
                    key(organization, &connector.id),
                    plan,
                    nonce,
                    start,
                    self.clock.now_ms(),
                )
            })
            .map_err(|_| TeamAuthorizeRefusal::Busy)?;
        Ok(TeamAuthorize::PendingConsent {
            attempt_id: nonce.text(),
            start_url: self.site.start_url(&start).to_string(),
            deadline_ms,
        })
    }

    pub fn open_start(&self, start: &str) -> Option<(AttemptNonce, String, Secret32)> {
        let start = Secret32::parse(start)?;
        let binder = Secret32::new(self.random::<32>().ok()?);
        let (nonce, consent) =
            self.with_attempts(|attempts| attempts.open(&start, binder, self.clock.now_ms()))?;
        Some((nonce, consent, binder))
    }

    pub async fn deliver(
        &self,
        nonce: AttemptNonce,
        code: Option<String>,
        error: Option<String>,
    ) -> Result<Url, CallbackRefusal> {
        let denied = error.is_some() || code.is_none();
        let delivery =
            self.with_attempts(|attempts| attempts.deliver(&nonce, denied, self.clock.now_ms()))?;
        if let (
            Delivery::Exchange {
                verifier,
                redirect_uri,
                token_endpoint,
                client_id,
                resource,
            },
            Some(code),
        ) = (delivery, code)
        {
            let exchanged = self
                .exchange(
                    &code,
                    &verifier,
                    &redirect_uri,
                    &token_endpoint,
                    &client_id,
                    &resource,
                )
                .await;
            self.with_attempts(|attempts| attempts.exchanged(&nonce, exchanged));
        }
        Ok(self.site.confirm_url(&nonce))
    }

    pub fn arrive(&self, nonce: &AttemptNonce, binder: Option<&str>) -> Arrival {
        let binder = binder.and_then(Secret32::parse);
        let Ok(confirm) = self.random::<32>() else {
            return Arrival::Exchanging;
        };
        self.with_attempts(|attempts| {
            attempts.arrive(
                nonce,
                binder.as_ref(),
                Secret32::new(confirm),
                self.clock.now_ms(),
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
        let Some(confirmed) = self.with_attempts(|attempts| {
            attempts.confirm(nonce, &binder, &confirm, self.clock.now_ms())
        }) else {
            return ConfirmAnswer::NoSuchAttempt;
        };
        let (Some(organization), Some(connector)) = (
            OrganizationId::new(confirmed.key.organization.clone()).ok(),
            ConnectorId::new(confirmed.key.connector.clone()),
        ) else {
            return ConfirmAnswer::NoSuchAttempt;
        };
        let lock = self.flight(&confirmed.key).await;
        let _held = lock.lock().await;
        for _ in 0..CAS_ROUNDS {
            let Ok((expected, previous)) = self.credentials.load(&organization, &connector).await
            else {
                return ConfirmAnswer::StoreUnavailable;
            };
            let row = ConnectorRow::consented(
                previous.as_ref(),
                confirmed.grant.clone(),
                confirmed.access_token.clone(),
                confirmed.refresh_token.clone(),
                confirmed.expires_at_ms,
            );
            let generation = row.generation().unwrap_or(1);
            match self
                .credentials
                .apply(&organization, &connector, expected, Some(row))
                .await
            {
                Ok(SecretApplied::Applied(_)) => return ConfirmAnswer::Stored { generation },
                Ok(SecretApplied::Stale(_)) => continue,
                Ok(SecretApplied::Deposed) | Err(_) => return ConfirmAnswer::StoreUnavailable,
            }
        }
        ConfirmAnswer::StoreUnavailable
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
        if self.with_attempts(|attempts| attempts.pending(&key, self.clock.now_ms())) {
            return TeamConnectorStatus::ConsentPending;
        }
        match self.credentials.load(organization, &connector.id).await {
            Err(RecordFailure::Unavailable) => TeamConnectorStatus::Unavailable,
            Ok((_, None)) => TeamConnectorStatus::NeedsConsent,
            Ok((_, Some(row))) => match (row.state, row.generation()) {
                (CredentialState::NotRequired, _) => TeamConnectorStatus::NotRequired,
                (CredentialState::Ready, Some(generation)) => {
                    TeamConnectorStatus::Ready { generation }
                }
                _ => TeamConnectorStatus::NeedsConsent,
            },
        }
    }

    pub async fn bearer(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        rejected: Option<u64>,
    ) -> Result<Option<AdmittedToken>, AdmissionRefusal> {
        let (_, loaded) = self.load(organization, connector).await?;
        if let Some(answer) = self.settled(loaded.as_ref(), rejected) {
            return answer;
        }
        let key = key(organization, connector);
        let lock = self.flight(&key).await;
        let _held = lock.lock().await;
        let (revision, Some(row)) = self.load(organization, connector).await? else {
            return Err(AdmissionRefusal::Unauthorized);
        };
        if row.claim.is_some() {
            if let Some(orphaned) = row.orphaned_claim() {
                let _ = self
                    .credentials
                    .apply(organization, connector, revision, Some(orphaned))
                    .await;
            }
            return Err(AdmissionRefusal::Unauthorized);
        }
        if let Some(answer) = self.settled(Some(&row), rejected) {
            return answer;
        }
        self.refresh(organization, connector, revision, row).await
    }

    pub async fn revoke(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
    ) -> Result<TeamRevoke, RecordFailure> {
        let key = key(organization, connector);
        self.with_attempts(|attempts| attempts.forget(&key));
        let lock = self.flight(&key).await;
        let _held = lock.lock().await;
        for _ in 0..CAS_ROUNDS {
            let (revision, Some(row)) = self.credentials.load(organization, connector).await?
            else {
                return Ok(TeamRevoke::Absent);
            };
            match self
                .credentials
                .apply(organization, connector, revision, None)
                .await?
            {
                SecretApplied::Applied(_) => {
                    self.revoke_remote(&row).await;
                    return Ok(TeamRevoke::Removed);
                }
                SecretApplied::Stale(_) => continue,
                SecretApplied::Deposed => return Err(RecordFailure::Unavailable),
            }
        }
        Err(RecordFailure::Unavailable)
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
        let stale = rejected.is_some_and(|generation| generation >= material.generation);
        (!stale && row.usable(self.clock.now_ms(), REFRESH_SKEW_MS)).then(|| {
            Ok(Some(AdmittedToken {
                access_token: material.access_token.clone(),
                generation: material.generation,
            }))
        })
    }

    async fn refresh(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        revision: SecretRevision,
        row: ConnectorRow,
    ) -> Result<Option<AdmittedToken>, AdmissionRefusal> {
        let (Some(claimed), Some(grant), Some(refresh_token)) = (
            row.claim(self.credentials.epoch()),
            row.grant.clone(),
            row.material
                .as_ref()
                .and_then(|material| material.refresh_token.clone()),
        ) else {
            return Err(AdmissionRefusal::Unauthorized);
        };
        let Some(claim) = claimed.claim else {
            return Err(AdmissionRefusal::Unauthorized);
        };
        let claimed_at = match self
            .credentials
            .apply(organization, connector, revision, Some(claimed.clone()))
            .await
        {
            Ok(SecretApplied::Applied(revision)) => revision,
            Ok(SecretApplied::Stale(_)) | Ok(SecretApplied::Deposed) | Err(_) => {
                return Err(AdmissionRefusal::Unreachable)
            }
        };
        let outcome = self.post_refresh(&grant, &refresh_token).await;
        let Some(published) = claimed.publish(claim, outcome) else {
            return Err(AdmissionRefusal::Unauthorized);
        };
        match self
            .credentials
            .apply(organization, connector, claimed_at, Some(published.clone()))
            .await
        {
            Ok(SecretApplied::Applied(_)) => {}
            Ok(SecretApplied::Stale(_)) | Ok(SecretApplied::Deposed) | Err(_) => {
                return Err(AdmissionRefusal::Unauthorized)
            }
        }
        match (&published.state, &published.material) {
            (CredentialState::Ready, Some(material))
                if published.usable(self.clock.now_ms(), 0) =>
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

    async fn post_refresh(&self, grant: &ConnectorGrant, refresh_token: &str) -> RefreshOutcome {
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
            Ok(response) if response.status == 200 => match self.tokens(&response.body) {
                Some((access_token, refresh_token, expires_at_ms, _)) => RefreshOutcome::Rotated {
                    access_token,
                    refresh_token,
                    expires_at_ms,
                },
                None => RefreshOutcome::Lost,
            },
            Ok(_) => RefreshOutcome::Refused,
        }
    }

    async fn exchange(
        &self,
        code: &str,
        verifier: &str,
        redirect: &str,
        endpoint: &str,
        client_id: &str,
        resource: &str,
    ) -> Exchanged {
        if !discovery::https_url(endpoint) {
            return Exchanged::Failed;
        }
        let body = discovery::form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect),
            ("client_id", client_id),
            ("code_verifier", verifier),
            ("resource", resource),
        ]);
        match self.http.post_form(endpoint, &body).await {
            Ok(response) if response.status == 200 => match self.tokens(&response.body) {
                Some((access_token, refresh_token, expires_at_ms, account)) => Exchanged::Tokens {
                    access_token,
                    refresh_token,
                    expires_at_ms,
                    account,
                },
                None => Exchanged::Failed,
            },
            _ => Exchanged::Failed,
        }
    }

    #[allow(clippy::type_complexity)]
    fn tokens(&self, body: &str) -> Option<(String, Option<String>, Option<u64>, Option<String>)> {
        let value: Value = serde_json::from_str(body).ok()?;
        let access = value.get("access_token")?.as_str()?.to_owned();
        let refresh = value
            .get("refresh_token")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let expires_at_ms = value
            .get("expires_in")
            .and_then(Value::as_u64)
            .map(|seconds| {
                self.clock
                    .now_ms()
                    .saturating_add(seconds.saturating_mul(1000))
            });
        let account = value
            .get("id_token")
            .and_then(Value::as_str)
            .and_then(account_of);
        Some((access, refresh, expires_at_ms, account))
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
        match self.http.post_json(endpoint, &body).await {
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

    async fn revoke_remote(&self, row: &ConnectorRow) {
        let (Some(grant), Some(material)) = (&row.grant, &row.material) else {
            return;
        };
        let Some(endpoint) = grant
            .revocation_endpoint
            .as_deref()
            .filter(|endpoint| discovery::https_url(endpoint))
        else {
            return;
        };
        let (token, hint) = match &material.refresh_token {
            Some(refresh) => (refresh.as_str(), "refresh_token"),
            None => (material.access_token.as_str(), "access_token"),
        };
        let body = discovery::form(&[
            ("token", token),
            ("token_type_hint", hint),
            ("client_id", &grant.client_id),
        ]);
        let _ = self.http.post_form(endpoint, &body).await;
    }

    async fn store_not_required(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
    ) -> Result<(), TeamAuthorizeRefusal> {
        let lock = self.flight(&key(organization, connector)).await;
        let _held = lock.lock().await;
        for _ in 0..CAS_ROUNDS {
            let Ok((expected, _)) = self.credentials.load(organization, connector).await else {
                return Err(TeamAuthorizeRefusal::StoreUnavailable);
            };
            match self
                .credentials
                .apply(
                    organization,
                    connector,
                    expected,
                    Some(ConnectorRow::not_required()),
                )
                .await
            {
                Ok(SecretApplied::Applied(_)) => return Ok(()),
                Ok(SecretApplied::Stale(_)) => continue,
                Ok(SecretApplied::Deposed) | Err(_) => {
                    return Err(TeamAuthorizeRefusal::StoreUnavailable)
                }
            }
        }
        Err(TeamAuthorizeRefusal::StoreUnavailable)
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

    async fn flight(&self, key: &AttemptKey) -> Arc<AsyncMutex<()>> {
        self.flights
            .lock()
            .await
            .entry(key.clone())
            .or_default()
            .clone()
    }

    fn with_attempts<T>(&self, work: impl FnOnce(&mut ConsentAttempts) -> T) -> T {
        let mut attempts = self
            .attempts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        work(&mut attempts)
    }

    fn random<const N: usize>(&self) -> Result<[u8; N], TeamAuthorizeRefusal> {
        self.entropy
            .bytes(N)
            .ok()
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or(TeamAuthorizeRefusal::Busy)
    }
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
) -> String {
    let challenge = discovery::s256(verifier);
    let scope = scopes.join(" ");
    let mut pairs = vec![
        ("response_type", "code"),
        ("client_id", client_id),
        ("redirect_uri", redirect),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
        ("state", state),
        ("resource", resource),
        ("prompt", "consent"),
    ];
    if !scope.is_empty() {
        pairs.push(("scope", scope.as_str()));
    }
    format!(
        "{}?{}",
        discovered.authorization_endpoint,
        discovery::form(&pairs)
    )
}

fn account_of(id_token: &str) -> Option<String> {
    let payload = id_token.split('.').nth(1)?;
    let bytes = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
    let claims: Value = serde_json::from_slice(&bytes).ok()?;
    ["email", "preferred_username", "name", "sub"]
        .iter()
        .find_map(|claim| claims.get(*claim).and_then(Value::as_str))
        .filter(|account| !account.is_empty())
        .map(|account| {
            let mut end = account.len().min(MAX_ACCOUNT_BYTES);
            while !account.is_char_boundary(end) {
                end -= 1;
            }
            account[..end].to_owned()
        })
}
