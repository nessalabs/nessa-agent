use nessa_product_values::SharedRefusal;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_ports::application::ports::Clock;
use nessa_contract_work::methods::{
    GithubAddComment, GithubAddReaction, GithubCancelConnect, GithubConnect, GithubCreateIssue,
    GithubDisconnect, GithubFindPull, GithubGetDescription, GithubGetFeed, GithubGetPull,
    GithubGetStatus, GithubListComments, GithubListIssues, GithubListPullFiles,
    GithubListRepositories, GithubMergePull, GithubRemoveReaction, GithubSetLiveEvents,
};
use nessa_gateway_frame::{Refused, Routes};
use nessa_github_access::{GithubAccess, GithubConnections};
use tokio::sync::Mutex;

use super::refusals::Everywhere;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiveNow {
    pub enabled: bool,
    pub repositories: usize,
    pub gaps: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveChoice {
    pub generation: u64,
    pub enabled: bool,
    pub accept_gaps: bool,
    pub initiator: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveUnread {
    VaultLocked,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotChosen {
    Full,
    VaultLocked,
    Refused,
    Lost,
}

#[async_trait]
pub trait LiveEvents: Send + Sync {
    async fn now(&self) -> Result<LiveNow, LiveUnread>;

    async fn choose(&self, choice: LiveChoice) -> Result<(), NotChosen>;
}

#[derive(Clone)]
pub struct Github {
    pub connections: Arc<GithubConnections>,
    pub install_url: String,
    pub live: Option<Arc<dyn LiveEvents>>,
}

pub struct GithubArea {
    pub github: Option<Github>,
    pub vault: Option<Arc<dyn GithubAccess>>,
    pub clock: Arc<dyn Clock>,
}

pub(super) struct Desk {
    area: GithubArea,
    pub(super) changes: Mutex<()>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Unlock(Option<u64>);

impl Unlock {
    pub(super) fn generation(self) -> Option<u64> {
        self.0
    }
}

impl GithubArea {
    pub fn routes(self) -> Routes {
        let desk = Arc::new(Desk {
            area: self,
            changes: Mutex::new(()),
        });
        Routes::new()
            .on::<GithubGetStatus, _>(&desk)
            .on::<GithubSetLiveEvents, _>(&desk)
            .on::<GithubConnect, _>(&desk)
            .on::<GithubCancelConnect, _>(&desk)
            .on::<GithubDisconnect, _>(&desk)
            .on::<GithubListRepositories, _>(&desk)
            .on::<GithubGetFeed, _>(&desk)
            .on::<GithubListIssues, _>(&desk)
            .on::<GithubGetDescription, _>(&desk)
            .on::<GithubGetPull, _>(&desk)
            .on::<GithubFindPull, _>(&desk)
            .on::<GithubListPullFiles, _>(&desk)
            .on::<GithubMergePull, _>(&desk)
            .on::<GithubCreateIssue, _>(&desk)
            .on::<GithubListComments, _>(&desk)
            .on::<GithubAddComment, _>(&desk)
            .on::<GithubAddReaction, _>(&desk)
            .on::<GithubRemoveReaction, _>(&desk)
    }
}

impl Desk {
    pub(super) fn open<E: Everywhere>(&self) -> Result<(&Github, Unlock), Refused<E>> {
        let github = self
            .area
            .github
            .as_ref()
            .ok_or(Refused::Shared(SharedRefusal::NotSupported))?;
        let unlock = match &self.area.vault {
            None => Unlock(None),
            Some(vault) => Unlock(Some(
                vault
                    .generation()
                    .ok_or(Refused::Because(E::VAULT_LOCKED))?,
            )),
        };
        Ok((github, unlock))
    }

    pub(super) fn holds(&self, unlock: Unlock) -> bool {
        match &self.area.vault {
            None => true,
            Some(vault) => vault.generation() == unlock.0,
        }
    }

    pub(super) fn read_within<A, E: Everywhere>(
        &self,
        unlock: Unlock,
        answer: Result<A, Refused<E>>,
    ) -> Result<A, Refused<E>> {
        if !self.holds(unlock) {
            return Err(Refused::Because(E::VAULT_LOCKED));
        }
        answer
    }

    pub(super) fn written_within<A, E: Everywhere>(
        &self,
        unlock: Unlock,
        answer: Result<A, Refused<E>>,
    ) -> Result<A, Refused<E>> {
        if !self.holds(unlock) {
            return Err(Refused::Unknown(E::VAULT_LOCKED));
        }
        answer
    }

    pub(super) fn now(&self) -> u64 {
        self.area.clock.unix_milliseconds()
    }
}
