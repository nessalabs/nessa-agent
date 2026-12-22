use super::follower::Copies;
use super::halt::{Halt, Waiting};
use super::{CopiesStatus, StatusProblem};
use crate::domain::{
    By, ByPerson, Cause, CopyRequest, FactsChange, KeyProblem, SignedIn, SourceProblem,
    StoreProblem,
};
use nessa_copies_core::standing::Phase;
use std::time::Duration;

const LEAVING_LASTS: Duration = Duration::from_secs(10);
const ONE_TRY_LASTS: Duration = Duration::from_secs(3);
const LEAVING_TRIES: usize = 3;
const BETWEEN_TRIES: Duration = Duration::from_millis(500);
const MOST_RACES: usize = 8;
const MOST_STOP_STEPS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeProblem {
    VaultLocked,
    NotConnected,
    AccountKeyMissing,
    CloudUnavailable,
    ArtifactNotFound,
    RequestReused,
    StorageUnavailable,
}

impl From<StoreProblem> for ChangeProblem {
    fn from(problem: StoreProblem) -> Self {
        match problem {
            StoreProblem::RequestReused => Self::RequestReused,
            StoreProblem::Moved | StoreProblem::Unavailable(_) | StoreProblem::Corrupt(_) => {
                Self::StorageUnavailable
            }
        }
    }
}

impl From<SourceProblem> for ChangeProblem {
    fn from(problem: SourceProblem) -> Self {
        match problem {
            SourceProblem::Gone => Self::ArtifactNotFound,
            SourceProblem::Unavailable(_) => Self::StorageUnavailable,
        }
    }
}

impl From<KeyProblem> for ChangeProblem {
    fn from(problem: KeyProblem) -> Self {
        match problem {
            KeyProblem::VaultLocked => Self::VaultLocked,
            KeyProblem::NotSignedIn => Self::NotConnected,
            KeyProblem::Missing => Self::AccountKeyMissing,
            KeyProblem::Changing
            | KeyProblem::Unavailable
            | KeyProblem::NotFound
            | KeyProblem::NotTrusted => Self::CloudUnavailable,
        }
    }
}

impl From<Halt> for ChangeProblem {
    fn from(halt: Halt) -> Self {
        match halt {
            Halt::Wait { on, .. } => match on {
                Waiting::VaultLocked => Self::VaultLocked,
                Waiting::KeyMissing => Self::AccountKeyMissing,
                Waiting::SignIn => Self::NotConnected,
                Waiting::Storage => Self::StorageUnavailable,
                Waiting::Cloud => Self::CloudUnavailable,
            },
            Halt::Interrupted
            | Halt::Moved
            | Halt::CopiesStopped
            | Halt::Again
            | Halt::Full
            | Halt::Artifact(_) => Self::CloudUnavailable,
        }
    }
}

impl From<StatusProblem> for ChangeProblem {
    fn from(problem: StatusProblem) -> Self {
        match problem {
            StatusProblem::VaultLocked => Self::VaultLocked,
            StatusProblem::StorageUnavailable => Self::StorageUnavailable,
        }
    }
}

impl Copies {
    pub async fn set(
        &self,
        by: ByPerson,
        request: &str,
        on: bool,
    ) -> Result<CopiesStatus, ChangeProblem> {
        let signed_in = self.signed_in().await?;
        let request = CopyRequest {
            principal: by.principal.clone(),
            request: request.to_owned(),
            what: format!("{} {}", signed_in.account, if on { "on" } else { "off" }),
        };
        if !self.ports.store.was_asked(&request).await? {
            if on {
                self.ports.keys.ready().await?;
                self.finish_stopping(&signed_in).await?;
            }
            self.turn(&signed_in, by, request, on).await?;
        }
        Ok(self.status().await?)
    }

    pub async fn set_artifact(
        &self,
        by: ByPerson,
        request: &str,
        artifact: &str,
        copy: bool,
    ) -> Result<CopiesStatus, ChangeProblem> {
        let signed_in = self.signed_in().await?;
        let what = if copy { "copy" } else { "leave_out" };
        let request = CopyRequest {
            principal: by.principal.clone(),
            request: request.to_owned(),
            what: format!("{} {artifact} {what}", signed_in.account),
        };
        if !self.ports.store.was_asked(&request).await? {
            self.ports
                .source
                .change_of(&by.principal, artifact)
                .await?
                .ok_or(ChangeProblem::ArtifactNotFound)?;
            let note = self.note(By::Person(by), Cause::Asked);
            self.ports
                .store
                .leave_out(&signed_in.account, artifact, !copy, note, request)
                .await?;
            self.artifacts_changed();
        }
        Ok(self.status().await?)
    }

