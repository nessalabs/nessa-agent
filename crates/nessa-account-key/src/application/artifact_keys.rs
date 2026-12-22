use nessa_cloud_contract::{
    ArtifactKey, ChangeArtifactKeyRequest, ContentsDigest, KeyHolder, KeyRef, KeyUse,
    LockForServersRequest, LockedKey, MakeArtifactKeyRequest,
};
use nessa_cloud_sealing::{
    artifact_key_statement, copy_statement, from_text, lock_artifact_key, open_artifact_key,
    signed_by, to_text, AccountKeys as KeyPairs, ArtifactKeyLock, ArtifactSecret, CopyStatement,
    SealingProblem,
};

use super::{
    keys::{Here, In},
    line::{Line, Recorded},
    AccountKeys, Action, Caller, Initiator, KeySecret, KeySeen, Person, SeenKey, Trust,
};
use crate::domain::{
    check_code, earlier_secret, halves_of, new_id, AccountKeyProblem, KeyServiceProblem,
};

const MOST_TRIES: usize = 4;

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

pub(super) fn signed_with(
    record: &ArtifactKey,
    signing: &[u8; 32],
) -> Result<bool, SealingProblem> {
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
        version: record.key.version,
        revision: record.revision,
    }
}

#[derive(Clone, Copy)]
enum Word<'a> {
    Compared(&'a str),
    OfTheList(&'a Person),
    OfTheService,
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
                sealing: to_text(&person.halves.sealing),
                signing: to_text(&person.halves.signing),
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
        on: &Recorded,
        here: &Here,
        secret: &ArtifactSecret,
        key: &KeyRef,
        signing: &[u8; 32],
    ) -> Result<LockedKey, AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        if !self.open().await?.kept.wants(here.now.version(), true) {
            return Err(AccountKeyProblem::KeyChanging);
        }
        let request = LockForServersRequest {
            key: key.clone(),
            secret: to_text(secret.expose()),
            signing: to_text(signing),
        };
        let lock = here.line.lock_for_servers(on, &request).await?;
        Ok(LockedKey {
            holder: KeyHolder::Server {
                master_key: lock.master_key,
            },
            locked: lock.locked,
        })
    }

    pub(super) async fn make_version(
        &self,
        on: &Recorded,
        here: &Here,
        key: KeyRef,
        made_for: KeyUse,
        previous_revision: Option<u64>,
        people: &[(String, Person)],
    ) -> Result<KeySecret, AccountKeyProblem> {
        let now = &here.now;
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
                self.server_holder(on, here, &secret, &key, &me.halves.signing)
                    .await?,
            );
        }
        let request = MakeArtifactKeyRequest {
            request_id: new_id(&*self.world.entropy, "request_")?,
            signature: to_text(
                &keys.sign(&artifact_key_statement(owner, &key, made_for, 1, &holders)?),
            ),
            key: key.clone(),
            r#use: made_for,
            previous_revision,
            holders,
        };
        let stored = here.line.make_artifact_key(on, &request).await?;
        if stored.key != key || stored.holders != request.holders || stored.revision != 1 {
            return Err(KeyServiceProblem::Malformed.into());
        }
        self.has_seen(&here.line, &stored).await?;
        Ok(KeySecret { key, secret })
    }

    pub(super) async fn save_holders(
        &self,
        on: &Recorded,
        here: &Here,
        record: &ArtifactKey,
        holders: Vec<LockedKey>,
    ) -> Result<ArtifactKey, AccountKeyProblem> {
        let keys = KeyPairs::of(&here.now.secret)?;
        let next = record.revision.saturating_add(1);
        let statement =
            artifact_key_statement(&record.owner, &record.key, record.r#use, next, &holders)?;
        let request = ChangeArtifactKeyRequest {
            request_id: new_id(&*self.world.entropy, "request_")?,
            revision: record.revision,
            signature: to_text(&keys.sign(&statement)),
            holders,
        };
        let stored = here
            .line
            .change_artifact_key(on, &record.key, &request)
            .await?;
        let is_that = stored.key == record.key && stored.revision == next;
        if !is_that || stored.holders != request.holders {
            return Err(KeyServiceProblem::Malformed.into());
        }
        self.has_seen(&here.line, &stored).await?;
        Ok(stored)
    }

    async fn has_seen(&self, line: &Line, record: &ArtifactKey) -> Result<(), AccountKeyProblem> {
        line.still()?;
        let key = SeenKey {
            account: &line.session.account,
            owner: &record.owner,
            key: &record.key.key,
        };
        Ok(self
            .world
            .keys_seen
            .keep_the_newer(key, seen_of(record))
            .await?)
    }

    async fn newest_record(
        &self,
        here: &Here,
        owner: &str,
        key: &str,
    ) -> Result<Option<ArtifactKey>, AccountKeyProblem> {
        let seen = self
            .world
            .keys_seen
            .newest(SeenKey {
                account: &here.line.session.account,
                owner,
                key,
            })
            .await?;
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
        if seen > Some(seen_of(&record)) {
            return Err(KeyServiceProblem::Unavailable.into());
        }
        Ok(Some(record))
    }

    pub(super) async fn own_newest(
        &self,
        here: &Here,
        key: &str,
    ) -> Result<Option<(ArtifactKey, ArtifactSecret)>, AccountKeyProblem> {
        let owner = &here.line.session.account;
        let Some(record) = self.newest_record(here, owner, key).await? else {
            return Ok(None);
        };
        let secret = self.own_artifact_secret(&here.now, &record)?;
        self.has_seen(&here.line, &record).await?;
        Ok(Some((record, secret)))
    }

    async fn own_newest_in_use(
        &self,
        here: &Here,
        key: &str,
    ) -> Result<Option<(ArtifactKey, ArtifactSecret)>, AccountKeyProblem> {
        let found = self.own_newest(here, key).await?;
        let fits = found.as_ref().is_none_or(|(record, _)| {
            owner_version(record) == Some(here.now.version())
                && has_servers(record) == here.now.has_servers()
        });
        if !fits {
            self.doubts(here).await?;
        }
        Ok(found)
    }

    pub async fn artifact_key_for(
        &self,
        initiator: Initiator,
        key: &str,
        made_for: KeyUse,
    ) -> Result<KeySecret, AccountKeyProblem> {
        let here = self.here().await?;
        if let Some(found) = self.newest_own_key(&here, key, made_for).await? {
            return Ok(found);
        }
        let first = KeyRef {
            key: key.to_owned(),
            version: 1,
        };
        let action = Action::MakeArtifactKey {
            key: key.to_owned(),
        };
        let made = self
            .audited(&here.line.session, initiator, action, async |on| match self
                .make_version(&on, &here, first, made_for, None, &[])
                .await
            {
                Ok(_) | Err(AccountKeyProblem::Service(KeyServiceProblem::Changed { .. })) => {
                    Ok(())
                }
                Err(problem) => Err(problem),
            })
            .await;
        here.line.still()?;
        made?;
        let after = self.here().await?;
        here.line.still()?;
        self.newest_own_key(&after, key, made_for)
            .await?
            .ok_or(AccountKeyProblem::KeyNotFound)
    }

    async fn newest_own_key(
        &self,
        here: &Here,
        key: &str,
        made_for: KeyUse,
    ) -> Result<Option<KeySecret>, AccountKeyProblem> {
        let Some((record, secret)) = self.own_newest_in_use(here, key).await? else {
            return Ok(None);
        };
        if record.r#use != made_for {
            return Err(AccountKeyProblem::NotTrusted);
        }
        if !may_be_used(here, &record) {
            return Err(AccountKeyProblem::KeyChanging);
        }
        Ok(Some(KeySecret {
            key: record.key,
            secret,
        }))
    }

    pub async fn people_with_key(&self, key: &str) -> Result<Vec<String>, AccountKeyProblem> {
        let here = self.here().await?;
        let (record, _) = self
            .own_newest_in_use(&here, key)
            .await?
            .ok_or(AccountKeyProblem::KeyNotFound)?;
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
        let halves = if person == here.line.session.account {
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
        let statement = copy.statement(&here.line.session.account, account_key_version)?;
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
        let signing = if owner == here.line.session.account {
            if version > here.now.version() {
                return Ok(false);
            }
            if version < here.oldest_that_counts {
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
        made_for: KeyUse,
        version: Option<u32>,
    ) -> Result<KeySecret, AccountKeyProblem> {
        let here = self.here().await?;
        let is_own = owner == here.line.session.account;
        let (record, secret) = match version {
            None if is_own => {
                let found = self.own_newest_in_use(&here, key).await?;
                let (record, secret) = found.ok_or(AccountKeyProblem::KeyNotFound)?;
                if owner_version(&record) < Some(here.oldest_that_counts) {
                    return Err(AccountKeyProblem::KeyChanging);
                }
                (record, secret)
            }
            None => {
                let found = self.newest_record(&here, owner, key).await?;
                let record = found.ok_or(AccountKeyProblem::KeyNotFound)?;
                let secret = self.shared_artifact_secret(&here, &record).await?;
                self.has_seen(&here.line, &record).await?;
                (record, secret)
            }
            Some(version) => {
                let record = self.stored_version(&here, owner, key, version).await?;
                let secret = if is_own {
                    self.own_artifact_secret(&here.now, &record)?
                } else {
                    self.shared_artifact_secret(&here, &record).await?
                };
                (record, secret)
            }
        };
        if record.r#use != made_for {
            return Err(AccountKeyProblem::NotTrusted);
        }
        here.line.still()?;
        Ok(KeySecret {
            key: record.key,
            secret,
        })
    }

    pub(super) async fn stored_version(
        &self,
        here: &Here,
        owner: &str,
        key: &str,
        version: u32,
    ) -> Result<ArtifactKey, AccountKeyProblem> {
        let record = here
            .line
            .artifact_key(key, Some(version))
            .await?
            .ok_or(AccountKeyProblem::KeyNotFound)?;
        if record.key.key != key || record.key.version != version || record.owner != owner {
            return Err(AccountKeyProblem::NotTrusted);
        }
        Ok(record)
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
                } if *account == here.line.session.account => Some(*account_key_version),
                _ => None,
            })
            .ok_or(AccountKeyProblem::KeyNotFound)?;
        let keys = KeyPairs::of(&earlier_secret(&here.now.record, &here.now.secret, mine)?)?;
        open_held(record, &here.line.session.account, mine, &keys)
    }

    pub(super) async fn person_key(
        &self,
        here: &Here,
        person: &str,
    ) -> Result<Person, AccountKeyProblem> {
        self.read_person(here, person, Word::OfTheService).await
    }

    async fn read_person(
        &self,
        here: &Here,
        person: &str,
        word: Word<'_>,
    ) -> Result<Person, AccountKeyProblem> {
        let account = &here.line.session.account;
        let people = &self.world.people;
        for _ in 0..MOST_TRIES {
            let known = people.person(here.line.generation, account, person).await?;
            let newest = here
                .line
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
            let changed = || AccountKeyProblem::PersonChanged {
                code: check_code(person, &key.halves),
            };
            let from = match (word, &known) {
                (Word::Compared(code), _) if code == check_code(person, &key.halves) => None,
                (Word::Compared(_), _) => return Err(changed()),
                (Word::OfTheList(named), Some(known)) => {
                    if !self.is_one_person(&here.line, person, named, known).await? {
                        return Err(changed());
                    }
                    Some(known.clone())
                }
                (Word::OfTheService, Some(known)) => Some(known.clone()),
                (Word::OfTheList(named), None) => Some(named.clone()),
                (Word::OfTheService, None) => None,
            };
            if let Some(from) = from {
                if key.version < from.version {
                    return Err(KeyServiceProblem::Unavailable.into());
                }
                let is_next = key.version > from.version
                    && self
                        .leads_to(&here.line, (from.version, from.halves), &newest)
                        .await?;
                if key != from && !is_next {
                    return Err(changed());
                }
            }
            if known.as_ref() == Some(&key) {
                return Ok(key);
            }
            let action = Action::TrustPerson {
                person: person.to_owned(),
                version: key.version,
            };
            let trust = self
                .audited(&here.line.session, Initiator::Upkeep, action, async |_| {
                    here.line.still()?;
                    let generation = here.line.generation;
                    let trust = people.trust(generation, account, person, known.as_ref(), &key);
                    match trust.await? {
                        Trust::Full => Err(AccountKeyProblem::TooManyPeople),
                        trust => Ok(trust),
                    }
                })
                .await?;
            if trust == Trust::Kept {
                return Ok(key);
            }
        }
        Err(AccountKeyProblem::StorageUnavailable)
    }

    async fn is_one_person(
        &self,
        line: &Line,
        account: &str,
        one: &Person,
        other: &Person,
    ) -> Result<bool, AccountKeyProblem> {
        if one == other {
            return Ok(true);
        }
        let (from, to) = if one.version < other.version {
            (one, other)
        } else {
            (other, one)
        };
        if from.version == to.version {
            return Ok(false);
        }
        let key = line
            .account_public_key(account, Some(to.version))
            .await?
            .ok_or(KeyServiceProblem::Unavailable)?;
        if key.account != account || key.version != to.version || halves_of(&key)? != to.halves {
            return Ok(false);
        }
        self.leads_to(line, (from.version, from.halves), &key).await
    }

    pub(super) async fn person_on_the_list(
        &self,
        here: &Here,
        person: &str,
        named: &Person,
    ) -> Result<Person, AccountKeyProblem> {
        self.read_person(here, person, Word::OfTheList(named)).await
    }

    pub async fn trust_person_again(
        &self,
        caller: Caller,
        person: &str,
        code: &str,
    ) -> Result<(), AccountKeyProblem> {
        let here = self.here().await?;
        self.audited(
            &here.line.session,
            Initiator::Person(caller),
            Action::TrustPersonAgain {
                person: person.to_owned(),
            },
            async |_| {
                self.read_person(&here, person, Word::Compared(code))
                    .await?;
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
            &here.line.session,
            Initiator::Person(caller),
            Action::ShareArtifactKey {
                key: key.to_owned(),
                person: person.to_owned(),
            },
            async |on| {
                if person == here.line.session.account {
                    return Err(AccountKeyProblem::NotAllowed);
                }
                let trusted = self.person_key(&here, person).await?;
                self.change_holders(&on, &here, key, |record, secret| {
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
            &here.line.session,
            Initiator::Person(caller),
            Action::StopSharingArtifactKey {
                key: key.to_owned(),
                person: person.to_owned(),
            },
            async |on| {
                if person == here.line.session.account {
                    return Err(AccountKeyProblem::NotAllowed);
                }
                self.change_holders(&on, &here, key, |record, _| {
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
        on: &Recorded,
        here: &Here,
        key: &str,
        decide: impl Fn(
            &ArtifactKey,
            &ArtifactSecret,
        ) -> Result<Option<Vec<LockedKey>>, AccountKeyProblem>,
    ) -> Result<(), AccountKeyProblem> {
        for _ in 0..MOST_TRIES {
            let (record, secret) = self
                .own_newest_in_use(here, key)
                .await?
                .ok_or(AccountKeyProblem::KeyNotFound)?;
            if !may_be_used(here, &record) {
                return Err(AccountKeyProblem::KeyChanging);
            }
            let Some(holders) = decide(&record, &secret)? else {
                return Ok(());
            };
            match self.save_holders(on, here, &record, holders).await {
                Ok(_) => return Ok(()),
                Err(AccountKeyProblem::Service(KeyServiceProblem::Changed { .. })) => {}
                Err(problem) => return Err(problem),
            }
        }
        Err(KeyServiceProblem::Unavailable.into())
    }
}

fn may_be_used(here: &Here, record: &ArtifactKey) -> bool {
    owner_version(record) == Some(here.now.version())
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
