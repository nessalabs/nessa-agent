use std::collections::BTreeMap;

use nessa_account_key_core::{
    next_lock_again_step, KeyVersionLock, LockAgain, LockAgainStep, Wanted,
};
use nessa_cloud_contract::{
    AccountKey, ArtifactKey, KeyHolder, KeyRef, OwnedKey, RemoveArtifactKeyRequest, ServerAccess,
};
use nessa_cloud_sealing::{AccountKeys as KeyPairs, AccountSecret};

use super::{
    artifact_keys::has_servers, AccountKeys, Action, Initiator, KeySecret, Person, Session,
};
use crate::domain::{new_id, AccountKeyProblem, KeyServiceProblem};

const MOST_PASSES: usize = 16;
const MOST_PAGES: usize = 10_000;
const MOST_STEPS_PER_KEY: usize = 100_000;

type Account<'a> = (&'a AccountKey, &'a AccountSecret);

fn lock_of(one: &OwnedKey) -> KeyVersionLock {
    KeyVersionLock {
        version: one.key.version,
        has_servers: one.server_access == ServerAccess::On,
        account_key_version: one.account_key_version,
    }
}

impl AccountKeys {
    pub(super) async fn lock_keys_again(&self) -> Result<(), AccountKeyProblem> {
        let (session, now) = {
            let _turn = self.turn.lock().await;
            let mut open = self.open().await?;
            let now = self.is_in(&mut open).await?;
            (open.session, now)
        };
        self.audited(&session, Initiator::Upkeep, Action::LockKeysAgain, async {
            for _ in 0..MOST_PASSES {
                let mut quiet = true;
                for versions in self.owned_keys().await?.values() {
                    quiet &= !self
                        .lock_key_again(&session, (&now.record, &now.secret), versions)
                        .await?;
                }
                if quiet {
                    return Ok(());
                }
            }
            Err(KeyServiceProblem::Unavailable.into())
        })
        .await?;
        let _turn = self.turn.lock().await;
        let mut open = self.open().await?;
        let after = self.is_in(&mut open).await?;
        if after.record.public_key.version == now.record.public_key.version
            && after.record.server_access == now.record.server_access
        {
            open.kept.keys_left = false;
            self.save(&open).await?;
        }
        Ok(())
    }

    pub async fn remove_artifact_key(
        &self,
        initiator: Initiator,
        key: &str,
    ) -> Result<(), AccountKeyProblem> {
        let session = self.now().await?.0;
        self.audited(
            &session,
            initiator,
            Action::RemoveArtifactKey {
                key: key.to_owned(),
            },
            async {
                let Some(mut versions) = self.owned_keys().await?.remove(key) else {
                    return Ok(());
                };
                versions.sort_by_key(|one| one.key.version);
                for one in &versions {
                    self.remove_version(&versions, one.key.version).await?;
                }
                Ok(())
            },
        )
        .await
    }

