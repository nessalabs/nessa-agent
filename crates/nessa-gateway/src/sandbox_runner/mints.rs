use async_trait::async_trait;
use nessa_agent_launch::protocol::{MintAnswer, MintRefusal, MintRequest};
use nessa_protocol::sandbox_runner::{
    GitCredentialAnswer, GitCredentialMint, GitCredentialRefusal,
};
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
