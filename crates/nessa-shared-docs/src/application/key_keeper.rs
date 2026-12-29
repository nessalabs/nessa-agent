use super::page_side::is_not_found;
use super::ports::{KeyProblem, LiveService, PageKeys, PagePeople};
use crate::domain::{is_link_key, key_for_room};
use nessa_account_key::application::{Caller, Initiator, KeySecret};
use nessa_cloud_contract::{KeyRef, LivePage, Mode};
use nessa_shared_docs_core::readers::{next_key_step, KeyStep};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::{watch, OwnedMutexGuard};

pub struct KeyTurn {
    page: String,
    _turn: OwnedMutexGuard<()>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeysFollowed {
    pub failed: BTreeMap<String, KeyProblem>,
    pub still_invited: usize,
    pub is_public: bool,
}

pub type KeyProblems = BTreeMap<String, BTreeMap<String, KeyProblem>>;

pub struct KeyKeeper {
    live: Arc<dyn LiveService>,
    keys: Arc<dyn PageKeys>,
    people: Arc<dyn PagePeople>,
    turns: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    problems: watch::Sender<KeyProblems>,
    changes: watch::Sender<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum PageKey {
    OfRoom(String),
    InLink(String),
}

impl PageKey {
    fn name(&self) -> &str {
        match self {
            Self::OfRoom(name) | Self::InLink(name) => name,
        }
    }
}

fn key_of(page: &LivePage) -> Option<PageKey> {
    if page.mode != Mode::Private {
        return None;
    }
    let key = page.key.as_ref().map(|key| &key.key);
    Some(match key.filter(|key| is_link_key(&page.page, key)) {
        Some(key) => PageKey::InLink(key.clone()),
        None => PageKey::OfRoom(key_for_room(&page.room)),
    })
}

impl KeyKeeper {
    pub fn new(
        live: Arc<dyn LiveService>,
        keys: Arc<dyn PageKeys>,
        people: Arc<dyn PagePeople>,
    ) -> Self {
        Self {
            live,
            keys,
            people,
            turns: Mutex::default(),
            problems: watch::Sender::default(),
            changes: watch::Sender::default(),
        }
    }

    pub async fn turn(&self, page: &str) -> KeyTurn {
        let turn = {
            let mut turns = self.turns.lock().unwrap_or_else(PoisonError::into_inner);
            turns.entry(page.to_owned()).or_default().clone()
        };
        KeyTurn {
            page: page.to_owned(),
            _turn: turn.lock_owned().await,
        }
    }

    async fn key(&self, page: &str) -> Result<Option<PageKey>, KeyProblem> {
        let page = self.live.page(page).await.map_err(|_| KeyProblem::Later)?;
        Ok(key_of(&page))
    }

    pub fn problems(&self) -> watch::Receiver<KeyProblems> {
        self.problems.subscribe()
    }

