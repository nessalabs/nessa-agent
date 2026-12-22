use std::collections::BTreeMap;

use nessa_account_key_core::{
    next_lock_again_step, KeyVersionLock, LockAgain, LockAgainStep, Wanted,
};
use nessa_cloud_contract::{
    ArtifactKey, KeyHolder, KeyRef, KeyUse, OwnedKey, RemoveArtifactKeyRequest, ServerAccess,
};
use nessa_cloud_sealing::{from_text_32, AccountKeys as KeyPairs, Halves};

use super::{
    artifact_keys::{has_servers, owner_version},
    keys::{hold, Here},
    line::Recorded,
    AccountKeys, Action, Initiator, KeySecret, Person,
};
use crate::domain::{has_hex, new_id, AccountKeyProblem, KeyServiceProblem};

const MOST_PASSES: usize = 16;
const MOST_PAGES: usize = 1_000;
const MOST_ON_A_PAGE: usize = 100;
const MOST_PROBLEMS_IN_A_ROW: usize = 3;

fn lock_of(one: &OwnedKey) -> KeyVersionLock {
    KeyVersionLock {
        version: one.key.version,
        has_servers: one.server_access == ServerAccess::On,
        account_key_version: one.account_key_version,
    }
}

impl AccountKeys {
    pub(super) async fn lock_keys_again(&self) -> Result<(), AccountKeyProblem> {
        let here = self.here().await?;
        for _ in 0..MOST_PASSES {
            let owned = self.owned_keys(&here).await?;
            let (mut changed, mut first_problem, mut in_a_row) = (false, None, 0);
            let last = hold(&self.last_failed).take();
            let (before, after): (Vec<_>, Vec<_>) = owned
                .iter()
                .partition(|(key, _)| last.as_ref().is_some_and(|last| *key <= last));
            for (key, listed) in after.into_iter().chain(before) {
                match self.lock_key_again(&here, key, listed).await {
                    Ok(one) => {
                        changed |= one;
                        in_a_row = 0;
                    }
                    Err(AccountKeyProblem::KeyChanging) => return Ok(()),
                    Err(problem) => {
                        first_problem.get_or_insert(problem);
                        in_a_row += 1;
                        if in_a_row == MOST_PROBLEMS_IN_A_ROW {
                            *hold(&self.last_failed) = Some(key.clone());
                            break;
                        }
                    }
                }
            }
            if let Some(problem) = first_problem {
                return Err(problem);
            }
            if !changed {
                self.finished(&here).await?;
                self.tells_replaced();
                return Ok(());
            }
        }
        Err(KeyServiceProblem::Unavailable.into())
    }

    pub async fn remove_artifact_key(
        &self,
        initiator: Initiator,
        key: &str,
    ) -> Result<(), AccountKeyProblem> {
        let here = self.here().await?;
        let action = Action::RemoveArtifactKey {
            key: key.to_owned(),
        };
        self.audited(&here.line.session, initiator, action, async |on| {
            let Some(mut versions) = self.owned_keys(&here).await?.remove(key) else {
                return Ok(());
            };
            versions.sort_by_key(|one| one.key.version);
            for one in &versions {
                self.remove_version(&on, &here, &versions, one.key.version)
                    .await?;
            }
            Ok(())
        })
        .await
    }

    async fn owned_keys(
        &self,
        here: &Here,
    ) -> Result<BTreeMap<String, Vec<OwnedKey>>, AccountKeyProblem> {
        let mut found: BTreeMap<String, Vec<OwnedKey>> = BTreeMap::new();
        let mut after = None;
        for _ in 0..MOST_PAGES {
            let page = here.line.artifact_keys(after.as_deref()).await?;
            if page.items.len() > MOST_ON_A_PAGE {
                return Err(KeyServiceProblem::Malformed.into());
            }
            for one in page.items {
                if !has_hex(&one.key.key, "key_", 32) {
                    return Err(KeyServiceProblem::Malformed.into());
                }
                found.entry(one.key.key.clone()).or_default().push(one);
            }
            if page.next.is_none() {
                return Ok(found);
            }
            if page.next == after {
                break;
            }
            after = page.next;
        }
        Err(KeyServiceProblem::Malformed.into())
    }

