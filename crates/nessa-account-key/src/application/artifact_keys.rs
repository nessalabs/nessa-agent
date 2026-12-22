use nessa_cloud_contract::{
    ArtifactKey, ChangeArtifactKeyRequest, ContentsDigest, KeyHolder, KeyRef,
    LockForServersRequest, LockedKey, MakeArtifactKeyRequest,
};
use nessa_cloud_sealing::{
    artifact_key_statement, copy_statement, from_text, lock_artifact_key, open_artifact_key,
    signed_by, to_text, AccountKeys as KeyPairs, ArtifactKeyLock, ArtifactSecret, CopyStatement,
    SealingProblem,
};

use super::{
    keys::{Here, In},
    AccountKeys, Action, Caller, Initiator, KeySecret, Person,
};
use crate::domain::{
    check_code, earlier_secret, follows, halves_of, new_id, AccountKeyProblem, KeyServiceProblem,
    LONGEST_CHAIN_MS, MOST_VERSIONS_BEHIND,
};

const MOST_TRIES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeySeen {
    pub version: u32,
    pub revision: u64,
}

pub(super) fn owner_version(record: &ArtifactKey) -> Option<u32> {
    record.holders.iter().find_map(|one| match &one.holder {
        KeyHolder::Account {
            account,
            account_key_version,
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

pub(super) fn signed_with(
    record: &ArtifactKey,
    signing: &[u8; 32],
) -> Result<bool, SealingProblem> {
    let statement =
        artifact_key_statement(&record.owner, &record.key, record.revision, &record.holders)?;
    Ok(signed_by(
        signing,
        &statement,
        &from_text(&record.signature)?,
    ))
}

fn seen_of(record: &ArtifactKey) -> KeySeen {
    KeySeen {
        version: record.key.version,
        revision: record.revision,
    }
}

fn is_recent(version: Option<u32>, now: &In) -> bool {
    version.is_some_and(|version| now.version().saturating_sub(version) <= 1)
}

fn older(record: &ArtifactKey, seen: Option<KeySeen>) -> bool {
    seen.is_some_and(|seen| {
        record.key.version < seen.version
            || (record.key.version == seen.version && record.revision < seen.revision)
    })
}

#[derive(Clone, Copy, Debug)]
pub struct UnsignedCopy<'a> {
    pub gateway: &'a str,
    pub artifact: &'a str,
    pub revision: u64,
    pub key: &'a KeyRef,
    pub details: &'a str,
    pub contents: &'a ContentsDigest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopySignature {
    pub account_key_version: u32,
    pub signature: String,
}

impl UnsignedCopy<'_> {
    fn statement(&self, owner: &str, account_key_version: u32) -> Result<Vec<u8>, SealingProblem> {
        copy_statement(CopyStatement {
            owner,
            gateway: self.gateway,
            artifact: self.artifact,
            revision: self.revision,
            key: self.key,
            account_key_version,
            details: self.details,
            contents: self.contents,
        })
    }
}

impl AccountKeys {
    pub(super) fn own_artifact_secret(
        &self,
        now: &In,
        record: &ArtifactKey,
    ) -> Result<ArtifactSecret, AccountKeyProblem> {
        let account = &now.record;
        let mine = &account.public_key.account;
        let version = owner_version(record).ok_or(AccountKeyProblem::NotTrusted)?;
        if record.owner != *mine || version > account.public_key.version {
            return Err(AccountKeyProblem::NotTrusted);
        }
        let keys = KeyPairs::of(&earlier_secret(account, &now.secret, version)?)?;
        if !signed_with(record, &keys.halves().signing)? {
            return Err(AccountKeyProblem::NotTrusted);
        }
        open_held(record, mine, version, &keys)
    }

    pub(super) fn holder(
        &self,
        secret: &ArtifactSecret,
        key: &KeyRef,
        owner: &str,
        account: &str,
        person: &Person,
    ) -> Result<LockedKey, AccountKeyProblem> {
        Ok(LockedKey {
            holder: KeyHolder::Account {
                account: account.to_owned(),
                account_key_version: person.version,
            },
            locked: lock_artifact_key(
                &*self.world.entropy,
                secret,
                ArtifactKeyLock {
                    key,
                    owner,
                    account,
                    account_key_version: person.version,
                },
                &person.halves.sealing,
            )?,
        })
    }

    pub(super) async fn server_holder(
        &self,
        secret: &ArtifactSecret,
        key: &KeyRef,
        signing: &[u8; 32],
    ) -> Result<LockedKey, AccountKeyProblem> {
        let lock = self
            .world
            .directory
            .lock_for_servers(&LockForServersRequest {
                key: key.clone(),
                secret: to_text(secret.expose()),
                signing: to_text(signing),
            })
            .await?;
        Ok(LockedKey {
            holder: KeyHolder::Server {
                master_key: lock.master_key,
            },
            locked: lock.locked,
        })
    }

    pub(super) async fn make_version(
        &self,
        now: &In,
        key: KeyRef,
        previous_revision: Option<u64>,
        people: &[(String, Person)],
    ) -> Result<KeySecret, AccountKeyProblem> {
        let account = &now.record;
        let owner = account.public_key.account.as_str();
        let keys = KeyPairs::of(&now.secret)?;
        let me = Person {
            version: account.public_key.version,
            halves: keys.halves(),
        };
        let secret = ArtifactSecret::random(&*self.world.entropy)?;
        let mut holders = vec![self.holder(&secret, &key, owner, owner, &me)?];
        for (account, person) in people {
            holders.push(self.holder(&secret, &key, owner, account, person)?);
        }
        if now.has_servers() {
            holders.push(
                self.server_holder(&secret, &key, &me.halves.signing)
                    .await?,
            );
        }
        let request = MakeArtifactKeyRequest {
            request_id: new_id(&*self.world.entropy, "request_")?,
            signature: to_text(&keys.sign(&artifact_key_statement(owner, &key, 1, &holders)?)),
            key: key.clone(),
            previous_revision,
            holders,
        };
        let mut answer = self.world.directory.make_artifact_key(&request).await;
        if matches!(answer, Err(KeyServiceProblem::Unavailable)) {
            answer = self.world.directory.make_artifact_key(&request).await;
        }
        let stored = answer?;
        if stored.key != key || stored.holders != request.holders {
            return Err(KeyServiceProblem::Malformed.into());
        }
        Ok(KeySecret { key, secret })
    }

    pub(super) async fn save_holders(
        &self,
        now: &In,
        record: &ArtifactKey,
        holders: Vec<LockedKey>,
    ) -> Result<ArtifactKey, AccountKeyProblem> {
        let keys = KeyPairs::of(&now.secret)?;
        let next = record.revision.saturating_add(1);
        let statement = artifact_key_statement(&record.owner, &record.key, next, &holders)?;
        let request = ChangeArtifactKeyRequest {
            request_id: new_id(&*self.world.entropy, "request_")?,
            revision: record.revision,
            signature: to_text(&keys.sign(&statement)),
            holders,
        };
        let directory = &self.world.directory;
        let mut answer = directory.change_artifact_key(&record.key, &request).await;
        if matches!(answer, Err(KeyServiceProblem::Unavailable)) {
            answer = directory.change_artifact_key(&record.key, &request).await;
        }
        let stored = answer?;
        if stored.holders != request.holders || stored.revision != next {
            return Err(KeyServiceProblem::Malformed.into());
        }
        Ok(stored)
    }

    pub async fn artifact_key_for(
        &self,
        initiator: Initiator,
        key: &str,
        seen: Option<KeySeen>,
    ) -> Result<(KeySecret, KeySeen), AccountKeyProblem> {
        let here = self.here().await?;
        if let Some(found) = self.newest_own_key(&here, key, seen).await? {
            return Ok(found);
        }
        if seen.is_some() {
            return Err(AccountKeyProblem::KeyNotFound);
        }
        let first = KeyRef {
            key: key.to_owned(),
            version: 1,
        };
        let action = Action::MakeArtifactKey {
            key: key.to_owned(),
        };
        self.audited(&here.session, initiator, action, async {
            match self.make_version(&here.now, first, None, &[]).await {
                Ok(_) | Err(AccountKeyProblem::Service(KeyServiceProblem::Changed { .. })) => {
                    Ok(())
                }
                Err(problem) => Err(problem),
            }
        })
        .await?;
        let after = self.here().await?;
        if after.session != here.session {
            return Err(AccountKeyProblem::NotConnected);
        }
        if after.now.settled() != here.now.settled() {
            self.settles(&after, None).await?;
        }
        self.newest_own_key(&after, key, None)
            .await?
            .ok_or(AccountKeyProblem::KeyNotFound)
    }

    async fn newest_own_key(
        &self,
        here: &Here,
        key: &str,
        seen: Option<KeySeen>,
    ) -> Result<Option<(KeySecret, KeySeen)>, AccountKeyProblem> {
        let Some(record) = self.world.directory.artifact_key(key, None).await? else {
            return Ok(None);
        };
        if record.key.key != key {
            return Err(AccountKeyProblem::NotTrusted);
        }
        let secret = self.own_artifact_secret(&here.now, &record)?;
        if older(&record, seen) {
            return Err(KeyServiceProblem::Unavailable.into());
        }
        let no_longer_wanted = has_servers(&record) && !here.now.has_servers();
        if no_longer_wanted || owner_version(&record) != Some(here.now.version()) {
            self.settles(here, None).await?;
            return Err(AccountKeyProblem::KeyChanging);
        }
        self.still(&here.session, here.generation)?;
        let seen = seen_of(&record);
        let key = record.key;
        Ok(Some((KeySecret { key, secret }, seen)))
    }

    pub async fn people_with_key(&self, key: &str) -> Result<Vec<String>, AccountKeyProblem> {
        let here = self.here().await?;
        let record = self
            .world
            .directory
            .artifact_key(key, None)
            .await?
            .ok_or(AccountKeyProblem::KeyNotFound)?;
        self.own_artifact_secret(&here.now, &record)?;
        Ok(record
            .holders
            .iter()
            .filter_map(|one| match &one.holder {
                KeyHolder::Account { account, .. } if *account != record.owner => {
                    Some(account.clone())
                }
                _ => None,
            })
            .collect())
    }

    pub async fn check_code(&self, person: &str) -> Result<String, AccountKeyProblem> {
        let here = self.here().await?;
        let halves = if person == here.session.account {
            KeyPairs::of(&here.now.secret)?.halves()
        } else {
            self.person_key(&here, person).await?.halves
        };
        Ok(check_code(person, &halves))
    }

    pub async fn sign_copy(
        &self,
        copy: UnsignedCopy<'_>,
    ) -> Result<CopySignature, AccountKeyProblem> {
        let here = self.here().await?;
        let account_key_version = here.now.version();
        let statement = copy.statement(&here.session.account, account_key_version)?;
        Ok(CopySignature {
            account_key_version,
            signature: to_text(&KeyPairs::of(&here.now.secret)?.sign(&statement)),
        })
    }

    pub async fn copy_is_signed(
        &self,
        owner: &str,
        copy: UnsignedCopy<'_>,
        signed: &CopySignature,
    ) -> Result<bool, AccountKeyProblem> {
        let here = self.here().await?;
        let version = signed.account_key_version;
        let signing = if owner == here.session.account {
            if version > here.now.version() {
                return Ok(false);
            }
            if !is_recent(Some(version), &here.now) {
                return Err(AccountKeyProblem::KeyChanging);
            }
            let secret = earlier_secret(&here.now.record, &here.now.secret, version)?;
            KeyPairs::of(&secret)?.halves().signing
        } else {
            let person = self.person_key(&here, owner).await?;
            if version < person.version {
                return Err(KeyServiceProblem::Unavailable.into());
            }
            if version > person.version {
                return Ok(false);
            }
            person.halves.signing
        };
        let signature = from_text(&signed.signature)?;
        Ok(signed_by(
            &signing,
            &copy.statement(owner, version)?,
            &signature,
        ))
    }

    pub async fn open_artifact_key(
        &self,
        owner: &str,
        key: &str,
        version: Option<u32>,
        seen: Option<KeySeen>,
    ) -> Result<(KeySecret, KeySeen), AccountKeyProblem> {
        let here = self.here().await?;
        let record = self
            .world
            .directory
            .artifact_key(key, version)
            .await?
            .ok_or(AccountKeyProblem::KeyNotFound)?;
        let other_version = version.is_some_and(|version| version != record.key.version);
        if record.key.key != key || record.owner != owner || other_version {
            return Err(AccountKeyProblem::NotTrusted);
        }
        if version.is_none() && older(&record, seen) {
            return Err(KeyServiceProblem::Unavailable.into());
        }
        let secret = if owner == here.session.account {
            if version.is_none() && !is_recent(owner_version(&record), &here.now) {
                return Err(AccountKeyProblem::KeyChanging);
            }
            self.own_artifact_secret(&here.now, &record)?
        } else {
            self.shared_artifact_secret(&here, &record).await?
        };
        self.still(&here.session, here.generation)?;
        let seen = seen_of(&record);
        let key = record.key;
        Ok((KeySecret { key, secret }, seen))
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
                } if *account == here.session.account => Some(*account_key_version),
                _ => None,
            })
            .ok_or(AccountKeyProblem::KeyNotFound)?;
        let keys = KeyPairs::of(&earlier_secret(&here.now.record, &here.now.secret, mine)?)?;
        open_held(record, &here.session.account, mine, &keys)
    }

    pub(super) async fn person_key(
        &self,
        here: &Here,
        person: &str,
    ) -> Result<Person, AccountKeyProblem> {
        self.read_person(here, person, None).await
    }

    async fn read_person(
        &self,
        here: &Here,
        person: &str,
        agreed: Option<&str>,
    ) -> Result<Person, AccountKeyProblem> {
        let account = &here.session.account;
        let people = &self.world.people;
        let known = people.person(here.generation, account, person).await?;
        let newest = self
            .world
            .directory
            .account_public_key(person, None)
            .await?
            .ok_or(AccountKeyProblem::PersonNotFound)?;
        if newest.account != person {
            return Err(AccountKeyProblem::NotTrusted);
        }
        let key = Person {
            version: newest.version,
            halves: halves_of(&newest)?,
        };
        let code = check_code(person, &key.halves);
        let changed = || AccountKeyProblem::PersonChanged { code: code.clone() };
        match (&known, agreed) {
            (Some(known), _) if *known == key => return Ok(key),
            (_, Some(agreed)) if agreed == code => {}
            (_, Some(_)) => return Err(changed()),
            (Some(known), None) => {
                if key.version < known.version {
                    return Err(KeyServiceProblem::Unavailable.into());
                }
                if key.version == known.version
                    || !self.leads_on(person, known, key.version).await?
                {
                    return Err(changed());
                }
            }
            (None, None) => {}
        }
        let action = Action::TrustPerson {
            person: person.to_owned(),
            version: key.version,
        };
        self.audited(&here.session, Initiator::Upkeep, action, async {
            self.still(&here.session, here.generation)?;
            if people.trust(here.generation, account, person, &key).await? {
                Ok(())
            } else {
                Err(AccountKeyProblem::TooManyPeople)
            }
        })
        .await?;
        Ok(key)
    }

    async fn leads_on(
        &self,
        person: &str,
        known: &Person,
        newest: u32,
    ) -> Result<bool, AccountKeyProblem> {
        if newest - known.version > MOST_VERSIONS_BEHIND {
            return Ok(false);
        }
        let started = self.world.clock.now_ms();
        let mut halves = known.halves;
        for version in known.version + 1..=newest {
            if self.world.clock.now_ms().saturating_sub(started) > LONGEST_CHAIN_MS {
                return Err(KeyServiceProblem::Unavailable.into());
            }
            let next = self
                .world
                .directory
                .account_public_key(person, Some(version))
                .await?
                .ok_or(KeyServiceProblem::Malformed)?;
            if next.version != version || next.account != person {
                return Err(KeyServiceProblem::Malformed.into());
            }
            if !follows(&halves, &next)? {
                return Ok(false);
            }
            halves = halves_of(&next)?;
        }
        Ok(true)
    }

    pub async fn trust_person_again(
        &self,
        caller: Caller,
        person: &str,
        code: &str,
    ) -> Result<(), AccountKeyProblem> {
        let here = self.here().await?;
        self.audited(
            &here.session,
            Initiator::Person(caller),
            Action::TrustPersonAgain {
                person: person.to_owned(),
            },
            async {
                self.read_person(&here, person, Some(code)).await?;
                Ok(())
            },
        )
        .await
    }

    pub async fn share_artifact_key(
        &self,
        caller: Caller,
        key: &str,
        person: &str,
    ) -> Result<(), AccountKeyProblem> {
        let here = self.here().await?;
        self.audited(
            &here.session,
            Initiator::Person(caller),
            Action::ShareArtifactKey {
                key: key.to_owned(),
                person: person.to_owned(),
            },
            async {
                if person == here.session.account {
                    return Err(AccountKeyProblem::NotAllowed);
                }
                let trusted = self.person_key(&here, person).await?;
                self.change_holders(&here.now, key, |record, secret| {
                    let is_named = record.holders.iter().any(|one| {
                        matches!(&one.holder, KeyHolder::Account { account, account_key_version }
                            if account == person && *account_key_version == trusted.version)
                    });
                    if is_named {
                        return Ok(None);
                    }
                    let mut holders = without(record, person);
                    holders.push(self.holder(
                        secret,
                        &record.key,
                        &record.owner,
                        person,
                        &trusted,
                    )?);
                    Ok(Some(holders))
                })
                .await
            },
        )
        .await
    }

    pub async fn stop_sharing_artifact_key(
        &self,
        caller: Caller,
        key: &str,
        person: &str,
    ) -> Result<(), AccountKeyProblem> {
        let here = self.here().await?;
        self.audited(
            &here.session,
            Initiator::Person(caller),
            Action::StopSharingArtifactKey {
                key: key.to_owned(),
                person: person.to_owned(),
            },
            async {
                if person == here.session.account {
                    return Err(AccountKeyProblem::NotAllowed);
                }
                self.change_holders(&here.now, key, |record, _| {
                    let holders = without(record, person);
                    Ok((holders.len() != record.holders.len()).then_some(holders))
                })
                .await
            },
        )
        .await
    }

    async fn change_holders(
        &self,
        now: &In,
        key: &str,
        decide: impl Fn(
            &ArtifactKey,
            &ArtifactSecret,
        ) -> Result<Option<Vec<LockedKey>>, AccountKeyProblem>,
    ) -> Result<(), AccountKeyProblem> {
        for _ in 0..MOST_TRIES {
            let record = self
                .world
                .directory
                .artifact_key(key, None)
                .await?
                .ok_or(AccountKeyProblem::KeyNotFound)?;
            if record.key.key != key {
                return Err(AccountKeyProblem::NotTrusted);
            }
            let secret = self.own_artifact_secret(now, &record)?;
            if owner_version(&record) != Some(now.version()) {
                return Err(AccountKeyProblem::KeyChanging);
            }
            let Some(holders) = decide(&record, &secret)? else {
                return Ok(());
            };
            match self.save_holders(now, &record, holders).await {
                Ok(_) => return Ok(()),
                Err(AccountKeyProblem::Service(KeyServiceProblem::Changed { .. })) => {}
                Err(problem) => return Err(problem),
            }
        }
        Err(KeyServiceProblem::Unavailable.into())
    }
}

fn without(record: &ArtifactKey, person: &str) -> Vec<LockedKey> {
    record
        .holders
        .iter()
        .filter(
            |one| !matches!(&one.holder, KeyHolder::Account { account, .. } if account == person),
        )
        .cloned()
        .collect()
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
