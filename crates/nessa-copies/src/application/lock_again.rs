use super::copies::Copies;
use super::engine::{engine_place, place_of};
use super::CopyKey;
use crate::application::SignedIn;
use crate::domain::{CloudProblem, KeyProblem, Place};
use nessa_sync::publishing::application::Why;
use std::collections::{HashMap, HashSet};

const LIST_LASTS_MS: u64 = 60 * 1000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyLocked {
    pub place: Place,
    pub key: String,
    pub key_version: u32,
    pub account_key_version: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockProblem {
    SlowDown { seconds: u32 },
    TryLater,
    NotSignedIn,
    Refused,
}

impl From<Why> for LockProblem {
    fn from(why: Why) -> Self {
        match why {
            Why::Shelf
            | Why::SignIn
            | Why::Storage
            | Why::Host(_)
            | Why::Full
            | Why::Changed
            | Why::RequestReused => Self::TryLater,
            Why::Item(_) | Why::OtherAccount | Why::Untrusted => Self::Refused,
        }
    }
}

impl From<KeyProblem> for LockProblem {
    fn from(problem: KeyProblem) -> Self {
        match problem {
            KeyProblem::NotFound | KeyProblem::NotTrusted => Self::Refused,
            KeyProblem::VaultLocked
            | KeyProblem::Missing
            | KeyProblem::NotSignedIn
            | KeyProblem::Changing
            | KeyProblem::Unavailable
            | KeyProblem::SlowDown { .. }
            | KeyProblem::StorageUnavailable => Self::TryLater,
        }
    }
}

impl From<CloudProblem> for LockProblem {
    fn from(problem: CloudProblem) -> Self {
        match problem {
            CloudProblem::SlowDown { seconds } => Self::SlowDown { seconds },
            CloudProblem::NotFound | CloudProblem::Refused { .. } => Self::Refused,
            _ => Self::TryLater,
        }
    }
}

pub(super) struct Listed {
    account: String,
    at_ms: u64,
    by_key: HashMap<String, Vec<CopyLocked>>,
    changed: HashSet<Place>,
}

impl Copies {
    pub async fn locked_with(&self, key: &str) -> Result<Vec<CopyLocked>, LockProblem> {
        let signed_in = self.now_signed_in().await?;
        self.list_again(&signed_in.account).await?;
        let (mut locked, changed) = {
            let listed = self.listed();
            let listed = listed.as_ref().ok_or(LockProblem::TryLater)?;
            let locked = listed.by_key.get(key).cloned().unwrap_or_default();
            let is_changed = |one: &&CopyLocked| listed.changed.contains(&one.place);
            let changed: Vec<_> = locked.iter().filter(is_changed).cloned().collect();
            (locked, changed)
        };
        for before in changed {
            let service = &self.ports.service;
            let now = service.copy(&signed_in, &before.place).await;
            let now = now?.filter(|copy| copy.key.key == key);
            locked.retain(|one| one.place != before.place);
            locked.extend(now.map(|copy| CopyLocked {
                key_version: copy.key.version,
                account_key_version: copy.account_key_version,
                ..before
            }));
        }
        Ok(locked)
    }

    async fn list_again(&self, account: &str) -> Result<(), LockProblem> {
        let now_ms = self.now_ms();
        let is_fresh = self.listed().as_ref().is_some_and(|listed| {
            listed.account == account
                && (listed.at_ms..listed.at_ms + LIST_LASTS_MS).contains(&now_ms)
        });
        if is_fresh {
            return Ok(());
        }
        let mut by_key: HashMap<String, Vec<CopyLocked>> = HashMap::new();
        for one in self.locked_copies().await? {
            by_key.entry(one.key.clone()).or_default().push(one);
        }
        *self.listed() = Some(Listed {
            account: account.to_owned(),
            at_ms: now_ms,
            by_key,
            changed: HashSet::new(),
        });
        Ok(())
    }

    fn look_at_again(&self, place: &Place) {
        if let Some(listed) = &mut *self.listed() {
            listed.changed.insert(place.clone());
        }
    }

    pub async fn locked_copies(&self) -> Result<Vec<CopyLocked>, LockProblem> {
        self.now_signed_in().await?;
        let listed = self.publisher.entries().await?;
        Ok(listed
            .into_iter()
            .map(|one| CopyLocked {
                place: place_of(&one.place),
                key: one.summary.key.key,
                key_version: one.summary.key.version,
                account_key_version: one.summary.account_key_version,
            })
            .collect())
    }

    pub async fn seal_again(
        &self,
        place: &Place,
        from: &CopyKey,
        to: &CopyKey,
    ) -> Result<(), LockProblem> {
        self.look_at_again(place);
        let place = engine_place(place).map_err(|_| LockProblem::Refused)?;
        Ok(self.publisher.reseal(&place, from, to).await?)
    }

    pub async fn sign_again(&self, place: &Place, key: &CopyKey) -> Result<(), LockProblem> {
        self.seal_again(place, key, key).await
    }

    pub async fn send_again(&self, place: &Place, key: &CopyKey) -> Result<bool, LockProblem> {
        self.look_at_again(place);
        let place = engine_place(place).map_err(|_| LockProblem::Refused)?;
        Ok(self.publisher.send_again(&place, key).await?)
    }

    pub(super) async fn now_signed_in(&self) -> Result<SignedIn, LockProblem> {
        let signed_in = self.ports.signed_in().await?;
        signed_in.ok_or(LockProblem::NotSignedIn)
    }
}