    pub(super) fn people(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    pub fn people_changed(&self) {
        self.changes.send_modify(|times| *times += 1);
    }

    pub(super) fn forget_others(&self, private: &HashSet<String>) {
        self.problems.send_if_modified(|problems| {
            let before = problems.len();
            problems.retain(|page, _| private.contains(page));
            problems.len() != before
        });
        let mut turns = self.turns.lock().unwrap_or_else(PoisonError::into_inner);
        turns.retain(|page, turn| private.contains(page) || Arc::strong_count(turn) > 1);
    }

    fn tell(&self, page: &str, failed: &BTreeMap<String, KeyProblem>) {
        self.problems.send_if_modified(|problems| {
            let before = problems.get(page);
            let changed = before.map_or(!failed.is_empty(), |before| before != failed);
            if failed.is_empty() {
                problems.remove(page);
            } else if changed {
                problems.insert(page.to_owned(), failed.clone());
            }
            changed
        });
    }

    pub async fn follow(
        &self,
        turn: &KeyTurn,
        not_yet: &BTreeMap<String, KeyProblem>,
    ) -> Result<KeysFollowed, KeyProblem> {
        let followed = self.follow_people(turn, not_yet).await?;
        self.tell(&turn.page, &followed.failed);
        Ok(followed)
    }

    async fn follow_people(
        &self,
        turn: &KeyTurn,
        not_yet: &BTreeMap<String, KeyProblem>,
    ) -> Result<KeysFollowed, KeyProblem> {
        let Some(key) = self.key(&turn.page).await? else {
            return Ok(KeysFollowed {
                is_public: true,
                ..KeysFollowed::default()
            });
        };
        let people = self.people.joined(&turn.page).await;
        let people = people.map_err(|_| KeyProblem::Later)?;
        let mut readers = self.keys.readers(key.name()).await?;
        let mut joined = people.accounts;
        if matches!(key, PageKey::InLink(_)) {
            readers.retain(|person| joined.contains(person));
        }
        let key = key.name();
        let mut failed = BTreeMap::new();
        loop {
            let (person, done) = match next_key_step(&joined, &readers) {
                None => break,
                Some(KeyStep::Give(person) | KeyStep::TakeBack(person))
                    if not_yet.contains_key(person) =>
                {
                    (person.clone(), Err(not_yet[person]))
                }
                Some(KeyStep::Give(person)) => (person.clone(), self.keys.share(key, person).await),
                Some(KeyStep::TakeBack(person)) => {
                    let stopped = self.keys.stop_sharing(Initiator::Upkeep, key, person);
                    (person.clone(), stopped.await)
                }
            };
            if let Err(problem) = done {
                failed.insert(person.clone(), problem);
                joined.remove(&person);
                readers.remove(&person);
            } else if !readers.remove(&person) {
                readers.insert(person);
            }
        }
        Ok(KeysFollowed {
            failed,
            still_invited: people.still_invited,
            is_public: false,
        })
    }

    pub async fn take_back(
        &self,
        turn: &KeyTurn,
        by: Caller,
        account: &str,
    ) -> Result<(), KeyProblem> {
        let taken = match self.key(&turn.page).await {
            Ok(Some(PageKey::OfRoom(key))) => {
                let by = Initiator::Person(by);
                self.keys.stop_sharing(by, &key, account).await
            }
            Ok(Some(PageKey::InLink(_)) | None) => Ok(()),
            Err(problem) => Err(problem),
        };
        let mut failed = self.failed(&turn.page);
        match taken {
            Ok(()) => failed.remove(account),
            Err(problem) => failed.insert(account.to_owned(), problem),
        };
        self.tell(&turn.page, &failed);
        if taken.is_err() {
            self.people_changed();
        }
        taken
    }

    fn failed(&self, page: &str) -> BTreeMap<String, KeyProblem> {
        self.problems
            .borrow()
            .get(page)
            .cloned()
            .unwrap_or_default()
    }

    pub async fn still_reads(
        &self,
        pages: &[String],
        key: &str,
        account: &str,
    ) -> Result<Option<bool>, KeyProblem> {
        for page in pages {
            let page_view = self.live.page(page).await;
            if is_not_found(&page_view) {
                continue;
            }
            let now = key_of(&page_view.map_err(|_| KeyProblem::Later)?);
            if now.is_some_and(|now| now.name() == key) {
                let joined = self.people.joined(page).await;
                let joined = joined.map_err(|_| KeyProblem::Later)?;
                return Ok(Some(joined.accounts.contains(account)));
            }
        }
        Ok(None)
    }

    pub async fn check_codes(
        &self,
        page: &str,
    ) -> Result<Option<BTreeMap<String, String>>, KeyProblem> {
        let Some(readers) = self.has_key(page).await? else {
            return Ok(None);
        };
        let mut codes = BTreeMap::new();
        for account in readers {
            let code = self.keys.check_code(&account).await?;
            codes.insert(account, code);
        }
        Ok(Some(codes))
    }

    pub async fn open_as_reader(&self, page: &str, key: &KeyRef) -> Result<KeySecret, KeyProblem> {
        let people = self.people.joined(page).await;
        let owner = people.map_err(|_| KeyProblem::Later)?.owner;
        let owner = owner.ok_or(KeyProblem::Later)?;
        self.keys.open_of(&owner, key).await
    }

    pub async fn has_key(&self, page: &str) -> Result<Option<Vec<String>>, KeyProblem> {
        match self.key(page).await? {
            Some(key) => Ok(Some(
                self.keys.readers(key.name()).await?.into_iter().collect(),
            )),
            None => Ok(None),
        }
    }
}
