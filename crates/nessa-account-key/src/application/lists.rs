use std::ops::Deref;

use nessa_cloud_contract::{
    ArtifactKey, ChangeArtifactKeyRequest, KeyHolder, KeyRef, KeyUse, LockedKey,
    MakeArtifactKeyRequest,
};
use nessa_cloud_sealing::{
    artifact_key_statement, from_text, open_artifact_key, random_id, signed_by, to_text,
    AccountKeys as KeyPairs, ArtifactKeyLock, ArtifactSecret, SealingProblem,
};
use tokio::sync::MutexGuard;

use super::{
    keys::{Here, In, MOST_TRIES},
    line::{Line, Recorded},
    AccountKeys, KeySecret, KeySeen, Person, SeenKey,
};
use crate::domain::{AccountKeyProblem, KeyServiceProblem};

pub(super) struct List {
    record: ArtifactKey,
    secret: Option<ArtifactSecret>,
    signer_counts: bool,
}

impl List {
    pub(super) fn record(&self) -> &ArtifactKey {
        &self.record
    }

    pub(super) fn can_be_opened(&self) -> bool {
        self.secret.is_some()
    }

    pub(super) fn secret(&self) -> Result<&ArtifactSecret, AccountKeyProblem> {
        self.secret.as_ref().ok_or(AccountKeyProblem::KeyChanging)
    }

    pub(super) fn signer_counts(&self) -> bool {
        self.signer_counts
    }

    pub(super) fn is_in_use(&self, here: &Here) -> bool {
        self.is_of_this_version(here) && (self.wants_servers(here) || !has_servers(&self.record))
    }

    fn wants_servers(&self, here: &Here) -> bool {
        let ArtifactKey { key, r#use, .. } = &self.record;
        here.now.wants_servers_on(&key.key, *r#use)
    }

    fn is_of_this_version(&self, here: &Here) -> bool {
        owner_version(&self.record) == Some(here.now.version())
    }

    pub(super) fn into_key(self) -> Result<KeySecret, AccountKeyProblem> {
        Ok(KeySecret {
            secret: self.secret.ok_or(AccountKeyProblem::KeyChanging)?,
            key: self.record.key,
        })
    }
}

pub(super) struct Changing<'a> {
    list: List,
    _turn: MutexGuard<'a, ()>,
}

impl Deref for Changing<'_> {
    type Target = List;

    fn deref(&self) -> &List {
        &self.list
    }
}

pub(super) enum Before<'a> {
    Nothing { key: &'a str, made_for: KeyUse },
    List(&'a Changing<'a>),
}

pub(super) fn owner_version(record: &ArtifactKey) -> Option<u32> {
    record.holders.iter().find_map(|one| match &one.holder {
        KeyHolder::Account {
            account,
            account_key_version,
            ..
        } if *account == record.owner => Some(*account_key_version),
        _ => None,
    })
}

pub(super) fn has_servers(record: &ArtifactKey) -> bool {
    record
        .holders
        .iter()
        .any(|one| matches!(one.holder, KeyHolder::Server { .. }))
}

fn signed_with(record: &ArtifactKey, signing: &[u8; 32]) -> Result<bool, SealingProblem> {
    let statement = artifact_key_statement(
        &record.owner,
        &record.key,
        record.r#use,
        record.revision,
        &record.holders,
    )?;
    Ok(signed_by(
        signing,
        &statement,
        &from_text(&record.signature)?,
    ))
}

fn seen_of(record: &ArtifactKey) -> KeySeen {
    KeySeen {
        account_key_version: owner_version(record).unwrap_or_default(),
        version: record.key.version,
        revision: record.revision,
        signature: record.signature.clone(),
    }
}

impl AccountKeys {
    async fn sees(&self, line: &Line, record: &ArtifactKey) -> Result<KeySeen, AccountKeyProblem> {
        let key = SeenKey {
            account: &line.session().account,
            owner: &record.owner,
            key: &record.key.key,
        };
        let keeps = self
            .world
            .keys_seen
            .keep_the_newer(line.generation(), key, seen_of(record));
        line.store(keeps).await
    }

