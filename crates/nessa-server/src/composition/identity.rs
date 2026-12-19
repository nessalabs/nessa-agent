//! Hosted sign-in composition (ADR 1705, contract 11): the identity verifier
//! a hosted organization gateway accepts tokens with, the credential verifier
//! that tries this gateway's own credentials first, and the directory feed
//! the leader follows (`docs/state/services/auth/auth-hosted-sign-in.md`).
//!
//! Only composition opens sockets: nessa-auth's adapters take the two HTTP
//! ports implemented here.
use nessa_auth::adapters::listing::{ListingFeed, MemberList};
use nessa_auth::adapters::local::LocalCredentialStore;
use nessa_auth::adapters::oidc::{
    default_name_claims, EmailTrust, JsonFetch, OidcSettings, OidcVerifier, Tenancy,
};
use nessa_auth::adapters::workos::{ApiAnswer, WorkosApi, WorkosDirectory, WorkosSettings};
use nessa_auth::application::directory_feed::{DirectoryFeed, FollowDirectory};
use nessa_auth::application::hosted_people::{HostedPeople, HostedPeopleError, MemberManagement};
use nessa_auth::application::identity_verifier::{
    EitherCredential, HostedCredentials, IdentityVerifier, ListingNudge, MembershipSource,
    PresentedToken, SignInDescriptor,
};
use nessa_auth::application::managed_people::ManagedPeople;
use nessa_auth::application::ports::{AccessError, Clock, CredentialVerifier, PortFuture};
use nessa_auth::domain::NormalizedEmail;
use nessa_cognito_aws::{CognitoConfig, CognitoUsers};
use nessa_deployment::application::Scheduler;
use nessa_gateway::env::{
    CognitoPool, HostedIdentity, HostedMembership, WorkosDirectorySettings, COGNITO_ROLE_CLAIM,
};
use nessa_gateway::product::HostedPeopleRoutes;
use nessa_https_archives::infrastructure::https_archives::install_tls_backend;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;

/// The leader reads the feed this often (the event-path bound's poll term).
const POLL_INTERVAL: Duration = Duration::from_secs(1);
const LISTING_INTERVAL: Duration = Duration::from_secs(5);
const CALL_TIMEOUT: Duration = Duration::from_secs(10);
const BODY_LIMIT: usize = 4 * 1024 * 1024;

struct Follow {
    feed: Arc<dyn DirectoryFeed>,
    interval: Duration,
    nudge: Option<Arc<FollowNudge>>,
}

#[derive(Default)]
struct FollowNudge(Notify);

impl ListingNudge for FollowNudge {
    fn nudge(&self) {
        self.0.notify_one();
    }
}

async fn rest(interval: Duration, nudge: Option<&FollowNudge>) {
    let floor = interval.min(POLL_INTERVAL);
    nessa_timer::clock::sleep(floor).await;
    match nudge {
        Some(nudge) => {
            tokio::select! {
                () = nessa_timer::clock::sleep(interval - floor) => {}
                () = nudge.0.notified() => {}
            }
        }
        None => nessa_timer::clock::sleep(interval - floor).await,
    }
}

/// What composition wires in for a hosted organization gateway.
pub(super) struct HostedSignIn {
    pub descriptor: SignInDescriptor,
    pub verifier: Arc<dyn CredentialVerifier>,
    follow: Option<Follow>,
    source: MembershipSource,
    managed: Option<Arc<dyn MemberManagement>>,
    first_admin: Option<NormalizedEmail>,
    organization: String,
    members: Arc<LocalCredentialStore>,
    epoch: u64,
    caught_up: Arc<AtomicBool>,
}

/// One HTTPS client; loopback HTTP is allowed so a test provider can run
/// beside the gateway.
#[derive(Clone)]
pub(super) struct Https(reqwest::Client);

