use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_github::application::InstallationFacts;
use nessa_github::domain::AccessToken;
use nessa_github_access::{GithubInstallationTokens, InstallationFailure, IssuedInstallationToken};

use super::{
    GitConnectorRefusal, GitConnectors, GitCredentialSource, TeamGitCredentials, GIT_USERNAME,
};
use nessa_protocol::sandbox_runner::{
    GitCredentialAnswer, GitCredentialMint, GitCredentialRefusal,
};
use nessa_sandbox::application::{Admitted, AllowSet};
use std::collections::VecDeque;

struct Handed(Mutex<VecDeque<Result<IssuedInstallationToken, InstallationFailure>>>);

#[async_trait]
impl GithubInstallationTokens for Handed {
    async fn token(
        &self,
        installation: u64,
    ) -> Result<IssuedInstallationToken, InstallationFailure> {
        assert_eq!(installation, 42);
        self.0.lock().unwrap().pop_front().expect("a token")
    }

    async fn installation(
        &self,
        _installation: u64,
    ) -> Result<InstallationFacts, InstallationFailure> {
        Err(InstallationFailure::Unavailable)
    }

    fn forget(&self, _installation: u64) {}
}

struct Connectors(Mutex<VecDeque<Result<u64, GitConnectorRefusal>>>);

#[async_trait]
impl GitConnectors for Connectors {
    async fn installation(
        &self,
        conversation: &str,
        host: &str,
    ) -> Result<u64, GitConnectorRefusal> {
        assert_eq!((conversation, host), ("conv_1", "github.com"));
        self.0.lock().unwrap().pop_front().expect("an answer")
    }
}

fn admitted() -> Admitted {
    Admitted {
        key: nessa_sandbox::InstanceKey {
            sandbox: nessa_sandbox::SandboxId::for_conversation(
                "0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5",
            )
            .unwrap(),
            store: nessa_deployment::StoreIncarnation::from_bytes([0x5a; 16]),
            generation: nessa_sandbox::Generation::new(3).unwrap(),
        },
        instance: nessa_sandbox::InstanceNonce([9; 16]),
        conversation: "conv_1".into(),
    }
}

async fn mint(
    answers: Vec<Result<u64, GitConnectorRefusal>>,
    token: Result<IssuedInstallationToken, InstallationFailure>,
    admitted: &Admitted,
) -> GitCredentialAnswer {
    let credentials = TeamGitCredentials::new(
        Arc::new(Connectors(Mutex::new(answers.into()))),
        Arc::new(Handed(Mutex::new([token].into()))),
    );
    credentials
        .mint(
            admitted,
            &GitCredentialMint {
                request: "r1".into(),
                run: None,
                cmd_epoch: 1,
                conversation: "conv_1".into(),
                host: "github.com".into(),
            },
            &AllowSet::default(),
        )
        .await
}

fn refused(answer: &GitCredentialAnswer) -> Option<GitCredentialRefusal> {
    match answer {
        GitCredentialAnswer::Refused { reason, .. } => Some(*reason),
        GitCredentialAnswer::Issued { .. } => None,
    }
}

#[tokio::test]
async fn spec_conn_011_a_credential_is_asked_for_before_and_after_the_mint() {
    let admitted = admitted();
    let issued = mint(vec![Ok(42), Ok(42)], Ok(handed("ghs_42_1", 60)), &admitted).await;
    match issued {
        GitCredentialAnswer::Issued {
            username, password, ..
        } => {
            assert_eq!(username, GIT_USERNAME);
            assert_eq!(password.0, "ghs_42_1");
        }
        refused => panic!("{refused:?}"),
    }
    let before = mint(
        vec![Err(GitConnectorRefusal::NoProfileConnector)],
        Ok(handed("ghs_42_1", 60)),
        &admitted,
    )
    .await;
    assert_eq!(
        refused(&before),
        Some(GitCredentialRefusal::NoProfileConnector)
    );
    let detached = mint(
        vec![Ok(42), Err(GitConnectorRefusal::NoProfileConnector)],
        Ok(handed("ghs_42_1", 60)),
        &admitted,
    )
    .await;
    assert_eq!(
        refused(&detached),
        Some(GitCredentialRefusal::NoProfileConnector)
    );
    let moved = mint(vec![Ok(42), Ok(43)], Ok(handed("ghs_42_1", 60)), &admitted).await;
    assert_eq!(
        refused(&moved),
        Some(GitCredentialRefusal::NoProfileConnector)
    );
    let unregistered = mint(
        vec![Ok(42)],
        Err(InstallationFailure::NotRegistered),
        &admitted,
    )
    .await;
    assert_eq!(
        refused(&unregistered),
        Some(GitCredentialRefusal::GithubUnavailable)
    );
}

fn handed(token: &str, minutes_left: u64) -> IssuedInstallationToken {
    IssuedInstallationToken {
        token: AccessToken::new(token.to_owned()).unwrap(),
        expires_at_ms: nessa_github_access::wall_ms().unwrap() + minutes_left * 60_000,
    }
}

#[tokio::test]
async fn spec_conn_009_a_token_short_of_its_margin_at_handout_is_taken_again() {
    let admitted = admitted();
    let ask = |tokens: Vec<IssuedInstallationToken>,
               answers: Vec<Result<u64, GitConnectorRefusal>>| {
        let admitted = admitted.clone();
        async move {
            TeamGitCredentials::new(
                Arc::new(Connectors(Mutex::new(answers.into()))),
                Arc::new(Handed(Mutex::new(tokens.into_iter().map(Ok).collect()))),
            )
            .mint(
                &admitted,
                &GitCredentialMint {
                    request: "r1".into(),
                    run: None,
                    cmd_epoch: 1,
                    conversation: "conv_1".into(),
                    host: "github.com".into(),
                },
                &AllowSet::default(),
            )
            .await
        }
    };
    let renewed = ask(
        vec![handed("ghs_short", 4), handed("ghs_fresh", 60)],
        vec![Ok(42), Ok(42), Ok(42)],
    )
    .await;
    match renewed {
        GitCredentialAnswer::Issued { password, .. } => assert_eq!(password.0, "ghs_fresh"),
        refused => panic!("{refused:?}"),
    }
    let stale = ask(
        vec![handed("ghs_short", 4), handed("ghs_short", 4)],
        vec![Ok(42), Ok(42), Ok(42)],
    )
    .await;
    assert_eq!(
        refused(&stale),
        Some(GitCredentialRefusal::GithubUnavailable)
    );
}