    async fn notes_list(
        &self,
        here: &Here,
        record: &ArtifactKey,
        version: Option<u32>,
    ) -> Result<bool, AccountKeyProblem> {
        let kept = self.sees(&here.line, record).await?;
        let is_earlier = version.is_some_and(|version| version < kept.version);
        Ok(is_earlier || kept == seen_of(record))
    }

    async fn has_written(
        &self,
        here: &Here,
        record: ArtifactKey,
        secret: ArtifactSecret,
    ) -> Result<List, AccountKeyProblem> {
        let newest = self.sees(&here.line, &record).await?;
        if !newest.may_be_after(&seen_of(&record)) {
            return Err(KeyServiceProblem::Unavailable.into());
        }
        Ok(List {
            record,
            secret: Some(secret),
            signer_counts: true,
        })
    }

    async fn newest_seen(
        &self,
        here: &Here,
        owner: &str,
        key: &str,
    ) -> Result<Option<KeySeen>, AccountKeyProblem> {
        let account = &here.line.session().account;
        let key = SeenKey {
            account,
            owner,
            key,
        };
        here.line
            .store(self.world.keys_seen.newest(here.line.generation(), key))
            .await
    }

    async fn newest_record(
        &self,
        here: &Here,
        owner: &str,
        key: &str,
    ) -> Result<Option<ArtifactKey>, AccountKeyProblem> {
        let seen = self.newest_seen(here, owner, key).await?;
        let Some(record) = here.line.artifact_key(key, None).await? else {
            return if seen.is_some() {
                Err(AccountKeyProblem::KeyNotFound)
            } else {
                Ok(None)
            };
        };
        if record.key.key != key || record.owner != owner {
            return Err(AccountKeyProblem::NotTrusted);
        }
        if seen.is_some_and(|seen| !seen_of(&record).may_be_after(&seen)) {
            return Err(KeyServiceProblem::Unavailable.into());
        }
        Ok(Some(record))
    }

    async fn record_of_version(
        &self,
        here: &Here,
        owner: &str,
        key: &str,
        version: u32,
    ) -> Result<ArtifactKey, AccountKeyProblem> {
        let seen = self.newest_seen(here, owner, key).await?;
        let record = here
            .line
            .artifact_key(key, Some(version))
            .await?
            .ok_or(AccountKeyProblem::KeyNotFound)?;
        if record.key.key != key || record.key.version != version || record.owner != owner {
            return Err(AccountKeyProblem::NotTrusted);
        }
        let is_earlier = |seen: &KeySeen| version < seen.version;
        if seen.is_some_and(|seen| !is_earlier(&seen) && !seen_of(&record).may_be_after(&seen)) {
            return Err(KeyServiceProblem::Unavailable.into());
        }
        Ok(record)
    }

    fn own_list(&self, here: &Here, record: ArtifactKey) -> Result<List, AccountKeyProblem> {
        let version = owner_version(&record).ok_or(AccountKeyProblem::NotTrusted)?;
        if here.now.skips(version) {
            return Ok(List {
                record,
                secret: None,
                signer_counts: false,
            });
        }
        Ok(List {
            signer_counts: version >= here.oldest_that_counts,
            secret: Some(own_artifact_secret(&here.now, &record)?),
            record,
        })
    }

    pub(super) async fn own_newest(
        &self,
        here: &Here,
        key: &str,
    ) -> Result<Option<List>, AccountKeyProblem> {
        for _ in 0..MOST_TRIES {
            let owner = &here.line.session().account;
            let Some(record) = self.newest_record(here, owner, key).await? else {
                return Ok(None);
            };
            let list = self.own_list(here, record)?;
            if !list.is_of_this_version(here) || self.notes_list(here, &list.record, None).await? {
                return Ok(Some(list));
            }
        }
        Err(KeyServiceProblem::Unavailable.into())
    }

    pub(super) async fn own_newest_in_use(
        &self,
        here: &Here,
        key: &str,
    ) -> Result<Option<List>, AccountKeyProblem> {
        let found = self.own_newest(here, key).await?;
        self.doubts_unless_it_fits(here, found.as_ref()).await?;
        Ok(found)
    }

