use super::follower::{Copies, PAGE};
use super::ItemsAfter;
use crate::domain::{AccountStanding, SourceProblem, StoreProblem};
use nessa_copies_core::artifact::{CopyFact, There, Trouble};
use nessa_copies_core::standing::Phase;
use std::collections::HashMap;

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

impl From<StoreProblem> for StatusProblem {
    fn from(_: StoreProblem) -> Self {
        Self::StorageUnavailable
    }
}

impl From<SourceProblem> for StatusProblem {
    fn from(_: SourceProblem) -> Self {
        Self::StorageUnavailable
    }
}

fn state_of(fact: &CopyFact, change: u64) -> ArtifactCopyState {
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
        let Some(signed_in) = signed_in.map_err(|_| StatusProblem::VaultLocked)? else {
            return Ok(None);
        };
        let standings = self.ports.store.standings().await?;
        Ok(standings
            .into_iter()
            .find(|one| one.account == signed_in.account))
    }

    pub async fn status(&self) -> Result<CopiesStatus, StatusProblem> {
        let Some(standing) = self.current_standing().await? else {
            return Ok(CopiesStatus::OFF);
        };
        let state = match standing.standing.phase {
            Phase::Off => return Ok(CopiesStatus::OFF),
            Phase::Starting if self.waiting().is_some() => CopiesState::Waiting,
            Phase::Starting => CopiesState::Starting,
            Phase::Stopping => CopiesState::Stopping,
            Phase::On => CopiesState::UpToDate,
        };
        let mut status = CopiesStatus {
            state,
            last_copied_at_ms: standing.last_copied_at_ms,
            ..CopiesStatus::OFF
        };
        let mut full = false;
        let mut leaving = false;
        let mut after: Option<String> = None;
        loop {
            let owned = self
                .ports
                .source
                .owned(&standing.person, after.as_deref(), PAGE)
                .await?;
            let last = owned.last().map(|one| one.artifact.clone());
            let through = last.filter(|_| owned.len() >= PAGE);
            let range = ItemsAfter {
                after: after.as_deref(),
                through: through.as_deref(),
            };
            let items = self.ports.store.items(&standing.account, range).await?;
            let mut items: HashMap<String, _> = items
                .into_iter()
                .map(|item| (item.artifact.clone(), item))
                .collect();
            for one in owned {
                let item = items.remove(&one.artifact);
                if item.as_ref().is_some_and(|item| item.left_out) {
                    leaving |= item.is_some_and(|item| item.fact.there != There::No);
                    status.only_here += 1;
                    continue;
                }
                let fact = item.map(|item| item.fact).unwrap_or_default();
                let tried = Some(Trouble::Full { change: one.change });
                full |= fact.trouble == tried && fact.says != Some(one.change);
                match state_of(&fact, one.change) {
                    ArtifactCopyState::Copied => status.copied += 1,
                    ArtifactCopyState::Failed | ArtifactCopyState::NotCopyable => {
                        status.failed += 1;
                    }
                    ArtifactCopyState::Waiting
                    | ArtifactCopyState::Off
                    | ArtifactCopyState::OnlyHere => status.waiting += 1,
                }
            }
            leaving |= items.values().any(|item| item.fact.there != There::No);
            if through.is_none() {
                break;
            }
            after = through;
        }
        if status.state == CopiesState::UpToDate {
            status.state = if self.waiting().is_some() {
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
            if !self.ports.source.sees(person, artifact).await? {
                continue;
            }
            let state = match &standing {
                Some(standing)
                    if matches!(standing.standing.phase, Phase::Starting | Phase::On) =>
                {
                    self.state_in(standing, artifact).await?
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
    ) -> Result<ArtifactCopyState, StatusProblem> {
        let source = &self.ports.source;
        let Some(change) = source.change_of(&standing.person, artifact).await? else {
            return Ok(ArtifactCopyState::NotCopyable);
        };
        let item = self.ports.store.item(&standing.account, artifact).await?;
        Ok(if item.left_out {
            ArtifactCopyState::OnlyHere
        } else {
            state_of(&item.fact, change)
        })
    }
}