    pub async fn departing(&self, signed_in: &SignedIn, by: ByPerson) {
        let leaving = self.leave(signed_in, by);
        match nessa_timer::clock::timeout(LEAVING_LASTS, leaving).await {
            Ok(Ok(())) => {}
            Ok(Err(halt)) => tracing::warn!(?halt, "cloud copies: the stop stays owed"),
            Err(_) => tracing::warn!("cloud copies: the stop took too long and stays owed"),
        }
    }

    async fn leave(&self, signed_in: &SignedIn, by: ByPerson) -> Result<(), Halt> {
        for _ in 0..MOST_RACES {
            let standing = self.standing_of(&signed_in.account).await?;
            let Some(to) = standing.standing.turned_off() else {
                break;
            };
            let note = self.note(By::Person(by.clone()), Cause::SignedOut);
            match self
                .change(&standing, to, FactsChange::Keep, note, None)
                .await
            {
                Ok(_) => break,
                Err(Halt::Moved) => {}
                Err(halt) => {
                    self.interrupt();
                    return Err(halt);
                }
            }
        }
        self.interrupt();
        for tried in 1..=LEAVING_TRIES {
            let stop = self.stop_now(signed_in);
            match nessa_timer::clock::timeout(ONE_TRY_LASTS, stop).await {
                Ok(Ok(())) => return Ok(()),
                Ok(Err(halt)) if tried == LEAVING_TRIES => return Err(halt),
                Ok(Err(_)) | Err(_) => {}
            }
            nessa_timer::clock::sleep(BETWEEN_TRIES).await;
        }
        Err(Halt::Again)
    }

    async fn stop_now(&self, signed_in: &SignedIn) -> Result<(), Halt> {
        for _ in 0..MOST_STOP_STEPS {
            let standing = self.standing_of(&signed_in.account).await?;
            if standing.standing.phase != Phase::Stopping {
                return Ok(());
            }
            let step = standing.standing.next(true, self.now_ms());
            match self.stand(signed_in, &standing, step).await {
                Ok(()) | Err(Halt::Moved) => {}
                Err(halt) => return Err(halt),
            }
        }
        Err(Halt::Again)
    }

    async fn finish_stopping(&self, signed_in: &SignedIn) -> Result<(), ChangeProblem> {
        let standing = self.standing_of(&signed_in.account).await?;
        if standing.standing.phase != Phase::Stopping {
            return Ok(());
        }
        nessa_timer::clock::timeout(LEAVING_LASTS, self.stop_now(signed_in))
            .await
            .map_err(|_| ChangeProblem::CloudUnavailable)??;
        Ok(())
    }

    async fn signed_in(&self) -> Result<SignedIn, ChangeProblem> {
        let signed_in = self.ports.sign_ins.current().await?;
        signed_in.ok_or(ChangeProblem::NotConnected)
    }

    async fn turn(
        &self,
        signed_in: &SignedIn,
        by: ByPerson,
        request: CopyRequest,
        on: bool,
    ) -> Result<(), ChangeProblem> {
        for _ in 0..MOST_RACES {
            let mut standing = self.standing_of(&signed_in.account).await?;
            let to = if on {
                standing.standing.turned_on(self.now_ms())
            } else {
                standing.standing.turned_off()
            };
            if on && to.is_some() {
                standing.person = by.principal.clone();
            }
            let note = self.note(By::Person(by.clone()), Cause::Asked);
            let to = to.unwrap_or(standing.standing);
            match self
                .change(
                    &standing,
                    to,
                    FactsChange::Keep,
                    note,
                    Some(request.clone()),
                )
                .await
            {
                Ok(_) => {
                    if !on {
                        self.interrupt();
                    }
                    self.wake();
                    return Ok(());
                }
                Err(Halt::Moved) => {
                    if self.ports.store.was_asked(&request).await? {
                        return Ok(());
                    }
                }
                Err(halt) => return Err(halt.into()),
            }
        }
        Err(ChangeProblem::StorageUnavailable)
    }
}
