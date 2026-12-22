use nessa_cloud_contract::{
    ContentsDigest, KeyHolder, KeyRef, KeyUse, LockForServersRequest, LockedKey,
};
use nessa_cloud_sealing::{
    can_be_locked_for, copy_statement, from_text, from_text_32, lock_artifact_key, signed_by,
    to_text, AccountKeys as KeyPairs, ArtifactKeyLock, ArtifactSecret, CopyStatement, Halves,
    SealingProblem,
};

use super::{
    keys::{Here, MOST_TRIES},
    line::{Line, Recorded},
    lists::{Before, List},
    AccountKeys, Action, Caller, Initiator, KeySecret, Person, Trust,
};
use crate::domain::{check_code, earlier_secret, halves_of, AccountKeyProblem, KeyServiceProblem};

#[derive(Clone, Copy)]
enum Word<'a> {
    Compared(&'a str),
    OfTheList(&'a Person),
    ToShareWith(&'a Person),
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
        let first = Before::Nothing { key, made_for };
        let action = Action::MakeArtifactKey {
            key: key.to_owned(),
        };
        let made = self
            .audited(&here.line, initiator, action, async |on| {
                match self.make_version(&on, &here, first, &[]).await {
                    Ok(_) | Err(AccountKeyProblem::Service(KeyServiceProblem::Changed { .. })) => {
                        Ok(())
                    }
                    Err(problem) => Err(problem),
                }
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
        let Some(list) = self.own_newest_in_use(here, key).await? else {
            return Ok(None);
        };
        if list.record().r#use != made_for {
            return Err(AccountKeyProblem::NotTrusted);
        }
        if !list.is_in_use(here) {
            return Err(AccountKeyProblem::KeyChanging);
        }
        Ok(Some(list.into_key()))
    }

    pub async fn open_artifact_key(
        &self,
        owner: &str,
        key: &str,
        made_for: KeyUse,
        version: Option<u32>,
    ) -> Result<KeySecret, AccountKeyProblem> {
        let here = self.here().await?;
        let list = if owner == here.line.session.account {
            self.own_to_open(&here, key, made_for, version).await?
        } else {
            self.shared_list(&here, owner, key, version).await?
        };
        if list.record().r#use != made_for {
            return Err(AccountKeyProblem::NotTrusted);
        }
        Ok(list.into_key())
    }

    async fn own_to_open(
        &self,
        here: &Here,
        key: &str,
        made_for: KeyUse,
        version: Option<u32>,
    ) -> Result<List, AccountKeyProblem> {
        let newest = self
            .own_newest_in_use(here, key)
            .await?
            .ok_or(AccountKeyProblem::KeyNotFound)?;
        if newest.record().r#use != made_for {
            return Err(AccountKeyProblem::NotTrusted);
        }
        let list = match version {
            Some(version) if version != newest.record().key.version => {
                let list = self.own_version(here, key, version).await?;
                let is_kept_for_a_page =
                    made_for == KeyUse::Page && version < newest.record().key.version;
                if is_kept_for_a_page && newest.signer_counts() {
                    return Ok(list);
                }
                list
            }
            _ => newest,
        };
        if list.signer_counts() {
            Ok(list)
        } else {
            Err(AccountKeyProblem::KeyChanging)
        }
    }

    pub async fn people_with_key(&self, key: &str) -> Result<Vec<String>, AccountKeyProblem> {
        let here = self.here().await?;
        let list = self
            .own_newest_in_use(&here, key)
            .await?
            .ok_or(AccountKeyProblem::KeyNotFound)?;
        if !list.signer_counts() {
            return Err(AccountKeyProblem::KeyChanging);
        }
        let record = list.record();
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
            let known = people.person(here.line.generation, account, person);
            let known = here.line.store(known).await?;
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
            if !can_be_locked_for(&*self.world.entropy, &key.halves.sealing)? {
                return Err(changed());
            }
            let from = match (word, &known) {
                (Word::Compared(code), _) if code == check_code(person, &key.halves) => None,
                (Word::Compared(_), _) => return Err(changed()),
                (Word::OfTheList(named) | Word::ToShareWith(named), Some(known)) => {
                    let is_one = self.is_one_person(&here.line, person, named, known).await?;
                    let goes_first = matches!(word, Word::ToShareWith(_));
                    if !is_one && !(goes_first && known.version >= named.version) {
                        return Err(changed());
                    }
                    let newer = if named.version > known.version {
                        named
                    } else {
                        known
                    };
                    Some(newer.clone())
                }
                (Word::OfTheService, Some(known)) => Some(known.clone()),
                (Word::OfTheList(named) | Word::ToShareWith(named), None) => Some(named.clone()),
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
                let still = people.person(here.line.generation, account, person);
                if here.line.store(still).await? == known {
                    return Ok(key);
                }
                continue;
            }
            let action = Action::TrustPerson {
                person: person.to_owned(),
                version: key.version,
            };
            let trust = self
                .audited(&here.line, Initiator::Upkeep, action, async |_| {
                    let generation = here.line.generation;
                    let trust = people.trust(generation, account, person, known.as_ref(), &key);
                    match here.line.store(trust).await? {
                        Trust::Full => Err(AccountKeyProblem::TooManyPeople),
                        trust => Ok(trust),
                    }
                })
                .await;
            match (trust, word) {
                (Ok(Trust::Kept), _)
                | (Err(AccountKeyProblem::TooManyPeople), Word::OfTheList(_)) => return Ok(key),
                (Ok(_), _) => {}
                (Err(problem), _) => return Err(problem),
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
            &here.line,
            Initiator::Person(caller),
            Action::TrustPersonAgain {
                person: person.to_owned(),
            },
            async |_| {
                let _turn = self.lists.lock().await;
                self.read_person(&here, person, Word::Compared(code))
                    .await?;
                Ok(())
            },
        )
        .await
    }

    pub async fn share_artifact_key(
        &self,
        initiator: Initiator,
        key: &str,
        person: &str,
    ) -> Result<(), AccountKeyProblem> {
        let here = self.here().await?;
        self.audited(
            &here.line,
            initiator,
            Action::ShareArtifactKey {
                key: key.to_owned(),
                person: person.to_owned(),
            },
            async |on| {
                if person == here.line.session.account {
                    return Err(AccountKeyProblem::NotAllowed);
                }
                self.change_holders(&on, &here, key, person, true).await
            },
        )
        .await
    }

    pub async fn stop_sharing_artifact_key(
        &self,
        initiator: Initiator,
        key: &str,
        person: &str,
    ) -> Result<(), AccountKeyProblem> {
        let here = self.here().await?;
        self.audited(
            &here.line,
            initiator,
            Action::StopSharingArtifactKey {
                key: key.to_owned(),
                person: person.to_owned(),
            },
            async |on| {
                if person == here.line.session.account {
                    return Err(AccountKeyProblem::NotAllowed);
                }
                self.change_holders(&on, &here, key, person, false).await
            },
        )
        .await
    }

    async fn change_holders(
        &self,
        on: &Recorded,
        here: &Here,
        key: &str,
        person: &str,
        stays: bool,
    ) -> Result<(), AccountKeyProblem> {
        for _ in 0..MOST_TRIES {
            let found = self.own_newest_to_change(here, key).await?;
            self.doubts_unless_it_fits(here, found.as_deref()).await?;
            let list = found.ok_or(AccountKeyProblem::KeyNotFound)?;
            let mut holders = without(&list, person);
            if stays {
                let trusted = match person_on(&list, person)? {
                    Some(named) => {
                        self.read_person(here, person, Word::ToShareWith(&named))
                            .await?
                    }
                    None => self.person_key(here, person).await?,
                };
                let record = list.record();
                holders.push(self.holder(
                    list.secret(),
                    &record.key,
                    &record.owner,
                    person,
                    &trusted,
                )?);
            }
            match self.save_holders(on, here, &list, holders).await {
                Ok(_) => return Ok(()),
                Err(AccountKeyProblem::Service(KeyServiceProblem::Changed { .. })) => {}
                Err(problem) => return Err(problem),
            }
        }
        Err(KeyServiceProblem::Unavailable.into())
    }
}

pub(super) fn person_on(list: &List, person: &str) -> Result<Option<Person>, SealingProblem> {
    let named = list
        .record()
        .holders
        .iter()
        .find_map(|one| match &one.holder {
            KeyHolder::Account {
                account,
                account_key_version,
                sealing,
                signing,
            } if account == person => Some((*account_key_version, sealing, signing)),
            _ => None,
        });
    named
        .map(|(version, sealing, signing)| {
            Ok(Person {
                version,
                halves: Halves {
                    sealing: from_text_32(sealing)?,
                    signing: from_text_32(signing)?,
                },
            })
        })
        .transpose()
}

fn without(list: &List, person: &str) -> Vec<LockedKey> {
    list.record()
        .holders
        .iter()
        .filter(
            |one| !matches!(&one.holder, KeyHolder::Account { account, .. } if account == person),
        )
        .cloned()
        .collect()
}
