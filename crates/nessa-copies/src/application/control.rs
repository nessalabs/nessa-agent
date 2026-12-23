use super::copies::Copies;
use super::engine::{artifacts_failed, asked_text, storage_failed, Session, SETTINGS};
use super::sealing::digest_of;
use super::{CopiesStatus, StatusProblem};
use crate::domain::{
    ByPerson, Id, KeyProblem, LeaveOut, Phase, Refused, SignedIn, SourceProblem, StoreProblem,
};
use nessa_sync::publishing::application::{Ask, Left, Why};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeProblem {
    VaultLocked,
    NotConnected,
    AccountKeyMissing,
    CloudUnavailable,
    ArtifactNotFound,
    NotCopyable,
    RequestReused,
    StorageUnavailable,
}

impl From<StoreProblem> for ChangeProblem {
    fn from(problem: StoreProblem) -> Self {
        match problem {
            StoreProblem::RequestReused => Self::RequestReused,
            StoreProblem::Moved => Self::StorageUnavailable,
            StoreProblem::Unavailable(detail) | StoreProblem::Corrupt(detail) => {
                storage_failed(&detail);
                Self::StorageUnavailable
            }
        }
    }
}

impl From<SourceProblem> for ChangeProblem {
    fn from(problem: SourceProblem) -> Self {
        match problem {
            SourceProblem::Gone => Self::ArtifactNotFound,
            SourceProblem::Unavailable(detail) => {
                artifacts_failed(&detail);
                Self::StorageUnavailable
            }
        }
    }
}

impl From<KeyProblem> for ChangeProblem {
    fn from(problem: KeyProblem) -> Self {
        match problem {
            KeyProblem::VaultLocked => Self::VaultLocked,
            KeyProblem::NotSignedIn => Self::NotConnected,
            KeyProblem::Missing => Self::AccountKeyMissing,
            KeyProblem::StorageUnavailable => Self::StorageUnavailable,
            KeyProblem::Changing
            | KeyProblem::Unavailable
            | KeyProblem::SlowDown { .. }
            | KeyProblem::NotFound
            | KeyProblem::NotTrusted => Self::CloudUnavailable,
        }
    }
}

impl From<Why> for ChangeProblem {
    fn from(why: Why) -> Self {
        match why {
            Why::SignIn => Self::NotConnected,
            Why::Storage | Why::Host("storage_unavailable") => Self::StorageUnavailable,
            Why::Host("vault_locked") => Self::VaultLocked,
            Why::Host("account_key_missing") => Self::AccountKeyMissing,
            Why::RequestReused => Self::RequestReused,
            Why::Shelf
            | Why::Host(_)
            | Why::Item(_)
            | Why::Full
            | Why::Changed
            | Why::OtherAccount
            | Why::Untrusted => Self::CloudUnavailable,
        }
    }
}

impl ChangeProblem {
    #[must_use]
    pub fn cause(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::NotConnected => "not_connected",
            Self::AccountKeyMissing => "account_key_missing",
            Self::CloudUnavailable => "cloud_unavailable",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::NotCopyable => "not_copyable",
            Self::RequestReused => "request_conflict",
            Self::StorageUnavailable => "storage_unavailable",
        }
    }
}

fn remembered_as(request: &str) -> Result<Id, ChangeProblem> {
    Id::new(digest_of(request.as_bytes())).map_err(|_| ChangeProblem::StorageUnavailable)
}

impl Copies {
    pub async fn set(
        &self,
        by: ByPerson,
        request: &str,
        on: bool,
    ) -> Result<CopiesStatus, ChangeProblem> {
        let request = remembered_as(request)?;
        let phase = if on {
            self.publisher.turn_on(&by, &request, &by.principal).await
        } else {
            self.publisher.turn_off(&by, &request).await
        };
        match phase {
            Ok(phase) => self.counted(phase).await,
            Err(_) if self.is_signed_in_as_another(&by).await => Err(ChangeProblem::NotConnected),
            Err(why) => Err(why.into()),
        }
    }

    async fn is_signed_in_as_another(&self, by: &ByPerson) -> bool {
        let now = self.ports.signed_in().await;
        matches!(now, Ok(Some(now)) if !by.may_ask_for(&now.account))
    }