    pub(super) async fn own_newest_to_change(
        &self,
        here: &Here,
        key: &str,
    ) -> Result<Option<Changing<'_>>, AccountKeyProblem> {
        let turn = self.lists.lock().await;
        let found = self.own_newest(here, key).await?;
        Ok(found.map(|list| Changing { list, _turn: turn }))
    }

    pub(super) async fn doubts_unless_it_fits(
        &self,
        here: &Here,
        found: Option<&List>,
    ) -> Result<(), AccountKeyProblem> {
        let fits = found.is_none_or(|list| {
            list.is_in_use(here) && has_servers(&list.record) == list.wants_servers(here)
        });
        if !fits {
            self.doubts(here).await?;
        }
        Ok(())
    }

    pub(super) async fn own_version(
        &self,
        here: &Here,
        key: &str,
        version: u32,
    ) -> Result<List, AccountKeyProblem> {
        let owner = &here.line.session().account;
        for _ in 0..MOST_TRIES {
            let record = self.record_of_version(here, owner, key, version).await?;
            let list = self.own_list(here, record)?;
            if !list.signer_counts || self.notes_list(here, &list.record, Some(version)).await? {
                return Ok(list);
            }
        }
        Err(KeyServiceProblem::Unavailable.into())
    }

    pub(super) async fn shared_list(
        &self,
        here: &Here,
        owner: &str,
        key: &str,
        version: Option<u32>,
    ) -> Result<List, AccountKeyProblem> {
        for _ in 0..MOST_TRIES {
            let record = match version {
                Some(version) => self.record_of_version(here, owner, key, version).await?,
                None => self
                    .newest_record(here, owner, key)
                    .await?
                    .ok_or(AccountKeyProblem::KeyNotFound)?,
            };
            let secret = self.shared_artifact_secret(here, &record).await?;
            if self.notes_list(here, &record, version).await? {
                return Ok(List {
                    record,
                    secret: Some(secret),
                    signer_counts: true,
                });
            }
        }
        Err(KeyServiceProblem::Unavailable.into())
    }

    async fn shared_artifact_secret(
        &self,
        here: &Here,
        record: &ArtifactKey,
    ) -> Result<ArtifactSecret, AccountKeyProblem> {
        let owner = self.person_key(here, &record.owner).await?;
        let version = owner_version(record).ok_or(AccountKeyProblem::NotTrusted)?;
        if version < owner.version {
            return Err(KeyServiceProblem::Unavailable.into());
        }
        if version > owner.version || !signed_with(record, &owner.halves.signing)? {
            return Err(AccountKeyProblem::NotTrusted);
        }
        let mine = record
            .holders
            .iter()
            .find_map(|one| match &one.holder {
                KeyHolder::Account {
                    account,
                    account_key_version,
                    ..
                } if *account == here.line.session().account => Some(*account_key_version),
                _ => None,
            })
            .ok_or(AccountKeyProblem::KeyNotFound)?;
        let keys = here.now.keys_of(mine)?;
        open_held(record, &here.line.session().account, mine, &keys)
    }

    pub(super) async fn make_version(
        &self,
        on: &Recorded,
        here: &Here,
        before: Before<'_>,
        people: &[(String, Person)],
    ) -> Result<List, AccountKeyProblem> {
        let (key, version, made_for, previous_revision) = match before {
            Before::Nothing { key, made_for } => (key, 0, made_for, None),
            Before::List(changing) => {
                let record = changing.record();
                (
                    record.key.key.as_str(),
                    record.key.version,
                    record.r#use,
                    Some(record.revision),
                )
            }
        };
        let key = KeyRef {
            key: key.to_owned(),
            version: version.checked_add(1).ok_or(KeyServiceProblem::Malformed)?,
        };
        let now = &here.now;
        let account = &now.record;
        let owner = account.public_key.account.as_str();
        let keys = KeyPairs::of(&now.own.secret)?;
        let me = Person {
            version: account.public_key.version,
            halves: keys.halves(),
        };
        let secret = ArtifactSecret::random(&*self.world.entropy)?;
        let mut holders = vec![self.holder(&secret, &key, owner, owner, &me)?];
        for (account, person) in people {
            holders.push(self.holder(&secret, &key, owner, account, person)?);
        }
        if now.wants_servers_on(&key.key, made_for) {
            holders.push(
                self.server_holder(on, here, &secret, &key, &me.halves.signing)
                    .await?,
            );
        }
        let request = MakeArtifactKeyRequest {
            request_id: random_id(&*self.world.entropy, "request_")?,
            signature: to_text(
                &keys.sign(&artifact_key_statement(owner, &key, made_for, 1, &holders)?),
            ),
            key: key.clone(),
            r#use: made_for,
            previous_revision,
            holders,
        };
        let stored = here.line.make_artifact_key(on, &request).await?;
        let written = ArtifactKey {
            owner: owner.to_owned(),
            r#use: made_for,
            key,
            revision: 1,
            holders: request.holders,
            signature: request.signature,
        };
        if stored != written {
            return Err(KeyServiceProblem::Malformed.into());
        }
        self.has_written(here, written, secret).await
    }

    pub(super) async fn save_holders(
        &self,
        on: &Recorded,
        here: &Here,
        list: &Changing<'_>,
        holders: Vec<LockedKey>,
    ) -> Result<List, AccountKeyProblem> {
        if !list.is_in_use(here) {
            return Err(AccountKeyProblem::KeyChanging);
        }
        self.write_holders(on, here, list, holders).await
    }

    pub(super) async fn sign_again(
        &self,
        on: &Recorded,
        here: &Here,
        list: &Changing<'_>,
        people: &[(String, Person)],
    ) -> Result<List, AccountKeyProblem> {
        let (secret, record) = (list.secret()?, list.record());
        let owner = record.owner.as_str();
        let me = Person {
            version: here.now.version(),
            halves: KeyPairs::of(&here.now.own.secret)?.halves(),
        };
        let mut holders = vec![self.holder(secret, &record.key, owner, owner, &me)?];
        for (account, person) in people {
            holders.push(self.holder(secret, &record.key, owner, account, person)?);
        }
        self.write_holders(on, here, list, holders).await
    }

    async fn write_holders(
        &self,
        on: &Recorded,
        here: &Here,
        list: &Changing<'_>,
        holders: Vec<LockedKey>,
    ) -> Result<List, AccountKeyProblem> {
        let record = list.record();
        let keys = KeyPairs::of(&here.now.own.secret)?;
        let next = record.revision.saturating_add(1);
        let statement =
            artifact_key_statement(&record.owner, &record.key, record.r#use, next, &holders)?;
        let request = ChangeArtifactKeyRequest {
            request_id: random_id(&*self.world.entropy, "request_")?,
            revision: record.revision,
            signature: to_text(&keys.sign(&statement)),
            holders,
        };
        let stored = here
            .line
            .change_artifact_key(on, &record.key, &request)
            .await?;
        let written = ArtifactKey {
            revision: next,
            holders: request.holders,
            signature: request.signature,
            ..record.clone()
        };
        if stored != written {
            return Err(KeyServiceProblem::Malformed.into());
        }
        self.has_written(here, written, list.secret()?.clone())
            .await
    }
}

