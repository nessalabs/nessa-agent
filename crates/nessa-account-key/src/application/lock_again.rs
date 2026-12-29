use std::collections::BTreeMap;
use std::sync::Arc;

use nessa_account_key_core::{
    copies_out_of_reach, next_lock_again_step, KeyVersionLock, LockAgain, LockAgainStep, Wanted,
};
use nessa_cloud_contract::{KeyHolder, KeyUse, OwnedKey, RemoveArtifactKeyRequest, ServerAccess};
use nessa_cloud_sealing::AccountKeys as KeyPairs;

use super::{
    artifact_keys::person_on,
    keys::{hold, Here},
    line::{Line, Recorded},
    lists::{has_servers, owner_version, Before, Changing, List},
    AccountKeys, Action, Holding, Initiator, Order, Person, StillReads, Uploaded,
};
use crate::domain::{has_hex, is_for_a_link, AccountKeyProblem, KeyServiceProblem};
use nessa_cloud_sealing::random_id;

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
    pub(super) async fn lock_keys_again(
        &self,
        holding: &Arc<Holding>,
    ) -> Result<(), AccountKeyProblem> {
        let here = self.here(holding).await?;
        for _ in 0..MOST_PASSES {
            let owned = self.owned_keys(&here.line).await?;
            let (mut changed, mut first_problem, mut in_a_row) = (false, None, 0);
            let last = hold(&self.last_failed).take();
            let (before, after): (Vec<_>, Vec<_>) = owned
                .iter()
                .partition(|(key, _)| last.as_ref().is_some_and(|last| *key <= last));
            for (key, listed) in after.into_iter().chain(before) {
                here.line.holding.may_go_on()?;
                self.may_go_on_by_itself(&here.line.session().account)?;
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
        order: Order,
        key: &str,
    ) -> Result<(), AccountKeyProblem> {
        let action = Action::RemoveArtifactKey {
            key: key.to_owned(),
        };
        let (here, by) = self.here_for(&order, &action).await?;
        self.audited(&here.line, by, action, async |on| {
            let Some(mut versions) = self.owned_keys(&here.line).await?.remove(key) else {
                return Ok(());
            };
            self.remove_versions(&on, &here.line, &mut versions).await
        })
        .await
    }

    pub(super) async fn remove_everything(
        &self,
        line: &Line,
        by: &Initiator,
        lost: u32,
    ) -> Result<(), AccountKeyProblem> {
        let things = &self.world.things;
        for _ in 0..MOST_PASSES {
            let left = line.ask(things.left(&line.holding)).await?;
            if left.is_empty() {
                return self.remove_every_key(line, by, lost).await;
            }
            for thing in left {
                self.is_still_newest(line, lost).await?;
                let action = Action::DeleteLocked {
                    thing: thing.clone(),
                };
                let removed = self.audited(line, by.clone(), action, async |on| {
                    on.sends();
                    line.finishes(things.remove(&line.holding, by, &thing))
                        .await
                });
                match removed.await {
                    Ok(()) | Err(AccountKeyProblem::Service(KeyServiceProblem::Changed { .. })) => {
                    }
                    Err(problem) => return Err(problem),
                }
            }
        }
        Err(KeyServiceProblem::Unavailable.into())
    }

    async fn remove_every_key(
        &self,
        line: &Line,
        by: &Initiator,
        lost: u32,
    ) -> Result<(), AccountKeyProblem> {
        for (key, mut versions) in self.owned_keys(line).await? {
            self.is_still_newest(line, lost).await?;
            let action = Action::RemoveArtifactKey { key };
            self.audited(line, by.clone(), action, async |on| {
                self.remove_versions(&on, line, &mut versions).await
            })
            .await?;
        }
        Ok(())
    }

    async fn is_still_newest(&self, line: &Line, lost: u32) -> Result<(), AccountKeyProblem> {
        match line.account_key().await? {
            Some(newest) if newest.public_key.version == lost => Ok(()),
            _ => Err(AccountKeyProblem::AlreadyExists),
        }
    }

    async fn remove_versions(
        &self,
        on: &Recorded,
        line: &Line,
        versions: &mut [OwnedKey],
    ) -> Result<(), AccountKeyProblem> {
        versions.sort_by_key(|one| one.key.version);
        for one in &*versions {
            self.remove_version(on, line, versions, one.key.version)
                .await?;
        }
        Ok(())
    }

    async fn owned_keys(
        &self,
        line: &Line,
    ) -> Result<BTreeMap<String, Vec<OwnedKey>>, AccountKeyProblem> {
        let mut found: BTreeMap<String, Vec<OwnedKey>> = BTreeMap::new();
        let mut after = None;
        for _ in 0..MOST_PAGES {
            let page = line.artifact_keys(after.as_deref()).await?;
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
        let list = self
            .own_newest(here, key)
            .await?
            .ok_or(AccountKeyProblem::KeyNotFound)?;
        let mut versions: Vec<_> = listed
            .iter()
            .filter(|one| one.key.version < list.record().key.version)
            .cloned()
            .collect();
        versions.sort_by_key(|one| one.key.version);
        versions.push(owned(&list)?);
        if self.next_step(here, key, &versions).await?.is_none() {
            return Ok(false);
        }
        let action = Action::LockKeyAgain {
            key: key.to_owned(),
        };
        self.audited(&here.line, Initiator::Upkeep, action, async |on| {
            let mut changed = false;
            let copies = here.line.ask(self.world.copies.of_key(key)).await?.len();
            let most_steps = 2 * copies + versions.len() + 4;
            for _ in 0..most_steps {
                let Some(step) = self.next_step(here, key, &versions).await? else {
                    return Ok(changed);
                };
                let is_last = matches!(step, Step::UploadCopiesAgain { .. });
                let did = self.take_step(&on, here, key, step, &mut versions).await?;
                changed |= did;
                if is_last && !did {
                    return Ok(changed);
                }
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
        let earlier = here.now.earlier();
        let unread: Vec<_> = here.now.own.unread().collect();
        let wanted = Wanted {
            account_key_version: here.now.version(),
            earlier_account_keys: &earlier,
            unread_account_keys: &unread,
            server_access: here.now.wants_servers_on(key, newest.r#use),
            new_key_for_new_account_key: !is_for_a_link(key, newest.r#use),
        };
        let locked = LockAgain {
            newest: lock_of(newest),
            older: &older_locks,
            copies: &copies,
            wanted,
        };
        Ok(match next_lock_again_step(&locked) {
            Some(LockAgainStep::MakeKeyVersion) => Some(Step::ReplaceKey),
            Some(LockAgainStep::SignKeyAgain) => Some(Step::SignKeyAgain),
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
            Some(LockAgainStep::UploadCopyAgain(_)) => {
                let lost = copies_out_of_reach(&locked);
                Some(Step::UploadCopiesAgain {
                    artifacts: lost.map(|one| one.artifact.clone()).collect(),
                })
            }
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
        let planned = versions.last().ok_or(KeyServiceProblem::Malformed)?.clone();
        let is_planned = |list: &List| list.record().key == planned.key;
        let gone = KeyServiceProblem::Unavailable;
        match step {
            Step::ReplaceKey | Step::SignKeyAgain => {
                let newest = self.own_newest_to_change(here, key).await?;
                let newest = newest.filter(|list| is_planned(list)).ok_or(gone)?;
                if matches!(step, Step::SignKeyAgain) && newest.signer_counts() {
                    let people = self.people_who_stay(here, &newest).await?;
                    let signed = self.sign_again(on, here, &newest, &people).await?;
                    versions.pop();
                    versions.push(owned(&signed)?);
                    return Ok(true);
                }
                let people = if newest.can_be_opened() {
                    self.people_who_stay(here, &newest).await?
                } else {
                    self.people_before(here, key, versions).await?
                };
                let made = self
                    .make_version(on, here, Before::List(&newest), &people)
                    .await?;
                versions.push(owned(&made)?);
                self.tells_replaced();
            }
            Step::SealCopyAgain { artifact, from } => {
                let newest = self.own_newest(here, key).await?;
                let to = newest.filter(is_planned).ok_or(gone)?.into_key()?;
                let from = self.own_version(here, key, from).await?.into_key()?;
                let sealed = self.world.copies.seal_again(&artifact, &from, &to);
                here.line.ask(sealed).await?;
            }
            Step::SignCopyAgain { artifact } => {
                let newest = self.own_newest(here, key).await?;
                let to = newest.filter(is_planned).ok_or(gone)?.into_key()?;
                here.line
                    .ask(self.world.copies.sign_again(&artifact, &to))
                    .await?;
            }
            Step::RemoveKeyVersion { version } => {
                let removed = self.remove_version(on, &here.line, versions, version).await;
                versions.retain(|one| one.key.version != version);
                let in_use = AccountKeyProblem::Service(KeyServiceProblem::KeyInUse);
                if planned.r#use == KeyUse::Page && removed == Err(in_use) {
                    return Ok(false);
                }
                removed?;
            }
            Step::AddServers => {
                let newest = self.own_newest_to_change(here, key).await?;
                let newest = newest.filter(|list| is_planned(list)).ok_or(gone)?;
                let stored = if has_servers(newest.record()) {
                    owned(&newest)?
                } else {
                    owned(&self.add_servers(on, here, &newest).await?)?
                };
                versions.pop();
                versions.push(stored);
            }
            Step::UploadCopiesAgain { artifacts } => {
                let newest = self.own_newest(here, key).await?;
                let to = newest.filter(is_planned).ok_or(gone)?.into_key()?;
                let mut uploaded = false;
                for artifact in &artifacts {
                    let upload = self.world.copies.upload_again(artifact, &to);
                    uploaded |= here.line.ask(upload).await? == Uploaded::Yes;
                }
                return Ok(uploaded);
            }
        }
        Ok(true)
    }

    async fn people_before(
        &self,
        here: &Here,
        key: &str,
        versions: &[OwnedKey],
    ) -> Result<Vec<(String, Person)>, AccountKeyProblem> {
        let mut readable = versions.iter().rev();
        let Some(last) = readable.find(|one| !here.now.skips(one.account_key_version)) else {
            return Ok(Vec::new());
        };
        let list = self.own_version(here, key, last.key.version).await?;
        self.people_who_stay(here, &list).await
    }

    async fn people_who_stay(
        &self,
        here: &Here,
        list: &List,
    ) -> Result<Vec<(String, Person)>, AccountKeyProblem> {
        let record = list.record();
        let mut people = Vec::new();
        for one in &record.holders {
            let KeyHolder::Account { account, .. } = &one.holder else {
                continue;
            };
            if *account == here.line.session().account {
                continue;
            }
            let named = person_on(list, account)?.ok_or(KeyServiceProblem::Malformed)?;
            let key = &record.key.key;
            let stays = list.signer_counts() && {
                let reads = self.world.readers.still_reads(key, account);
                here.line.ask(reads).await? != StillReads::No
            };
            let found = if stays {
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
                    self.audited(&here.line, Initiator::Upkeep, action, async |_| Ok(()))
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
        newest: &Changing<'_>,
    ) -> Result<List, AccountKeyProblem> {
        let record = newest.record();
        let signing = KeyPairs::of(&here.now.own.secret)?.halves().signing;
        let mut holders = record.holders.clone();
        holders.push(
            self.server_holder(on, here, newest.secret()?, &record.key, &signing)
                .await?,
        );
        self.save_holders(on, here, newest, holders).await
    }

    async fn remove_version(
        &self,
        on: &Recorded,
        line: &Line,
        versions: &[OwnedKey],
        version: u32,
    ) -> Result<(), AccountKeyProblem> {
        let one = versions
            .iter()
            .find(|one| one.key.version == version)
            .ok_or(KeyServiceProblem::Malformed)?;
        let request = RemoveArtifactKeyRequest {
            request_id: random_id(&*self.world.entropy, "request_")?,
            revision: one.revision,
        };
        match line.remove_artifact_key(on, &one.key, &request).await {
            Ok(()) | Err(AccountKeyProblem::Service(KeyServiceProblem::NotFound)) => Ok(()),
            Err(problem) => Err(problem),
        }
    }
}

enum Step {
    ReplaceKey,
    SignKeyAgain,
    SealCopyAgain { artifact: String, from: u32 },
    SignCopyAgain { artifact: String },
    RemoveKeyVersion { version: u32 },
    AddServers,
    UploadCopiesAgain { artifacts: Vec<String> },
}

fn owned(list: &List) -> Result<OwnedKey, AccountKeyProblem> {
    let record = list.record();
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
