use super::both_sides::Sides;
use super::copies::Copies;
use super::engine::{artifacts_failed, storage_failed};
use crate::domain::{
    AccountStanding, Fact, Id, KeyProblem, Phase, SourceProblem, StoreProblem, There, Trouble,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopiesState {
    Off,
    Starting,
    Copying,
    UpToDate,
    Waiting,
    Full,
    Stopping,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtifactCopyState {
    Off,
    OnlyHere,
    Waiting,
    Copied,
    Failed,
    NotCopyable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CopiesStatus {
    pub state: CopiesState,
    pub waiting: u64,
    pub copied: u64,
    pub only_here: u64,
    pub failed: u64,
    pub last_copied_at_ms: Option<u64>,
}

impl CopiesStatus {
    const OFF: Self = Self {
        state: CopiesState::Off,
        waiting: 0,
        copied: 0,
        only_here: 0,
        failed: 0,
        last_copied_at_ms: None,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusProblem {
    VaultLocked,
    StorageUnavailable,
}

impl From<KeyProblem> for StatusProblem {
    fn from(problem: KeyProblem) -> Self {
        match problem {
            KeyProblem::VaultLocked => Self::VaultLocked,
            KeyProblem::Missing
            | KeyProblem::NotSignedIn
            | KeyProblem::Changing
            | KeyProblem::Unavailable
            | KeyProblem::SlowDown { .. }
            | KeyProblem::StorageUnavailable
            | KeyProblem::NotFound
            | KeyProblem::NotTrusted => Self::StorageUnavailable,
        }
    }
}

impl From<StoreProblem> for StatusProblem {
    fn from(problem: StoreProblem) -> Self {
        if let StoreProblem::Unavailable(detail) | StoreProblem::Corrupt(detail) = &problem {
            storage_failed(detail);
        }
        Self::StorageUnavailable
    }
}

impl From<SourceProblem> for StatusProblem {
    fn from(problem: SourceProblem) -> Self {
        if let SourceProblem::Unavailable(detail) = &problem {
            artifacts_failed(detail);
        }
        Self::StorageUnavailable
    }
}

fn state_of(fact: &Fact, change: u64) -> ArtifactCopyState {
    if fact.says == Some(change) {
        return ArtifactCopyState::Copied;
    }
    match fact.trouble {
        Some(Trouble::Failed { change: tried }) if tried == change => ArtifactCopyState::Failed,
        _ => ArtifactCopyState::Waiting,
    }
}

impl Copies {
    async fn current_standing(&self) -> Result<Option<AccountStanding>, StatusProblem> {
        let signed_in = self.ports.signed_in().await;
        let Some(signed_in) = signed_in? else {
            return Ok(None);
        };
        let standings = self.ports.store.standings().await?;
        Ok(standings
            .into_iter()
            .find(|one| one.account().as_str() == signed_in.account))
    }

    pub(super) fn uncounted(&self, phase: Phase) -> CopiesStatus {
        let state = match phase {
            Phase::Off => CopiesState::Off,
            Phase::Starting if self.publisher.waiting().is_some() => CopiesState::Waiting,
            Phase::Starting => CopiesState::Starting,
            Phase::Stopping => CopiesState::Stopping,
            Phase::On => CopiesState::UpToDate,
        };
        CopiesStatus {
            state,
            ..CopiesStatus::OFF
        }
    }

    pub async fn status(&self) -> Result<CopiesStatus, StatusProblem> {
        let Some(standing) = self.current_standing().await? else {
            return Ok(CopiesStatus::OFF);
        };
        let mut status = CopiesStatus {
            last_copied_at_ms: standing.last_copied_at_ms,
            ..self.uncounted(standing.standing.phase)
        };
        if status.state == CopiesState::Off {
            return Ok(CopiesStatus::OFF);
        }
        let mut full = false;
        let mut leaving = false;
        let mut after: Option<String> = None;
        loop {
            let page = self
                .both_sides::<StatusProblem>(&standing, after.as_deref())
                .await?;
            for Sides { change, kept } in page.sides.into_values() {
                let is_left_out = kept.as_ref().is_some_and(|kept| kept.left_out);
                let fact = kept.map(|kept| kept.item.fact).unwrap_or_default();
                let may_be_there = fact.there != There::No;
                let Some(change) = change else {
                    leaving |= may_be_there;
                    continue;
                };
                if is_left_out {
                    leaving |= may_be_there;
                    status.only_here += 1;
                    continue;
                }
                let tried = Some(Trouble::Full { change });
                full |= fact.trouble == tried && fact.says != Some(change);
                match state_of(&fact, change) {
                    ArtifactCopyState::Copied => status.copied += 1,
                    ArtifactCopyState::Failed | ArtifactCopyState::NotCopyable => {
                        status.failed += 1;
                    }
                    ArtifactCopyState::Waiting
                    | ArtifactCopyState::Off
                    | ArtifactCopyState::OnlyHere => status.waiting += 1,
                }
            }
            if page.next.is_none() {
                break;
            }
            after = page.next;
        }
        if status.state == CopiesState::UpToDate {
            status.state = if self.publisher.waiting().is_some() {
                CopiesState::Waiting
            } else if full {
                CopiesState::Full
            } else if status.waiting > 0 || leaving {
                CopiesState::Copying
            } else {
                CopiesState::UpToDate
            };
        }
        Ok(status)
    }

    pub async fn find(
        &self,
        person: &str,
        artifacts: &[String],
    ) -> Result<Vec<(String, ArtifactCopyState)>, StatusProblem> {
        let standing = self.current_standing().await?;
        let mut found = Vec::with_capacity(artifacts.len());
        for artifact in artifacts {
            let Some(change) = self.ports.source.change_of(person, artifact).await? else {
                continue;
            };
            let state = match &standing {
                Some(standing) if standing.copies_for_another(person) => {
                    ArtifactCopyState::NotCopyable
                }
                Some(standing) if standing.copies() => {
                    self.state_in(standing, artifact, change).await?
                }
                _ => ArtifactCopyState::Off,
            };
            found.push((artifact.clone(), state));
        }
        Ok(found)
    }

    async fn state_in(
        &self,
        standing: &AccountStanding,
        artifact: &str,
        change: u64,
    ) -> Result<ArtifactCopyState, StatusProblem> {
        let artifact = Id::new(artifact).map_err(|_| StatusProblem::StorageUnavailable)?;
        let store = &self.ports.store;
        let kept = store.item(standing.account(), &artifact).await?;
        Ok(if kept.left_out {
            ArtifactCopyState::OnlyHere
        } else {
            state_of(&kept.item.fact, change)
        })
    }
}
