use super::door::Pass;
use super::follower::Copies;
use super::halt::{artifacts_failed, storage_failed, Halt, Waiting};
use super::CopiesStatus;
use crate::domain::{
    By, ByPerson, Cause, CopyNote, CopyRequest, FactsChange, KeyProblem, Refused, SignedIn,
    SourceProblem, StoreProblem,
};
use nessa_copies_core::standing::Phase;
use std::time::Duration;

const LEAVING_LASTS: Duration = Duration::from_secs(10);
const ONE_TRY_LASTS: Duration = Duration::from_millis(2_500);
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
            Halt::Leaving => Self::NotConnected,
            Halt::Interrupted
            | Halt::Moved
            | Halt::CopiesStopped
            | Halt::Again
            | Halt::Full
            | Halt::Artifact(_) => Self::CloudUnavailable,
        }
    }
}

impl ChangeProblem {
    fn cause(self) -> &'static str {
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

struct Asked<'a> {
    by: &'a ByPerson,
    request: &'a str,
    artifact: Option<&'a str>,
    what: &'static str,
}

struct Nudge<'a> {
    copies: &'a Copies,
    drops_work: bool,
}

impl Drop for Nudge<'_> {
    fn drop(&mut self) {
        if self.drops_work {
            self.copies.door.interrupt();
        }
        self.copies.wake();
    }
}

impl Copies {
    pub async fn set(
        &self,
        by: ByPerson,
        request: &str,
        on: bool,
    ) -> Result<CopiesStatus, ChangeProblem> {
        let asked = Asked {
            by: &by,
            request,
            artifact: None,
            what: if on { "on" } else { "off" },
        };
        let mut account = None;
        let answer = self.turn(&asked, on, &mut account).await;
        self.answered(&asked, account, answer).await
    }

    pub async fn set_artifact(
        &self,
        by: ByPerson,
        request: &str,
        artifact: &str,
        copy: bool,
    ) -> Result<CopiesStatus, ChangeProblem> {
        let asked = Asked {
            by: &by,
            request,
            artifact: Some(artifact),
            what: if copy { "copy" } else { "leave_out" },
        };
        let mut account = None;
        let answer = self.include(&asked, artifact, copy, &mut account).await;
        self.answered(&asked, account, answer).await
    }

    async fn answered(
        &self,
        asked: &Asked<'_>,
        account: Option<String>,
        answer: Result<Phase, ChangeProblem>,
    ) -> Result<CopiesStatus, ChangeProblem> {
        let problem = match answer {
            Ok(phase) => {
                let counted = self.status().await;
                return Ok(counted.unwrap_or_else(|_| self.uncounted(phase)));
            }
            Err(problem) => problem,
        };
        let refused = Refused {
            account,
            artifact: asked.artifact.map(str::to_owned),
            asked: Some(asked.what),
            note: self.note(
                By::Person(asked.by.clone()),
                Cause::Refused(problem.cause()),
            ),
        };
        if let Err(unwritten) = self.ports.store.refused(refused).await {
            tracing::warn!(
                ?unwritten,
                ?problem,
                "cloud copies: a refusal was not recorded"
            );
        }
        Err(problem)
    }

    async fn turn(
        &self,
        asked: &Asked<'_>,
        on: bool,
        account: &mut Option<String>,
    ) -> Result<Phase, ChangeProblem> {
        let pass = self.door.pass()?;
        let _nudge = Nudge {
            copies: self,
            drops_work: !on,
        };
        let signed_in = self.signed_in().await?;
        *account = Some(signed_in.account.clone());
        self.write_sign_outs().await?;
        let request = CopyRequest {
            principal: asked.by.principal.clone(),
            request: asked.request.to_owned(),
            what: format!("{} {}", signed_in.account, asked.what),
        };
        if self.ports.store.was_asked(&request).await? {
            return Ok(self.standing_of(&signed_in.account).await?.standing.phase);
        }
        if on {
            self.ports.keys.ready().await?;
            let person = &asked.by.principal;
            self.ports.source.owned(person, None, 1).await?;
            self.finish_stopping(&signed_in).await?;
        }
        self.decide(pass, &signed_in, asked.by.clone(), request, on)
            .await
    }

