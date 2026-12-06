//! Hosted sign-in composition (ADR 1705, contract 11): the identity verifier
//! a hosted organization gateway accepts tokens with, the credential verifier
//! that tries this gateway's own credentials first, and the directory feed
//! the leader follows (`docs/state/services/auth/auth-hosted-sign-in.md`).
//!
//! Only composition opens sockets: nessa-auth's adapters take the two HTTP
//! ports implemented here.
use nessa_agent_install::infrastructure::https_archives::install_tls_backend;
use nessa_auth::adapters::local::LocalCredentialStore;
use nessa_auth::adapters::oidc::{
    default_name_claims, EmailTrust, JsonFetch, OidcSettings, OidcVerifier, Tenancy,
};
use nessa_auth::adapters::workos::{ApiAnswer, WorkosApi, WorkosDirectory, WorkosSettings};
use nessa_auth::application::directory_feed::{DirectoryFeed, FollowDirectory};
use nessa_auth::application::identity_verifier::{
    EitherCredential, HostedCredentials, IdentityVerifier, MembershipSource, PresentedToken,
    SignInDescriptor,
};
use nessa_auth::application::ports::{AccessError, Clock, CredentialVerifier, PortFuture};
use nessa_deployment::application::Scheduler;
use nessa_gateway::env::{HostedIdentity, IdentityProvider};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// The leader reads the feed this often (the event-path bound's poll term).
const POLL_INTERVAL: Duration = Duration::from_secs(1);
const CALL_TIMEOUT: Duration = Duration::from_secs(10);
const BODY_LIMIT: usize = 4 * 1024 * 1024;

/// What composition wires in for a hosted organization gateway.
pub(super) struct HostedSignIn {
    pub descriptor: SignInDescriptor,
    pub verifier: Arc<dyn CredentialVerifier>,
    feed: Option<Arc<dyn DirectoryFeed>>,
    organization: String,
    members: Arc<LocalCredentialStore>,
    epoch: u64,
    caught_up: Arc<AtomicBool>,
}

/// One HTTPS client; loopback HTTP is allowed so a test provider can run
/// beside the gateway.
#[derive(Clone)]
struct Https(reqwest::Client);

impl Https {
    fn new() -> Result<Self, String> {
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

impl HostedSignIn {
    pub(super) fn compose(
        settings: &HostedIdentity,
        audience: &str,
        own: Arc<dyn CredentialVerifier>,
        members: Arc<LocalCredentialStore>,
        clock: Arc<dyn Clock>,
        epoch: u64,
    ) -> Result<Self, String> {
        let https = Https::new()?;
        let (oidc, feed): (OidcSettings, Option<Arc<dyn DirectoryFeed>>) = match &settings.provider
        {
            IdentityProvider::Oidc {
                organization_claim,
                role_claim,
            } => (
                OidcSettings {
                    issuer: settings.issuer.clone(),
                    client_id: settings.client_id.clone(),
                    token_audience: settings.client_id.clone(),
                    audience: audience.to_owned(),
                    tenancy: Tenancy::Claim {
                        name: organization_claim.clone(),
                        value: settings.organization.clone(),
                    },
                    role_claim: role_claim.clone(),
                    admin_role: settings.admin_role.clone(),
                    name_claims: default_name_claims(),
                    email_trust: EmailTrust::Claim,
                    scopes: vec!["profile".into(), "offline_access".into()],
                    authorize_parameters: vec![],
                    presented_token: PresentedToken::IdToken,
                },
                None,
            ),
            IdentityProvider::Workos {
                api_url,
                api_key,
                token_audience,
            } => {
                let workos = WorkosSettings {
                    issuer: settings.issuer.clone(),
                    client_id: settings.client_id.clone(),
                    token_audience: token_audience.clone(),
                    audience: audience.to_owned(),
                    organization: settings.organization.clone(),
                    admin_role: settings.admin_role.clone(),
                };
                let api = Arc::new(WorkosHttps {
                    https: https.clone(),
                    base: api_url.clone(),
                    key: api_key.clone(),
                });
                (
                    workos.oidc(),
                    Some(Arc::new(WorkosDirectory::new(workos, api)) as Arc<dyn DirectoryFeed>),
                )
            }
        };
        let identity = Arc::new(OidcVerifier::new(oidc, Arc::new(https)));
        let descriptor = identity.descriptor();
        let caught_up = Arc::new(AtomicBool::new(feed.is_none()));
        let hosted = Arc::new(HostedCredentials {
            identity,
            members: members.clone(),
            clock,
            epoch,
            source: if feed.is_some() {
                MembershipSource::Feed
            } else {
                MembershipSource::Token
            },
            nudge: None,
            caught_up: caught_up.clone(),
        });
        Ok(Self {
            descriptor,
            verifier: Arc::new(EitherCredential { own, hosted }),
            feed,
            organization: settings.organization.clone(),
            members,
            epoch,
            caught_up,
        })
    }

    /// Follow the directory on the leader: poll once a second, and admit
    /// hosted sign-ins only after the first poll that found nothing new.
    pub(super) fn follow(&self, scheduler: &dyn Scheduler, clock: Arc<dyn Clock>) {
        let Some(feed) = self.feed.clone() else {
            return;
        };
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
                        nessa_timer::clock::sleep(POLL_INTERVAL).await;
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
