use super::follower::Copies;
use super::halt::Halt;
use super::paging::{Pages, MOST_COPY_PAGES};
use super::sealing::{open_part, seal_part};
use super::CopyKey;
use crate::domain::{Place, SignedIn};
use nessa_cloud_contract::{Copy, CopyPart};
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
    TryLater,
    NotSignedIn,
    Refused,
}

impl From<Halt> for LockProblem {
    fn from(halt: Halt) -> Self {
        match halt {
            Halt::Interrupted
            | Halt::Leaving
            | Halt::Moved
            | Halt::CopiesStopped
            | Halt::Again
            | Halt::Full
            | Halt::Wait { .. } => Self::TryLater,
            Halt::Artifact(_) => Self::Refused,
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
            let memory = self.memory();
            let listed = memory.listed.as_ref().ok_or(LockProblem::TryLater)?;
            let locked = listed.by_key.get(key).cloned().unwrap_or_default();
            let is_changed = |one: &&CopyLocked| listed.changed.contains(&one.place);
            let changed: Vec<_> = locked.iter().filter(is_changed).cloned().collect();
            (locked, changed)
        };
        for before in changed {
            let service = &self.ports.service;
            let now = service.copy(&signed_in, &before.place).await;
            let now = now.map_err(Halt::from)?.filter(|copy| copy.key.key == key);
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
        let is_fresh = self.memory().listed.as_ref().is_some_and(|listed| {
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
        self.memory().listed = Some(Listed {
            account: account.to_owned(),
            at_ms: now_ms,
            by_key,
            changed: HashSet::new(),
        });
        Ok(())
    }

    fn look_at_again(&self, place: &Place) {
        if let Some(listed) = &mut self.memory().listed {
            listed.changed.insert(place.clone());
        }
    }

    pub async fn locked_copies(&self) -> Result<Vec<CopyLocked>, LockProblem> {
        let signed_in = self.now_signed_in().await?;
        let mut found = Vec::new();
        let mut pages = Pages::at_most(MOST_COPY_PAGES);
        loop {
            let page = self
                .ports
                .service
                .copies(&signed_in, None, pages.after())
                .await
                .map_err(Halt::from)?;
            found.extend(page.items.into_iter().map(|one| CopyLocked {
                place: Place {
                    owner: one.owner,
                    gateway: one.gateway,
                    artifact: one.artifact,
                },
                key: one.key.key,
                key_version: one.key.version,
                account_key_version: one.account_key_version,
            }));
            if !pages.has_more(page.next).map_err(Halt::from)? {
                return Ok(found);
            }
        }
    }

    pub async fn seal_again(
        &self,
        place: &Place,
        from: &CopyKey,
        to: &CopyKey,
    ) -> Result<(), LockProblem> {
        self.look_at_again(place);
        Ok(self
            .door
            .until_interrupted(self.lock(place, from, to))
            .await?)
    }

    pub async fn sign_again(&self, place: &Place, key: &CopyKey) -> Result<(), LockProblem> {
        self.seal_again(place, key, key).await
    }

    async fn now_signed_in(&self) -> Result<SignedIn, LockProblem> {
        let signed_in = self.ports.signed_in().await.map_err(Halt::from)?;
        signed_in.ok_or(LockProblem::NotSignedIn)
    }

    async fn lock(&self, place: &Place, from: &CopyKey, to: &CopyKey) -> Result<(), Halt> {
        let signed_in = self
            .ports
            .signed_in()
            .await?
            .filter(|one| one.account == place.owner)
            .ok_or(Halt::Artifact("forbidden"))?;
        let _turn = self.door.turn().await;
        let there = SignedIn {
            gateway: place.gateway.clone(),
            ..signed_in.clone()
        };
        let Some(run) = self.open_run(&there).await? else {
            return Ok(());
        };
        let service = &self.ports.service;
        let started = service
            .start_copy(&signed_in, place, run, &self.request_id()?)
            .await?;
        let Some(copy) = service.copy(&signed_in, place).await? else {
            return Ok(());
        };
        if started.revision != Some(copy.revision) {
            return Err(Halt::Again);
        }
        if copy.key == to.key && from.key != to.key {
            return Ok(());
        }
        if copy.key != from.key {
            return Err(Halt::Again);
        }
        let (_, details) = self
            .ports
            .open_whole(place, &copy, Some(from.clone()))
            .await?
            .ok_or(Halt::Artifact("copy_unreadable"))?;
        let parts = if copy.key == to.key {
            copy.parts
        } else {
            self.seal_parts(&signed_in, place, (run, started.attempt), &copy, from, to)
                .await?
        };
        let save = self
            .signed_save(
                place,
                (run, started.attempt, started.revision),
                to,
                &details,
                parts,
            )
            .await?;
        let saved = self.save_twice(&signed_in, place, &save).await?;
        self.ports.store.saw(place, saved).await?;
        Ok(())
    }

    async fn seal_parts(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        (run, attempt): (u64, u64),
        copy: &Copy,
        from: &CopyKey,
        to: &CopyKey,
    ) -> Result<Vec<CopyPart>, Halt> {
        let service = &self.ports.service;
        let mut parts = Vec::with_capacity(copy.parts.len());
        for part in &copy.parts {
            let sealed = service.part(signed_in, place, &part.digest).await?;
            let plain = open_part(place, from.pair(), part, &sealed)?;
            let (part, sealed) = seal_part(&*self.ports.entropy, place, to.pair(), &plain)?;
            let new = super::NewPart {
                run,
                attempt,
                key_version: to.key.version,
                digest: &part.digest,
                sealed: &sealed,
            };
            self.put_twice(signed_in, place, new).await?;
            parts.push(part);
        }
        Ok(parts)
    }
}