    async fn include(
        &self,
        asked: &Asked<'_>,
        artifact: &str,
        copy: bool,
        account: &mut Option<String>,
    ) -> Result<Phase, ChangeProblem> {
        let pass = self.door.pass()?;
        let signed_in = self.signed_in().await?;
        *account = Some(signed_in.account.clone());
        let request = CopyRequest {
            principal: asked.by.principal.clone(),
            request: asked.request.to_owned(),
            what: format!("{} {artifact} {}", signed_in.account, asked.what),
        };
        let standing = self.standing_of(&signed_in.account).await?;
        let phase = standing.standing.phase;
        if self.ports.store.was_asked(&request).await? {
            return Ok(phase);
        }
        self.ports
            .source
            .change_of(&asked.by.principal, artifact)
            .await?
            .ok_or(ChangeProblem::ArtifactNotFound)?;
        if standing.copies_for_another(&asked.by.principal) {
            return Err(ChangeProblem::NotCopyable);
        }
        let _deciding = self.door.decide(pass).await?;
        let note = self.note(By::Person(asked.by.clone()), Cause::Asked);
        self.ports
            .store
            .leave_out(&signed_in.account, artifact, !copy, note, request)
            .await?;
        self.artifacts_changed();
        Ok(phase)
    }

    pub async fn departing(&self, signed_in: &SignedIn, by: ByPerson) {
        let _departure = self.door.shut();
        let note = self.note(By::Person(by), Cause::SignedOut);
        self.memory()
            .signed_out
            .push((signed_in.account.clone(), note));
        let (left, _) = tokio::join!(
            nessa_timer::clock::timeout(LEAVING_LASTS, self.leave(signed_in)),
            nessa_timer::clock::timeout(LEAVING_LASTS, self.ports.keys.all_ended()),
        );
        match left {
            Ok(Ok(())) => {}
            Ok(Err(halt)) => tracing::warn!(?halt, "cloud copies: the stop stays owed"),
            Err(_) => tracing::warn!("cloud copies: the stop took too long and stays owed"),
        }
    }

    pub(super) async fn write_sign_outs(&self) -> Result<(), Halt> {
        loop {
            let first = self.memory().signed_out.first().cloned();
            let Some(first) = first else {
                return Ok(());
            };
            self.write_sign_out(&first.0, &first.1).await?;
            self.memory().signed_out.retain(|one| *one != first);
        }
    }

    async fn write_sign_out(&self, account: &str, note: &CopyNote) -> Result<(), Halt> {
        for _ in 0..MOST_RACES {
            let standing = self.standing_of(account).await?;
            let Some(to) = standing.standing.turned_off() else {
                return Ok(());
            };
            match self
                .change(&standing, to, FactsChange::Keep, note.clone(), None)
                .await
            {
                Err(Halt::Moved) => {}
                done => return done.map(drop),
            }
        }
        Err(Halt::Moved)
    }

    async fn leave(&self, signed_in: &SignedIn) -> Result<(), Halt> {
        self.door.last_decision().await;
        let mut halt = Halt::Again;
        for tried in 1..=LEAVING_TRIES {
            let stop = async {
                self.write_sign_outs().await?;
                self.stop_now(signed_in).await
            };
            match nessa_timer::clock::timeout(ONE_TRY_LASTS, stop).await {
                Ok(Ok(())) => return Ok(()),
                Ok(Err(failed)) => halt = failed,
                Err(_) => halt = Halt::wait(Waiting::Cloud),
            }
            if tried < LEAVING_TRIES {
                nessa_timer::clock::sleep(BETWEEN_TRIES).await;
            }
        }
        let standing = self.standing_of(&signed_in.account).await?;
        self.step_failed(&standing, halt.cause()).await?;
        Err(halt)
    }

    async fn stop_now(&self, signed_in: &SignedIn) -> Result<(), Halt> {
        for _ in 0..MOST_STOP_STEPS {
            let standing = self.standing_of(&signed_in.account).await?;
            if standing.standing.phase != Phase::Stopping {
                return Ok(());
            }
            let step = standing.standing.next(true, self.now_ms());
            let turn = self.door.turn().await;
            match self.stand(&turn, signed_in, &standing, step).await {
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
        let stop = self.door.until_shut(self.stop_now(signed_in));
        nessa_timer::clock::timeout(LEAVING_LASTS, stop)
            .await
            .map_err(|_| ChangeProblem::CloudUnavailable)??;
        Ok(())
    }

    async fn signed_in(&self) -> Result<SignedIn, ChangeProblem> {
        let signed_in = self.ports.signed_in().await?;
        signed_in.ok_or(ChangeProblem::NotConnected)
    }

    async fn decide(
        &self,
        pass: Pass,
        signed_in: &SignedIn,
        by: ByPerson,
        request: CopyRequest,
        on: bool,
    ) -> Result<Phase, ChangeProblem> {
        for _ in 0..MOST_RACES {
            let _deciding = self.door.decide(pass).await?;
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
                Ok(_) => return Ok(to.phase),
                Err(Halt::Moved) => {
                    if self.ports.store.was_asked(&request).await? {
                        return Ok(to.phase);
                    }
                }
                Err(halt) => return Err(halt.into()),
            }
        }
        Err(ChangeProblem::StorageUnavailable)
    }
}
