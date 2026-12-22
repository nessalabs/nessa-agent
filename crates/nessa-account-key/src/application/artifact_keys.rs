use nessa_cloud_contract::{
    AccountKey, ArtifactKey, ChangeArtifactKeyRequest, ContentsDigest, KeyHolder, KeyRef,
    LockForServersRequest, LockedKey, MakeArtifactKeyRequest, ServerAccess,
};
use nessa_cloud_sealing::{
    artifact_key_statement, copy_statement, from_text, lock_artifact_key, open_artifact_key,
    signed_by, to_text, AccountKeys as KeyPairs, AccountSecret, ArtifactKeyLock, ArtifactSecret,
    CopyStatement, SealingProblem,
};

use super::{keys::In, AccountKeys, Action, Caller, Initiator, KeySecret, Person, Session};
use crate::domain::{
    check_code, earlier_secret, follows, halves_of, new_id, AccountKeyProblem, KeyServiceProblem,
};

const MOST_TRIES: usize = 4;
const MOST_VERSIONS_BEHIND: u32 = 256;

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
        account: &AccountKey,
        newest: &AccountSecret,
        record: &ArtifactKey,
    ) -> Result<ArtifactSecret, AccountKeyProblem> {
        let mine = &account.public_key.account;
        let version = owner_version(record).ok_or(AccountKeyProblem::NotTrusted)?;
        if record.owner != *mine || version > account.public_key.version {
            return Err(AccountKeyProblem::NotTrusted);
        }
        let keys = KeyPairs::of(&earlier_secret(account, newest, version)?)?;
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
        now: (&AccountKey, &AccountSecret),
        key: KeyRef,
        previous_revision: Option<u64>,
        people: &[(String, Person)],
        servers: bool,
    ) -> Result<KeySecret, AccountKeyProblem> {
        let (account, account_secret) = now;
        let owner = account.public_key.account.as_str();
        let keys = KeyPairs::of(account_secret)?;
        let me = Person {
            version: account.public_key.version,
            halves: keys.halves(),
        };
        let secret = ArtifactSecret::random(&*self.world.entropy)?;
        let mut holders = vec![self.holder(&secret, &key, owner, owner, &me)?];
        for (account, person) in people {
            holders.push(self.holder(&secret, &key, owner, account, person)?);
        }
        if servers {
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
        now: (&AccountKey, &AccountSecret),
        record: &ArtifactKey,
        holders: Vec<LockedKey>,
    ) -> Result<ArtifactKey, AccountKeyProblem> {
        let keys = KeyPairs::of(now.1)?;
        let statement =
            artifact_key_statement(&record.owner, &record.key, record.revision + 1, &holders)?;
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
        if stored.holders != request.holders || stored.revision != record.revision + 1 {
            return Err(KeyServiceProblem::Malformed.into());
        }
        Ok(stored)
    }

    pub async fn artifact_key_for(
        &self,
        initiator: Initiator,
        key: &str,
    ) -> Result<KeySecret, AccountKeyProblem> {
        let (session, now) = self.now().await?;
        if let Some(found) = self.newest_own_key(&now, key).await? {
            return Ok(found);
        }
        self.audited(
            &session,
            initiator,
            Action::MakeArtifactKey {
                key: key.to_owned(),
            },
            async {
                let first = KeyRef {
                    key: key.to_owned(),
                    version: 1,
                };
                let servers = now.record.server_access == ServerAccess::On;
                let made = self
                    .make_version((&now.record, &now.secret), first, None, &[], servers)
                    .await;
                match made {
                    Err(AccountKeyProblem::Service(KeyServiceProblem::Changed { .. })) => self
                        .newest_own_key(&now, key)
                        .await?
                        .ok_or(AccountKeyProblem::KeyNotFound),
                    made => made,
                }
            },
        )
        .await
    }

    async fn newest_own_key(
        &self,
        now: &In,
        key: &str,
    ) -> Result<Option<KeySecret>, AccountKeyProblem> {
        let Some(record) = self.world.directory.artifact_key(key, None).await? else {
            return Ok(None);
        };
        if record.key.key != key {
            return Err(AccountKeyProblem::NotTrusted);
        }
        let secret = self.own_artifact_secret(&now.record, &now.secret, &record)?;
        if owner_version(&record) != Some(now.record.public_key.version) {
            return Err(AccountKeyProblem::KeyChanging);
        }
        Ok(Some(KeySecret {
            key: record.key,
            secret,
        }))
    }

    pub async fn people_with_key(&self, key: &str) -> Result<Vec<String>, AccountKeyProblem> {
        let (_, now) = self.now().await?;
        let record = self
            .world
            .directory
            .artifact_key(key, None)
            .await?
            .ok_or(AccountKeyProblem::KeyNotFound)?;
        self.own_artifact_secret(&now.record, &now.secret, &record)?;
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
        let (session, now) = self.now().await?;
        let halves = if person == session.account {
            KeyPairs::of(&now.secret)?.halves()
        } else {
            self.person_key(&session, person).await?.halves
        };
        Ok(check_code(person, &halves))
    }

    pub async fn sign_copy(
        &self,
        copy: UnsignedCopy<'_>,
    ) -> Result<CopySignature, AccountKeyProblem> {
        let (session, now) = self.now().await?;
        let account_key_version = now.record.public_key.version;
        let statement = copy.statement(&session.account, account_key_version)?;
        Ok(CopySignature {
            account_key_version,
            signature: to_text(&KeyPairs::of(&now.secret)?.sign(&statement)),
        })
    }

    pub async fn copy_is_signed(
        &self,
        owner: &str,
        copy: UnsignedCopy<'_>,
        signed: &CopySignature,
    ) -> Result<bool, AccountKeyProblem> {
        let (session, now) = self.now().await?;
        let version = signed.account_key_version;
        let signing = if owner == session.account {
            if version > now.record.public_key.version {
                return Ok(false);
            }
            let secret = earlier_secret(&now.record, &now.secret, version)?;
            KeyPairs::of(&secret)?.halves().signing
        } else {
            let person = self.person_key(&session, owner).await?;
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
        let (session, now) = self.now().await?;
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
        let secret = if owner == session.account {
            self.own_artifact_secret(&now.record, &now.secret, &record)?
        } else {
            self.shared_artifact_secret(&session, &now, &record).await?
        };
        let seen = KeySeen {
            version: record.key.version,
            revision: record.revision,
        };
        let key = record.key;
        Ok((KeySecret { key, secret }, seen))
    }

    async fn shared_artifact_secret(
        &self,
        session: &Session,
        now: &In,
        record: &ArtifactKey,
    ) -> Result<ArtifactSecret, AccountKeyProblem> {
        let owner = self.person_key(session, &record.owner).await?;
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
                } if *account == session.account => Some(*account_key_version),
                _ => None,
            })
            .ok_or(AccountKeyProblem::KeyNotFound)?;
        let keys = KeyPairs::of(&earlier_secret(&now.record, &now.secret, mine)?)?;
        open_held(record, &session.account, mine, &keys)
    }

    pub async fn person_key(
        &self,
        session: &Session,
        person: &str,
    ) -> Result<Person, AccountKeyProblem> {
        self.read_person(session, person, false).await
    }

    async fn read_person(
        &self,
        session: &Session,
        person: &str,
        again: bool,
    ) -> Result<Person, AccountKeyProblem> {
        let generation = self
            .world
            .kept
            .generation()
            .ok_or(AccountKeyProblem::VaultLocked)?;
        let known = self
            .world
            .people
            .person(generation, &session.account, person)
            .await?
            .filter(|_| !again);
        let newest = self
            .world
            .directory
            .account_public_key(person, None)
            .await?
            .ok_or(AccountKeyProblem::PersonNotFound)?;
        if newest.account != person {
            return Err(AccountKeyProblem::NotTrusted);
        }
        let halves = halves_of(&newest)?;
        if let Some(known) = &known {
            if newest.version < known.version {
                return Err(KeyServiceProblem::Unavailable.into());
            }
            if newest.version == known.version {
                return if halves == known.halves {
                    Ok(known.clone())
                } else {
                    Err(AccountKeyProblem::PersonChanged)
                };
            }
            self.follow_person(person, known, newest.version).await?;
        }
        let key = Person {
            version: newest.version,
            halves,
        };
        if !self
            .world
            .people
            .trust(generation, &session.account, person, &key)
            .await?
        {
            return Err(AccountKeyProblem::TooManyPeople);
        }
        Ok(key)
    }

    async fn follow_person(
        &self,
        person: &str,
        known: &Person,
        newest: u32,
    ) -> Result<(), AccountKeyProblem> {
        if newest - known.version > MOST_VERSIONS_BEHIND {
            return Err(AccountKeyProblem::PersonChanged);
        }
        let mut halves = known.halves;
        for version in known.version + 1..=newest {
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
                return Err(AccountKeyProblem::PersonChanged);
            }
            halves = halves_of(&next)?;
        }
        Ok(())
    }

    pub(super) async fn now(&self) -> Result<(Session, In), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let mut open = self.open().await?;
        let now = self.is_in(&mut open).await?;
        Ok((open.session, now))
    }

    pub async fn trust_person_again(
        &self,
        caller: Caller,
        person: &str,
    ) -> Result<(), AccountKeyProblem> {
        let (session, _) = self.now().await?;
        self.audited(
            &session,
            Initiator::Person(caller),
            Action::TrustPersonAgain {
                person: person.to_owned(),
            },
            async {
                self.read_person(&session, person, true).await?;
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
        let (session, now) = self.now().await?;
        self.audited(
            &session,
            Initiator::Person(caller),
            Action::ShareArtifactKey {
                key: key.to_owned(),
                person: person.to_owned(),
            },
            async {
                if person == session.account {
                    return Err(AccountKeyProblem::NotAllowed);
                }
                let trusted = self.person_key(&session, person).await?;
                self.change_holders(&now, key, |record, secret| {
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
        let (session, now) = self.now().await?;
        self.audited(
            &session,
            Initiator::Person(caller),
            Action::StopSharingArtifactKey {
                key: key.to_owned(),
                person: person.to_owned(),
            },
            async {
                if person == session.account {
                    return Err(AccountKeyProblem::NotAllowed);
                }
                self.change_holders(&now, key, |record, _| {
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
            let secret = self.own_artifact_secret(&now.record, &now.secret, &record)?;
            if owner_version(&record) != Some(now.record.public_key.version) {
                return Err(AccountKeyProblem::KeyChanging);
            }
            let Some(holders) = decide(&record, &secret)? else {
                return Ok(());
            };
            match self
                .save_holders((&now.record, &now.secret), &record, holders)
                .await
            {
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
