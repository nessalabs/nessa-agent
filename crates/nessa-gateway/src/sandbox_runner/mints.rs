use async_trait::async_trait;
use nessa_agent_launch::protocol::{MintAnswer, MintRefusal, MintRequest};
use nessa_protocol::sandbox_runner::{
    GitCredentialAnswer, GitCredentialMint, GitCredentialRefusal, Secret,
};
use std::sync::Arc;

use crate::github::application::{wall_ms, GithubInstallationTokens};
use nessa_sandbox::application::{Admitted, AllowSet};

#[async_trait]
pub trait TurnTokenMinter: Send + Sync + 'static {
    async fn mint(&self, admitted: &Admitted, request: &MintRequest) -> MintAnswer;
}

#[async_trait]
pub trait GitCredentialSource: Send + Sync + 'static {
    async fn mint(
        &self,
        admitted: &Admitted,
        request: &GitCredentialMint,
        allow: &AllowSet,
    ) -> GitCredentialAnswer;
}

pub struct NoModelAccounts;

#[async_trait]
impl TurnTokenMinter for NoModelAccounts {
    async fn mint(&self, _admitted: &Admitted, request: &MintRequest) -> MintAnswer {
        MintAnswer::Refused {
            request: request.request.clone(),
            reason: MintRefusal::ModelAccountMissing,
        }
    }
}

pub struct NoGithubInstallations;

#[async_trait]
impl GitCredentialSource for NoGithubInstallations {
    async fn mint(
        &self,
        _admitted: &Admitted,
        request: &GitCredentialMint,
        _allow: &AllowSet,
    ) -> GitCredentialAnswer {
        GitCredentialAnswer::Refused {
            request: request.request.clone(),
            reason: GitCredentialRefusal::GithubUnavailable,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitConnectorRefusal {
    NoProfileConnector,
    Unavailable,
}

#[async_trait]
pub trait GitConnectors: Send + Sync + 'static {
    async fn installation(
        &self,
        conversation: &str,
        host: &str,
    ) -> Result<u64, GitConnectorRefusal>;
}

pub const GIT_USERNAME: &str = "x-access-token";
const ISSUE_ATTEMPTS: usize = 2;

pub struct TeamGitCredentials {
    connectors: Arc<dyn GitConnectors>,
    tokens: Arc<dyn GithubInstallationTokens>,
}

impl TeamGitCredentials {
    pub fn new(
        connectors: Arc<dyn GitConnectors>,
        tokens: Arc<dyn GithubInstallationTokens>,
    ) -> Self {
        Self { connectors, tokens }
    }
}

fn unavailable(request: &GitCredentialMint) -> GitCredentialAnswer {
    refused_with(request, GitConnectorRefusal::Unavailable)
}

fn refused_with(request: &GitCredentialMint, refusal: GitConnectorRefusal) -> GitCredentialAnswer {
    GitCredentialAnswer::Refused {
        request: request.request.clone(),
        reason: match refusal {
            GitConnectorRefusal::NoProfileConnector => GitCredentialRefusal::NoProfileConnector,
            GitConnectorRefusal::Unavailable => GitCredentialRefusal::GithubUnavailable,
        },
    }
}

#[async_trait]
impl GitCredentialSource for TeamGitCredentials {
    async fn mint(
        &self,
        admitted: &Admitted,
        request: &GitCredentialMint,
        _allow: &AllowSet,
    ) -> GitCredentialAnswer {
        let installation = match self
            .connectors
            .installation(&admitted.conversation, &request.host)
            .await
        {
            Ok(installation) => installation,
            Err(refusal) => return refused_with(request, refusal),
        };
        for _ in 0..ISSUE_ATTEMPTS {
            let Ok(issued) = self.tokens.token(installation).await else {
                return unavailable(request);
            };
            match self
                .connectors
                .installation(&admitted.conversation, &request.host)
                .await
            {
                Ok(still) if still != installation => {
                    return refused_with(request, GitConnectorRefusal::NoProfileConnector)
                }
                Ok(_) if wall_ms().is_some_and(|wall| issued.usable_at(wall)) => {
                    return GitCredentialAnswer::Issued {
                        request: request.request.clone(),
                        username: GIT_USERNAME.to_owned(),
                        password: Secret(issued.token.expose().to_owned()),
                        expires_at_ms: issued.expires_at_ms,
                    }
                }
                Ok(_) => {}
                Err(refusal) => return refused_with(request, refusal),
            }
        }
        unavailable(request)
    }
}