    pub async fn set_artifact(
        &self,
        by: ByPerson,
        request: &str,
        artifact: &str,
        copy: bool,
    ) -> Result<CopiesStatus, ChangeProblem> {
        let mut account = by.account.clone();
        let answer = self
            .include(&by, request, artifact, copy, &mut account)
            .await;
        let problem = match answer {
            Ok(phase) => return self.counted(phase).await,
            Err(problem) => problem,
        };
        let asked = Self::asked_to_include(copy);
        let artifact = Some(artifact.to_owned());
        self.refused(by, account, artifact, asked, problem.cause())
            .await;
        Err(problem)
    }

    #[must_use]
    pub fn asked_to_turn(on: bool) -> &'static str {
        asked_text(if on { Ask::TurnOn } else { Ask::TurnOff })
    }

    #[must_use]
    pub fn asked_to_include(copy: bool) -> &'static str {
        if copy {
            "copy"
        } else {
            "leave_out"
        }
    }

    pub async fn refused(
        &self,
        by: ByPerson,
        account: Option<String>,
        artifact: Option<String>,
        asked: &'static str,
        cause: &'static str,
    ) {
        let refused = Refused {
            account,
            artifact,
            asked: Some(asked),
            by: Some(by),
            cause,
            at_ms: self.now_ms(),
        };
        if let Err(unwritten) = self.ports.store.refused(refused).await {
            tracing::warn!(
                ?unwritten,
                cause,
                "cloud copies: a refusal was not recorded"
            );
        }
    }

    async fn counted(&self, phase: Phase) -> Result<CopiesStatus, ChangeProblem> {
        let counted: Result<_, StatusProblem> = self.status().await;
        Ok(counted.unwrap_or_else(|_| self.uncounted(phase)))
    }

    async fn include(
        &self,
        by: &ByPerson,
        request: &str,
        artifact: &str,
        copy: bool,
        account: &mut Option<String>,
    ) -> Result<Phase, ChangeProblem> {
        let pass = self.publisher.pass()?;
        let signed_in = self.ports.signed_in().await?;
        let signed_in = signed_in.ok_or(ChangeProblem::NotConnected)?;
        if !by.may_ask_for(&signed_in.account) {
            return Err(ChangeProblem::NotConnected);
        }
        *account = Some(signed_in.account.clone());
        let request = remembered_as(request)?;
        let wish = LeaveOut {
            account: Id::new(&signed_in.account).map_err(|_| ChangeProblem::StorageUnavailable)?,
            artifact: Id::new(artifact).map_err(|_| ChangeProblem::ArtifactNotFound)?,
            left_out: !copy,
            by: by.clone(),
            request: request.as_str().to_owned(),
            at_ms: self.now_ms(),
        };
        let store = &self.ports.store;
        let standings = store.standings().await?;
        let standing = standings.iter().find(|one| *one.account() == wish.account);
        let phase = standing.map_or(Phase::Off, |one| one.standing.phase);
        if store
            .was_asked(by, request.as_str(), &wish.receipt())
            .await?
        {
            return Ok(phase);
        }
        self.ports
            .source
            .change_of(&by.principal, artifact)
            .await?
            .ok_or(ChangeProblem::ArtifactNotFound)?;
        if standing.is_some_and(|one| one.copies_for_another(&by.principal)) {
            return Err(ChangeProblem::NotCopyable);
        }
        let _deciding = self.publisher.decide(pass).await?;
        store.leave_out(wish).await?;
        self.artifacts_changed();
        Ok(phase)
    }

    pub async fn departing(&self, signed_in: &SignedIn, by: ByPerson) {
        let Some(session) = Session::new(signed_in.clone()) else {
            return;
        };
        let _departure = self.departure();
        let (left, _) = tokio::join!(
            self.publisher.leave(&session, Some(&by)),
            nessa_timer::clock::timeout(SETTINGS.leaving, self.ports.keys.all_ended()),
        );
        if let Left::Owed(why) = left {
            tracing::warn!(?why, "cloud copies: the stop stays owed");
        }
    }
}