    async fn lock_key_again(
        &self,
        here: &Here,
        key: &str,
        listed: &[OwnedKey],
    ) -> Result<bool, AccountKeyProblem> {
        let (record, _) = self
            .own_newest(here, key)
            .await?
            .ok_or(AccountKeyProblem::KeyNotFound)?;
        let mut versions: Vec<_> = listed
            .iter()
            .filter(|one| one.key.version < record.key.version)
            .cloned()
            .collect();
        versions.sort_by_key(|one| one.key.version);
        versions.push(owned(&record)?);
        if self.next_step(here, key, &versions).await?.is_none() {
            return Ok(false);
        }
        let action = Action::LockKeyAgain {
            key: key.to_owned(),
        };
        self.audited(&here.line.session, Initiator::Upkeep, action, async |on| {
            let mut changed = false;
            let copies = here.line.ask(self.world.copies.of_key(key)).await?.len();
            let most_steps = 2 * copies + versions.len() + 4;
            for _ in 0..most_steps {
                let Some(step) = self.next_step(here, key, &versions).await? else {
                    return Ok(changed);
                };
                changed |= self.take_step(&on, here, key, step, &mut versions).await?;
            }
            Err(KeyServiceProblem::Unavailable.into())
        })
        .await
    }

    async fn next_step(
        &self,
        here: &Here,
        key: &str,
        versions: &[OwnedKey],
    ) -> Result<Option<Step>, AccountKeyProblem> {
        let Some((newest, older)) = versions.split_last() else {
            return Ok(None);
        };
        let copies = here.line.ask(self.world.copies.of_key(key)).await?;
        let older_locks: Vec<_> = older.iter().map(lock_of).collect();
        let wanted = Wanted {
            account_key_version: here.now.version(),
            server_access: here.now.has_servers(),
            new_key_for_new_account_key: true,
        };
        let step = next_lock_again_step(LockAgain {
            newest: lock_of(newest),
            older: &older_locks,
            copies: &copies,
            wanted,
        });
        Ok(match step {
            Some(LockAgainStep::MakeKeyVersion | LockAgainStep::SignKeyAgain) => {
                Some(Step::ReplaceKey)
            }
            Some(LockAgainStep::SealCopyAgain(artifact)) => {
                let from = copies
                    .iter()
                    .find(|one| one.artifact == artifact)
                    .map(|one| one.key_version)
                    .ok_or(KeyServiceProblem::Malformed)?;
                Some(Step::SealCopyAgain { artifact, from })
            }
            Some(LockAgainStep::SignCopyAgain(artifact)) => Some(Step::SignCopyAgain { artifact }),
            Some(LockAgainStep::RemoveKeyVersion(version)) => {
                Some(Step::RemoveKeyVersion { version })
            }
            Some(LockAgainStep::AddServers) => Some(Step::AddServers),
            None => None,
        })
    }

