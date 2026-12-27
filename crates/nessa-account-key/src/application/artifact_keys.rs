use nessa_account_key_core::Following;
use nessa_cloud_contract::{
    AccountPublicKey, ContentsDigest, KeyHolder, KeyRef, KeyUse, LockForServersRequest, LockedKey,
};
use nessa_cloud_sealing::{
    can_be_locked_for, check_code, copy_statement, from_text, from_text_32, lock_artifact_key,
    signed_by, to_text, AccountKeys as KeyPairs, ArtifactKeyLock, ArtifactSecret, CopyStatement,
    Halves, SealingProblem,
};

use super::{
    keys::{Here, MOST_TRIES},
    line::{Line, Recorded},
    lists::{Before, List},
    AccountKeys, Action, Initiator, KeySecret, KnownPerson, Order, Person, Trust,
};
use crate::domain::{AccountKeyProblem, KeyServiceProblem, KnownKey};

#[derive(Clone, Copy)]
enum Word<'a> {
    Compared(&'a str),
    OfTheList(&'a Person),
    ToShareWith(&'a Person),
    OfTheService,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Signed {
    Yes,
    No,
    WithAnOlderKey,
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
        if !self
            .open(&here.line.holding)
            .await?
            .kept
            .wants(here.now.version(), true)
        {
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
        order: Order,
        key: &str,
        made_for: KeyUse,
    ) -> Result<KeySecret, AccountKeyProblem> {
        let action = Action::MakeArtifactKey {
            key: key.to_owned(),
        };
        let (here, by) = (self.here(&order.holding).await?, order.by());
        if let Some(found) = self.newest_own_key(&here, key, made_for).await? {
            return Ok(found);
        }
        let first = Before::Nothing { key, made_for };
        let made = self
            .audited(&here.line, by, action, async |on| {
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
        let after = self.here(&here.line.holding).await?;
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
        list.into_key().map(Some)
    }

    pub async fn open_artifact_key(
        &self,
        owner: &str,
        key: &str,
        made_for: KeyUse,
        version: Option<u32>,
    ) -> Result<KeySecret, AccountKeyProblem> {
        let here = self.here(&self.holds().await?).await?;
        let list = if owner == here.line.session().account {
            self.own_to_open(&here, key, made_for, version).await?
        } else {
            self.shared_list(&here, owner, key, version).await?
        };
        if list.record().r#use != made_for {
            return Err(AccountKeyProblem::NotTrusted);
        }
        list.into_key()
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
        let here = self.here(&self.holds().await?).await?;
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
        let here = self.here(&self.holds().await?).await?;
        let halves = if person == here.line.session().account {
            KeyPairs::of(&here.now.own.secret)?.halves()
        } else {
            self.person_key(&here, person).await?.halves
        };
        Ok(check_code(person, &halves))
    }

    pub async fn sign_copy(
        &self,
        copy: UnsignedCopy<'_>,
    ) -> Result<CopySignature, AccountKeyProblem> {
        let here = self.here(&self.holds().await?).await?;
        let account_key_version = here.now.version();
        let statement = copy.statement(&here.line.session().account, account_key_version)?;
        Ok(CopySignature {
            account_key_version,
            signature: to_text(&KeyPairs::of(&here.now.own.secret)?.sign(&statement)),
        })
    }

    pub async fn copy_is_signed(
        &self,
        owner: &str,
        copy: UnsignedCopy<'_>,
        signed: &CopySignature,
    ) -> Result<bool, AccountKeyProblem> {
        let here = self.here(&self.holds().await?).await?;
        let version = signed.account_key_version;
        let statement = copy.statement(owner, version)?;
        let signature = from_text(&signed.signature)?;
        match self
            .has_signed(&here, owner, version, &statement, &signature)
            .await?
        {
            Signed::Yes => Ok(true),
            Signed::No => Ok(false),
            Signed::WithAnOlderKey => Err(KeyServiceProblem::Unavailable.into()),
        }
    }

    pub(super) async fn has_signed(
        &self,
        here: &Here,
        account: &str,
        version: u32,
        statement: &[u8],
        signature: &[u8],
    ) -> Result<Signed, AccountKeyProblem> {
        let signing = if account == here.line.session().account {
            if version > here.now.version() {
                return Ok(Signed::No);
            }
            if version < here.oldest_that_counts {
                return Err(AccountKeyProblem::KeyChanging);
            }
            here.now.keys_of(version)?.halves().signing
        } else {
            let person = self.person_key(here, account).await?;
            if version < person.version {
                return Ok(Signed::WithAnOlderKey);
            }
            if version > person.version {
                return Ok(Signed::No);
            }
            person.halves.signing
        };
        Ok(if signed_by(&signing, statement, signature) {
            Signed::Yes
        } else {
            Signed::No
        })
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
        let account = &here.line.session().account;
        let people = &self.world.people;
        for _ in 0..MOST_TRIES {
            let known = people.person(here.line.generation(), account, person);
            let known = here.line.store(known).await?;
            let newest = here
                .line
                .account_public_key(person, None)
                .await?
                .ok_or(AccountKeyProblem::PersonNotFound)?;
            if newest.account != person {
                return Err(AccountKeyProblem::NotTrusted);
            }
            let offered = KnownKey::read(&newest)?;
            let key = offered.person();
            let changed = || AccountKeyProblem::PersonChanged {
                code: check_code(person, &key.halves),
            };
            if !can_be_locked_for(&*self.world.entropy, &key.halves.sealing)? {
                return Err(changed());
            }
            let line = &here.line;
            let (from, says_yes) = match word {
                Word::Compared(code) if code == check_code(person, &key.halves) => {
                    (known.clone(), true)
                }
                Word::Compared(_) => return Err(changed()),
                Word::OfTheService => (known.clone(), known.is_none()),
                Word::OfTheList(named) | Word::ToShareWith(named) => {
                    let from = match &known {
                        Some(known) => self.newer_of(line, &newest, named, known).await?,
                        None => {
                            let named = self.key_with(line, &newest, named).await?;
                            named.map(|(_, key)| KnownPerson::met(key))
                        }
                    };
                    let goes_first = matches!(word, Word::ToShareWith(_));
                    let kept = known
                        .clone()
                        .filter(|known| goes_first && known.newest.version >= named.version);
                    (Some(from.or(kept).ok_or_else(changed)?), false)
                }
            };
            let now = match from {
                Some(from) if offered == from.newest => from,
                Some(from) => {
                    if key.version < from.newest.version && !says_yes {
                        return Err(KeyServiceProblem::Unavailable.into());
                    }
                    let (trusted, approved) = (&from.newest, from.last_approved());
                    let walk = self.walks_in_time(line, trusted, approved, &newest).await?;
                    match walk.following {
                        Following::ByItself { is_approved } => {
                            from.goes_on_to(offered, is_approved)
                        }
                        Following::AfterAYes if says_yes => from.goes_on_to(offered, false),
                        Following::Never if says_yes => KnownPerson::met(offered),
                        Following::AfterAYes | Following::Never => return Err(changed()),
                    }
                }
                None => KnownPerson::met(offered),
            };
            if known.as_ref() == Some(&now) {
                let still = people.person(here.line.generation(), account, person);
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
                    let generation = here.line.generation();
                    let trust = people.trust(generation, account, person, known.as_ref(), &now);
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

    async fn newer_of(
        &self,
        line: &Line,
        newest: &AccountPublicKey,
        named: &Person,
        known: &KnownPerson,
    ) -> Result<Option<KnownPerson>, AccountKeyProblem> {
        let mine = known.newest.person();
        if mine == *named || known.last_approved().person() == *named {
            return Ok(Some(known.clone()));
        }
        if mine.version == named.version {
            return Ok(None);
        }
        let Some((named_key, named)) = self.key_with(line, newest, named).await? else {
            return Ok(None);
        };
        if named.version > mine.version {
            let approved = known.last_approved();
            let walk = self
                .walks_in_time(line, &known.newest, approved, &named_key)
                .await?;
            return Ok(match walk.following {
                Following::ByItself { is_approved } => Some(known.goes_on_to(named, is_approved)),
                Following::AfterAYes | Following::Never => None,
            });
        }
        let Some((known_key, _)) = self.key_with(line, newest, &mine).await? else {
            return Ok(None);
        };
        let walk = self.walks_in_time(line, &named, &named, &known_key).await?;
        let is_one = matches!(walk.following, Following::ByItself { .. });
        Ok(is_one.then(|| known.clone()))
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
        order: Order,
        person: &str,
        code: &str,
    ) -> Result<(), AccountKeyProblem> {
        let action = Action::TrustPersonAgain {
            person: person.to_owned(),
        };
        let (here, by) = self.here_for(&order, &action).await?;
        self.audited(&here.line, by, action, async |_| {
            let _turn = self.lists.lock().await;
            self.read_person(&here, person, Word::Compared(code))
                .await?;
            Ok(())
        })
        .await
    }

    pub async fn share_artifact_key(
        &self,
        order: Order,
        key: &str,
        person: &str,
    ) -> Result<(), AccountKeyProblem> {
        let action = Action::ShareArtifactKey {
            key: key.to_owned(),
            person: person.to_owned(),
        };
        let (here, by) = self.here_for(&order, &action).await?;
        self.audited(&here.line, by, action, async |on| {
            if person == here.line.session().account {
                return Err(AccountKeyProblem::NotAllowed);
            }
            self.change_holders(&on, &here, key, person, true).await
        })
        .await
    }

    pub async fn stop_sharing_artifact_key(
        &self,
        order: Order,
        key: &str,
        person: &str,
    ) -> Result<(), AccountKeyProblem> {
        let action = Action::StopSharingArtifactKey {
            key: key.to_owned(),
            person: person.to_owned(),
        };
        let (here, by) = self.here_for(&order, &action).await?;
        self.audited(&here.line, by, action, async |on| {
            if person == here.line.session().account {
                return Err(AccountKeyProblem::NotAllowed);
            }
            self.change_holders(&on, &here, key, person, false).await
        })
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
                    list.secret()?,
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