impl Https {
    pub(super) fn new() -> Result<Self, String> {
        install_tls_backend();
        reqwest::Client::builder()
            .connect_timeout(CALL_TIMEOUT / 2)
            .timeout(CALL_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map(Self)
            .map_err(|error| error.to_string())
    }

    async fn get(&self, url: &str, bearer: Option<&str>) -> Result<ApiAnswer, AccessError> {
        let parsed = reqwest::Url::parse(url).map_err(|_| AccessError::Unavailable)?;
        let loopback = matches!(parsed.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
        if parsed.scheme() != "https" && !(parsed.scheme() == "http" && loopback) {
            return Err(AccessError::Unavailable);
        }
        let mut request = self.0.get(parsed);
        if let Some(bearer) = bearer {
            request = request.bearer_auth(bearer);
        }
        let response = request.send().await.map_err(|_| AccessError::Unavailable)?;
        let status = response.status().as_u16();
        let body = bounded_body(response, BODY_LIMIT).await?;
        Ok(ApiAnswer { status, body })
    }
}

/// The body of `response`, refused once it passes `limit` bytes: read a chunk
/// at a time, so an oversized answer never sits in memory whole.
async fn bounded_body(
    mut response: reqwest::Response,
    limit: usize,
) -> Result<Vec<u8>, AccessError> {
    if response
        .content_length()
        .is_some_and(|length| length > limit as u64)
    {
        return Err(AccessError::Unavailable);
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| AccessError::Unavailable)?
    {
        if body.len() + chunk.len() > limit {
            return Err(AccessError::Unavailable);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

impl JsonFetch for Https {
    fn get<'a>(&'a self, url: &'a str) -> PortFuture<'a, Vec<u8>> {
        Box::pin(async move {
            let answer = Https::get(self, url, None).await?;
            if answer.status != 200 {
                return Err(AccessError::Unavailable);
            }
            Ok(answer.body)
        })
    }
}

struct WorkosHttps {
    https: Https,
    base: String,
    key: String,
}

impl WorkosApi for WorkosHttps {
    fn get<'a>(&'a self, path_and_query: &'a str) -> PortFuture<'a, ApiAnswer> {
        Box::pin(async move {
            let url = format!("{}{path_and_query}", self.base.trim_end_matches('/'));
            self.https.get(&url, Some(&self.key)).await
        })
    }
}

struct PoolPeople {
    list: Arc<dyn MemberList>,
    management: Option<Arc<dyn MemberManagement>>,
}

type PoolPeopleOf = dyn Fn(CognitoConfig) -> Result<PoolPeople, String>;

pub(super) fn cognito_config(pool: &CognitoPool, settings: &HostedIdentity) -> CognitoConfig {
    CognitoConfig {
        region: pool.region.clone(),
        user_pool_id: pool.user_pool_id.clone(),
        issuer: settings.issuer().to_owned(),
        admin_group: settings.admin_role().to_owned(),
        endpoint: pool.api_url.clone(),
        call_timeout: CALL_TIMEOUT,
    }
}

fn cognito_people(config: CognitoConfig) -> Result<PoolPeople, String> {
    let keys = super::aws::credentials()
        .map_err(|none| format!("cognito: {}: {}", none.what, none.why))?;
    let users =
        Arc::new(CognitoUsers::new(config, keys).map_err(|error| format!("cognito: {error}"))?);
    Ok(PoolPeople {
        list: users.clone(),
        management: Some(users),
    })
}

fn oidc_settings(
    settings: &HostedIdentity,
    audience: &str,
    tenancy: Tenancy,
    role_claim: Option<&str>,
) -> OidcSettings {
    OidcSettings {
        issuer: settings.issuer().to_owned(),
        client_id: settings.client_id().to_owned(),
        token_audience: settings.client_id().to_owned(),
        audience: audience.to_owned(),
        tenancy,
        role_claim: role_claim.map(str::to_owned),
        admin_role: settings.admin_role().to_owned(),
        name_claims: default_name_claims(),
        email_trust: EmailTrust::Claim,
        scopes: settings.scopes().to_vec(),
        authorize_parameters: vec![],
        presented_token: PresentedToken::IdToken,
    }
}

fn workos_feed(
    settings: &HostedIdentity,
    audience: &str,
    directory: &WorkosDirectorySettings,
    https: &Https,
) -> (OidcSettings, Arc<dyn DirectoryFeed>) {
    let workos = WorkosSettings {
        issuer: settings.issuer().to_owned(),
        client_id: settings.client_id().to_owned(),
        token_audience: directory.token_audience.clone(),
        audience: audience.to_owned(),
        organization: directory.organization.clone(),
        admin_role: settings.admin_role().to_owned(),
        scopes: settings.scopes().to_vec(),
    };
    let api = Arc::new(WorkosHttps {
        https: https.clone(),
        base: directory.api_url.clone(),
        key: directory.api_key.clone(),
    });
    (workos.oidc(), Arc::new(WorkosDirectory::new(workos, api)))
}

impl HostedSignIn {
    pub(super) fn compose(
        settings: &HostedIdentity,
        audience: &str,
        own: Arc<dyn CredentialVerifier>,
        members: Arc<LocalCredentialStore>,
        clock: Arc<dyn Clock>,
        epoch: u64,
    ) -> Result<Self, String> {
        Self::compose_with(
            settings,
            audience,
            own,
            members,
            clock,
            epoch,
            &cognito_people,
        )
    }

    fn compose_with(
        settings: &HostedIdentity,
        audience: &str,
        own: Arc<dyn CredentialVerifier>,
        members: Arc<LocalCredentialStore>,
        clock: Arc<dyn Clock>,
        epoch: u64,
        pool_people: &PoolPeopleOf,
    ) -> Result<Self, String> {
        let https = Https::new()?;
        let source = settings.source();
        let mut managed = None;
        let (oidc, follow, first_admin) = match settings.membership() {
            HostedMembership::Token {
                organization_claim,
                organization,
                role_claim,
            } => (
                oidc_settings(
                    settings,
                    audience,
                    Tenancy::Claim {
                        name: organization_claim.clone(),
                        value: organization.clone(),
                    },
                    Some(role_claim),
                ),
                None,
                None,
            ),
            HostedMembership::Roster {
                tenancy,
                first_admin,
            } => (
                oidc_settings(settings, audience, tenancy.clone(), None),
                None,
                Some(first_admin.clone()),
            ),
            HostedMembership::Feed(directory) => {
                let (oidc, feed) = workos_feed(settings, audience, directory, &https);
                let follow = Follow {
                    feed,
                    interval: POLL_INTERVAL,
                    nudge: None,
                };
                (oidc, Some(follow), None)
            }
            HostedMembership::Listing(pool) => {
                let people = pool_people(cognito_config(pool, settings))?;
                managed = people.management;
                let follow = Follow {
                    feed: Arc::new(ListingFeed::new(
                        people.list,
                        pool.organization.clone(),
                        clock.clone(),
                    )),
                    interval: LISTING_INTERVAL,
                    nudge: Some(Arc::new(FollowNudge::default())),
                };
                let oidc = oidc_settings(
                    settings,
                    audience,
                    Tenancy::WholeIssuer {
                        organization: pool.organization.clone(),
                    },
                    Some(COGNITO_ROLE_CLAIM),
                );
                (oidc, Some(follow), None)
            }
        };
        let identity = Arc::new(OidcVerifier::new(oidc, Arc::new(https)));
        let descriptor = identity.descriptor();
        let caught_up = Arc::new(AtomicBool::new(follow.is_none()));
        let hosted = Arc::new(HostedCredentials {
            identity,
            members: members.clone(),
            clock,
            epoch,
            source,
            nudge: follow
                .as_ref()
                .and_then(|follow| follow.nudge.clone())
                .map(|nudge| nudge as Arc<dyn ListingNudge>),
            caught_up: caught_up.clone(),
        });
        Ok(Self {
            descriptor,
            verifier: Arc::new(EitherCredential { own, hosted }),
            follow,
            source,
            managed,
            first_admin,
            organization: settings.organization().to_owned(),
            members,
            epoch,
            caught_up,
        })
    }

    pub(super) fn people(&self) -> HostedPeopleRoutes {
        let nudge = self.follow.as_ref().and_then(|follow| follow.nudge.clone());
        let people: Arc<dyn HostedPeople> = match (&self.managed, nudge) {
            (Some(provider), Some(nudge)) => Arc::new(ManagedPeople {
                provider: provider.clone(),
                requests: self.members.clone(),
                nudge,
            }),
            _ => self.members.clone(),
        };
        HostedPeopleRoutes {
            people,
            source: self.source,
            epoch: self.epoch,
        }
    }

    pub(super) async fn seed_first_admin(&self, now: u64) -> Result<(), String> {
        let Some(first_admin) = &self.first_admin else {
            return Ok(());
        };
        match self
            .members
            .seed_first_admin(first_admin, now, self.epoch)
            .await
        {
            Ok(true) => {
                tracing::info!("the first admin's invite is waiting");
                Ok(())
            }
            Ok(false) => Ok(()),
            Err(HostedPeopleError::Deposed) => {
                Err("another replica leads; the first admin's invite was not stored".to_owned())
            }
            Err(error) => Err(format!(
                "the first admin's invite could not be stored: {error:?}"
            )),
        }
    }

    pub(super) fn follow(&self, scheduler: &dyn Scheduler, clock: Arc<dyn Clock>) {
        let Some(follow) = &self.follow else {
            return;
        };
        let feed = follow.feed.clone();
        let interval = follow.interval;
        let nudge = follow.nudge.clone();
        let members = self.members.clone();
        let organization = self.organization.clone();
        let epoch = self.epoch;
        let caught_up = self.caught_up.clone();
        scheduler.spawn(
            "directory_feed",
            Box::pin(async move {
                loop {
                    let poll = FollowDirectory {
                        feed: feed.as_ref(),
                        members: members.as_ref(),
                        organization: &organization,
                        epoch,
                    }
                    .poll(clock.unix_seconds())
                    .await;
                    let mut more = false;
                    match poll {
                        Ok(report) => {
                            more = report.applied > 0 || report.resynced;
                            if report.applied > 0 || report.resynced {
                                tracing::info!(
                                    applied = report.applied,
                                    resynced = report.resynced,
                                    "directory facts applied"
                                );
                            }
                            if report.refused.is_none()
                                && report.applied == 0
                                && !report.resynced
                                && !caught_up.swap(true, Ordering::AcqRel)
                            {
                                tracing::info!(
                                    "directory feed caught up; admitting hosted sign-ins"
                                );
                            }
                        }
                        Err(error) => {
                            tracing::warn!(?error, "the directory feed could not be read")
                        }
                    }
                    if !more {
                        rest(interval, nudge.as_deref()).await;
                    }
                }
            }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{bounded_body, Https};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn served(head: &'static str, chunks: Vec<Vec<u8>>) -> reqwest::Response {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut byte = [0u8; 1];
            while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).await.unwrap_or(0) == 1
            {
                request.push(byte[0]);
            }
            let _ = stream.write_all(head.as_bytes()).await;
            for chunk in chunks {
                let _ = stream
                    .write_all(format!("{:x}\r\n", chunk.len()).as_bytes())
                    .await;
                let _ = stream.write_all(&chunk).await;
                let _ = stream.write_all(b"\r\n").await;
            }
            let _ = stream.write_all(b"0\r\n\r\n").await;
            let _ = stream.shutdown().await;
            let _ = stream.read_to_end(&mut request).await;
        });
        Https::new()
            .unwrap()
            .0
            .get(format!("http://{address}/"))
            .send()
            .await
            .unwrap()
    }

    const CHUNKED: &str =
        "HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n";

    #[tokio::test]
    async fn a_body_past_the_limit_is_refused_without_a_length_to_go_by() {
        let over = served(CHUNKED, vec![vec![b'a'; 60], vec![b'b'; 60]]).await;
        assert!(bounded_body(over, 100).await.is_err());
        let within = served(CHUNKED, vec![vec![b'a'; 40], vec![b'b'; 40]]).await;
        assert_eq!(bounded_body(within, 100).await.unwrap().len(), 80);
    }
}

#[cfg(test)]
#[path = "../../tests/composition/identity_membership.rs"]
mod membership_tests;