fn own_artifact_secret(
    now: &In,
    record: &ArtifactKey,
) -> Result<ArtifactSecret, AccountKeyProblem> {
    let account = &now.record;
    let mine = &account.public_key.account;
    let version = owner_version(record).ok_or(AccountKeyProblem::NotTrusted)?;
    if record.owner != *mine || version > account.public_key.version {
        return Err(AccountKeyProblem::NotTrusted);
    }
    let keys = now.keys_of(version)?;
    if !signed_with(record, &keys.halves().signing)? {
        return Err(AccountKeyProblem::NotTrusted);
    }
    open_held(record, mine, version, &keys)
}

fn open_held(
    record: &ArtifactKey,
    account: &str,
    account_key_version: u32,
    keys: &KeyPairs,
) -> Result<ArtifactSecret, AccountKeyProblem> {
    let locked = record
        .holders
        .iter()
        .find_map(|one| match &one.holder {
            KeyHolder::Account { account: held, .. } if held == account => Some(&one.locked),
            _ => None,
        })
        .ok_or(AccountKeyProblem::KeyNotFound)?;
    Ok(open_artifact_key(
        keys.sealing_secret(),
        ArtifactKeyLock {
            key: &record.key,
            owner: &record.owner,
            account,
            account_key_version,
        },
        locked,
    )?)
}
