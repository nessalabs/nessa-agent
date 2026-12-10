use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use crate::github::application::{wall_ms, GithubInstallationTokens};
use async_trait::async_trait;
use nessa_agent_launch::protocol::{
    MintAnswer, MintRefusal, MintRequest, TurnFactsRecord, TurnTokenClaims,
};
use nessa_agent_launch::spec::LaunchAgent;
use nessa_model_egress::application::TurnTokenMint;
use nessa_protocol::sandbox_runner::{
    GitCredentialAnswer, GitCredentialMint, GitCredentialRefusal, Secret,
};
use nessa_sandbox::application::{Admitted, AllowSet, ControllerTerm};

#[async_trait]
pub trait TurnTokenMinter: Send + Sync + 'static {
    async fn mint(
        &self,
        admitted: &Admitted,
        request: &MintRequest,
        term: &ControllerTerm,
    ) -> MintAnswer;
}

#[async_trait]
pub trait RunningTurnFacts: Send + Sync + 'static {
    async fn facts(&self, conversation: &str, execution: &str) -> Option<TurnFactsRecord>;
}

pub struct TeamTurnTokens {
    facts: Arc<dyn RunningTurnFacts>,
    mint: Arc<dyn TurnTokenMint>,
    ttl: Duration,
}

impl TeamTurnTokens {
    pub fn new(
        facts: Arc<dyn RunningTurnFacts>,
        mint: Arc<dyn TurnTokenMint>,
        ttl: Duration,
    ) -> Self {
        Self { facts, mint, ttl }
    }
}

pub fn turn_claims(
    facts: TurnFactsRecord,
    request: &MintRequest,
    deployment: &str,
    workload: String,
    exp: u64,
) -> Result<TurnTokenClaims, MintRefusal> {
    let provider = LaunchAgent::named(&facts.agent).map(LaunchAgent::provider);
    if provider != Some(request.provider) {
        return Err(MintRefusal::ModelAccountMissing);
    }
    Ok(TurnTokenClaims {
        deployment: deployment.to_owned(),
        org: facts.accounts.organization.clone(),
        conversation: request.conversation_id.clone(),
        turn: request.execution_id.clone(),
        store_incarnation: request.store_incarnation.clone(),
        run_epoch: request.run_epoch,
        initiator: facts.initiator,
        origin_kind: facts.origin_kind,
        owning_group: facts.owning_team,
        payer: facts.payer,
        accounts: facts.accounts,
        provider: request.provider,
        workload,
        prices: facts.prices,
        exp,
    })
}

#[async_trait]
impl TurnTokenMinter for TeamTurnTokens {
    async fn mint(
        &self,
        admitted: &Admitted,
        request: &MintRequest,
        term: &ControllerTerm,
    ) -> MintAnswer {
        let refused = |reason| MintAnswer::Refused {
            request: request.request.clone(),
            reason,
        };
        if request.run_epoch > term.epoch.get() {
            return refused(MintRefusal::EpochMismatch);
        }
        let Some(facts) = self
            .facts
            .facts(&request.conversation_id, &request.execution_id)
            .await
        else {
            return refused(MintRefusal::RunNotLive);
        };
        let now = nessa_timer::clock::wall_now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let exp = u64::try_from((now + self.ttl).as_millis()).unwrap_or(u64::MAX);
        let claims = match turn_claims(
            facts,
            request,
            term.deployment.as_str(),
            admitted.key.workload_name(&term.deployment),
            exp,
        ) {
            Ok(claims) => claims,
            Err(reason) => return refused(reason),
        };
        match self.mint.mint(&claims) {
            Ok(token) => MintAnswer::Issued {
                request: request.request.clone(),
                token,
                expires_at_ms: exp,
            },
            Err(error) => {
                tracing::warn!(%error, conversation = %request.conversation_id, "a turn token could not be minted");
                refused(MintRefusal::RunNotLive)
            }
        }
    }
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
    async fn mint(
        &self,
        _admitted: &Admitted,
        request: &MintRequest,
        _term: &ControllerTerm,
    ) -> MintAnswer {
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