    async fn take_step(
        &self,
        on: &Recorded,
        here: &Here,
        key: &str,
        step: Step,
        versions: &mut Vec<OwnedKey>,
    ) -> Result<bool, AccountKeyProblem> {
        self.still_wanted(here).await?;
        let (newest, made_for) = versions
            .last()
            .map(|one| (one.key.clone(), one.r#use))
            .ok_or(KeyServiceProblem::Malformed)?;
        match step {
            Step::ReplaceKey => {
                let made = self.replace_key(on, here, &newest).await?;
                versions.push(OwnedKey {
                    r#use: made_for,
                    key: made.key,
                    revision: 1,
                    server_access: here.now.record.server_access,
                    account_key_version: here.now.version(),
                });
                self.tells_replaced();
            }
            Step::SealCopyAgain { artifact, from } => {
                let from = self.key_secret(here, key, from).await?;
                let to = self.key_secret(here, key, newest.version).await?;
                let sealed = self.world.copies.seal_again(&artifact, &from, &to);
                here.line.ask(sealed).await?;
            }
            Step::SignCopyAgain { artifact } => {
                let to = self.key_secret(here, key, newest.version).await?;
                here.line
                    .ask(self.world.copies.sign_again(&artifact, &to))
                    .await?;
            }
            Step::RemoveKeyVersion { version } => {
                let removed = self.remove_version(on, here, versions, version).await;
                versions.retain(|one| one.key.version != version);
                let in_use = AccountKeyProblem::Service(KeyServiceProblem::KeyInUse);
                if made_for == KeyUse::Page && removed == Err(in_use) {
                    return Ok(false);
                }
                removed?;
            }
            Step::AddServers => {
                let stored = self.add_servers(on, here, &newest).await?;
                versions.pop();
                versions.push(owned(&stored)?);
            }
        }
        Ok(true)
    }

    async fn key_secret(
        &self,
        here: &Here,
        key: &str,
        version: u32,
    ) -> Result<KeySecret, AccountKeyProblem> {
        let record = self
            .stored_version(here, &here.line.session.account, key, version)
            .await?;
        let secret = self.own_artifact_secret(&here.now, &record)?;
        Ok(KeySecret {
            key: record.key,
            secret,
        })
    }

    async fn replace_key(
        &self,
        on: &Recorded,
        here: &Here,
        newest: &KeyRef,
    ) -> Result<KeySecret, AccountKeyProblem> {
        let record = self
            .stored_version(
                here,
                &here.line.session.account,
                &newest.key,
                newest.version,
            )
            .await?;
        self.own_artifact_secret(&here.now, &record)?;
        let people = self.people_who_stay(here, &record).await?;
        let next = KeyRef {
            key: newest.key.clone(),
            version: newest
                .version
                .checked_add(1)
                .ok_or(KeyServiceProblem::Malformed)?,
        };
        self.make_version(on, here, next, record.r#use, Some(record.revision), &people)
            .await
    }

    async fn people_who_stay(
        &self,
        here: &Here,
        record: &ArtifactKey,
    ) -> Result<Vec<(String, Person)>, AccountKeyProblem> {
        let mut people = Vec::new();
        for one in &record.holders {
            let KeyHolder::Account {
                account,
                account_key_version,
                sealing,
                signing,
            } = &one.holder
            else {
                continue;
            };
            if *account == here.line.session.account {
                continue;
            }
            let key = &record.key.key;
            let found = if here
                .line
                .ask(self.world.readers.still_reads(key, account))
                .await?
            {
                let named = Person {
                    version: *account_key_version,
                    halves: Halves {
                        sealing: from_text_32(sealing)?,
                        signing: from_text_32(signing)?,
                    },
                };
                self.person_on_the_list(here, account, &named).await
            } else {
                Err(AccountKeyProblem::NotAllowed)
            };
            match found {
                Ok(person) => people.push((account.clone(), person)),
                Err(
                    AccountKeyProblem::NotAllowed
                    | AccountKeyProblem::PersonChanged { .. }
                    | AccountKeyProblem::PersonNotFound,
                ) => {
                    let action = Action::LeaveOutPerson {
                        key: key.clone(),
                        person: account.clone(),
                    };
                    self.audited(&here.line.session, Initiator::Upkeep, action, async |_| {
                        Ok(())
                    })
                    .await?;
                }
                Err(problem) => return Err(problem),
            }
        }
        Ok(people)
    }

    async fn add_servers(
        &self,
        on: &Recorded,
        here: &Here,
        newest: &KeyRef,
    ) -> Result<ArtifactKey, AccountKeyProblem> {
        let record = self
            .stored_version(
                here,
                &here.line.session.account,
                &newest.key,
                newest.version,
            )
            .await?;
        let secret = self.own_artifact_secret(&here.now, &record)?;
        if has_servers(&record) {
            return Ok(record);
        }
        let signing = KeyPairs::of(&here.now.secret)?.halves().signing;
        let mut holders = record.holders.clone();
        holders.push(
            self.server_holder(on, here, &secret, &record.key, &signing)
                .await?,
        );
        self.save_holders(on, here, &record, holders).await
    }

    async fn remove_version(
        &self,
        on: &Recorded,
        here: &Here,
        versions: &[OwnedKey],
        version: u32,
    ) -> Result<(), AccountKeyProblem> {
        let one = versions
            .iter()
            .find(|one| one.key.version == version)
            .ok_or(KeyServiceProblem::Malformed)?;
        let request = RemoveArtifactKeyRequest {
            request_id: new_id(&*self.world.entropy, "request_")?,
            revision: one.revision,
        };
        match here.line.remove_artifact_key(on, &one.key, &request).await {
            Ok(()) | Err(AccountKeyProblem::Service(KeyServiceProblem::NotFound)) => Ok(()),
            Err(problem) => Err(problem),
        }
    }
}

enum Step {
    ReplaceKey,
    SealCopyAgain { artifact: String, from: u32 },
    SignCopyAgain { artifact: String },
    RemoveKeyVersion { version: u32 },
    AddServers,
}

fn owned(record: &ArtifactKey) -> Result<OwnedKey, AccountKeyProblem> {
    Ok(OwnedKey {
        key: record.key.clone(),
        r#use: record.r#use,
        revision: record.revision,
        server_access: if has_servers(record) {
            ServerAccess::On
        } else {
            ServerAccess::Off
        },
        account_key_version: owner_version(record).ok_or(AccountKeyProblem::NotTrusted)?,
    })
}