    async fn owned_keys(&self) -> Result<BTreeMap<String, Vec<OwnedKey>>, AccountKeyProblem> {
        let mut found: BTreeMap<String, Vec<OwnedKey>> = BTreeMap::new();
        let mut after = None;
        for _ in 0..MOST_PAGES {
            let page = self.world.directory.artifact_keys(after.as_deref()).await?;
            for one in page.items {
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
        session: &Session,
        account: Account<'_>,
        listed: &[OwnedKey],
    ) -> Result<bool, AccountKeyProblem> {
        let mut versions = listed.to_vec();
        versions.sort_by_key(|one| one.key.version);
        let wanted = Wanted {
            account_key_version: account.0.public_key.version,
            server_access: account.0.server_access == ServerAccess::On,
            new_key_for_new_account_key: true,
        };
        let mut changed = false;
        for _ in 0..MOST_STEPS_PER_KEY {
            let Some((newest, older)) = versions.split_last() else {
                return Ok(changed);
            };
            let key = newest.key.key.clone();
            let copies = self.world.copies.of_key(&key).await?;
            let older_locks: Vec<_> = older.iter().map(lock_of).collect();
            let step = next_lock_again_step(LockAgain {
                newest: lock_of(newest),
                older: &older_locks,
                copies: &copies,
                wanted,
            });
            let newest_ref = newest.key.clone();
            match step {
                None if wanted.server_access && newest.server_access == ServerAccess::Off => {
                    let stored = self.add_servers(account, &newest_ref).await?;
                    versions.pop();
                    versions.push(owned(&stored, wanted.account_key_version));
                }
                None => return Ok(changed),
                Some(LockAgainStep::MakeKeyVersion | LockAgainStep::SignKeyAgain) => {
                    let made = self
                        .replace_key(session, account, &newest_ref, wanted.server_access)
                        .await?;
                    versions.push(OwnedKey {
                        key: made.key,
                        revision: 1,
                        server_access: account.0.server_access,
                        account_key_version: wanted.account_key_version,
                    });
                }
                Some(LockAgainStep::SealCopyAgain(artifact)) => {
                    let from = copies
                        .iter()
                        .find(|one| one.artifact == artifact)
                        .map(|one| one.key_version)
                        .ok_or(KeyServiceProblem::Malformed)?;
                    let from = self.key_secret(account, &key, from).await?;
                    let to = self.key_secret(account, &key, newest_ref.version).await?;
                    self.world.copies.seal_again(&artifact, &from, &to).await?;
                }
                Some(LockAgainStep::SignCopyAgain(artifact)) => {
                    let to = self.key_secret(account, &key, newest_ref.version).await?;
                    self.world.copies.sign_again(&artifact, &to).await?;
                }
                Some(LockAgainStep::RemoveKeyVersion(version)) => {
                    self.remove_version(older, version).await?;
                    versions.retain(|one| one.key.version != version);
                }
            }
            changed = true;
        }
        Err(KeyServiceProblem::Unavailable.into())
    }

    async fn stored_version(
        &self,
        key: &str,
        version: u32,
    ) -> Result<ArtifactKey, AccountKeyProblem> {
        let record = self
            .world
            .directory
            .artifact_key(key, Some(version))
            .await?
            .ok_or(AccountKeyProblem::KeyNotFound)?;
        if record.key.key != key || record.key.version != version {
            return Err(AccountKeyProblem::NotTrusted);
        }
        Ok(record)
    }

    async fn key_secret(
        &self,
        account: Account<'_>,
        key: &str,
        version: u32,
    ) -> Result<KeySecret, AccountKeyProblem> {
        let record = self.stored_version(key, version).await?;
        let secret = self.own_artifact_secret(account.0, account.1, &record)?;
        Ok(KeySecret {
            key: record.key,
            secret,
        })
    }

    async fn replace_key(
        &self,
        session: &Session,
        account: Account<'_>,
        newest: &KeyRef,
        servers: bool,
    ) -> Result<KeySecret, AccountKeyProblem> {
        let record = self.stored_version(&newest.key, newest.version).await?;
        self.own_artifact_secret(account.0, account.1, &record)?;
        let people = self.people_who_stay(session, &record).await?;
        self.make_version(
            account,
            KeyRef {
                key: newest.key.clone(),
                version: newest.version + 1,
            },
            Some(record.revision),
            &people,
            servers,
        )
        .await
    }

    async fn people_who_stay(
        &self,
        session: &Session,
        record: &ArtifactKey,
    ) -> Result<Vec<(String, Person)>, AccountKeyProblem> {
        let mut people = Vec::new();
        for one in &record.holders {
            let KeyHolder::Account { account, .. } = &one.holder else {
                continue;
            };
            if *account == session.account
                || !self
                    .world
                    .readers
                    .still_reads(&record.key.key, account)
                    .await?
            {
                continue;
            }
            match self.person_key(session, account).await {
                Ok(person) => people.push((account.clone(), person)),
                Err(AccountKeyProblem::PersonChanged | AccountKeyProblem::PersonNotFound) => {}
                Err(problem) => return Err(problem),
            }
        }
        Ok(people)
    }

    async fn add_servers(
        &self,
        account: Account<'_>,
        newest: &KeyRef,
    ) -> Result<ArtifactKey, AccountKeyProblem> {
        let record = self.stored_version(&newest.key, newest.version).await?;
        let secret = self.own_artifact_secret(account.0, account.1, &record)?;
        if has_servers(&record) {
            return Ok(record);
        }
        let mut holders = record.holders.clone();
        let signing = KeyPairs::of(account.1)?.halves().signing;
        holders.push(self.server_holder(&secret, &record.key, &signing).await?);
        self.save_holders(account, &record, holders).await
    }

    async fn remove_version(
        &self,
        older: &[OwnedKey],
        version: u32,
    ) -> Result<(), AccountKeyProblem> {
        let one = older
            .iter()
            .find(|one| one.key.version == version)
            .ok_or(KeyServiceProblem::Malformed)?;
        let request = RemoveArtifactKeyRequest {
            request_id: new_id(&*self.world.entropy, "request_")?,
            revision: one.revision,
        };
        match self
            .world
            .directory
            .remove_artifact_key(&one.key, &request)
            .await
        {
            Ok(()) | Err(KeyServiceProblem::NotFound) => Ok(()),
            Err(problem) => Err(problem.into()),
        }
    }
}

fn owned(record: &ArtifactKey, account_key_version: u32) -> OwnedKey {
    OwnedKey {
        key: record.key.clone(),
        revision: record.revision,
        server_access: if has_servers(record) {
            ServerAccess::On
        } else {
            ServerAccess::Off
        },
        account_key_version,
    }
}
