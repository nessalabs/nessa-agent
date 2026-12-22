use super::door::For;
use super::follower::Copies;
use super::halt::Halt;
use super::paging::{Pages, MOST_COPY_PAGES};
use super::sealing::{open_part, seal_part};
use super::CopyKey;
use crate::domain::{Place, SignedIn};
use nessa_cloud_contract::{Copy, CopyPart};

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

impl Copies {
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
        Ok(self
            .door
            .until_interrupted(self.lock(place, from, to))
            .await?)
    }

    pub async fn sign_again(&self, place: &Place, key: &CopyKey) -> Result<(), LockProblem> {
        Ok(self
            .door
            .until_interrupted(self.lock(place, key, key))
            .await?)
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
        let _turn = self.door.turn(For::Work).await?;
        let there = SignedIn {
            gateway: place.gateway.clone(),
            ..signed_in.clone()
        };
        let Some(run) = self.open_run(&there).await? else {
            return Ok(());
        };
        let service = &self.ports.service;
        let seen = self.ports.store.seen(place).await?;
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
        self.save_twice(&signed_in, place, &save, seen).await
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
