use super::ports::{KeyProblem, LiveService, PageKeys, PagePeople};
use crate::domain::key_for_room;
use nessa_cloud_contract::Mode;
use nessa_shared_docs_core::readers::{next_key_step, KeyStep};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::OwnedMutexGuard;

pub struct KeyTurn {
    page: String,
    _turn: OwnedMutexGuard<()>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeysFollowed {
    pub failed: BTreeMap<String, KeyProblem>,
    pub still_invited: usize,
}

pub struct KeyKeeper {
    live: Arc<dyn LiveService>,
    keys: Arc<dyn PageKeys>,
    people: Arc<dyn PagePeople>,
    turns: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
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

    async fn key(&self, page: &str) -> Result<Option<String>, KeyProblem> {
        let page = self.live.page(page).await.map_err(|_| KeyProblem::Later)?;
        Ok((page.mode == Mode::Private).then(|| key_for_room(&page.room)))
    }

    pub async fn follow(&self, turn: &KeyTurn) -> Result<KeysFollowed, KeyProblem> {
        let Some(key) = self.key(&turn.page).await? else {
            return Ok(KeysFollowed::default());
        };
        let people = self.people.joined(&turn.page).await;
        let people = people.map_err(|_| KeyProblem::Later)?;
        let mut readers = self.keys.readers(&key).await?;
        let mut joined = people.accounts;
        let mut failed = BTreeMap::new();
        loop {
            let (person, done) = match next_key_step(&joined, &readers) {
                None => break,
                Some(KeyStep::Give(person)) => {
                    (person.clone(), self.keys.share(&key, person).await)
                }
                Some(KeyStep::TakeBack(person)) => {
                    (person.clone(), self.keys.stop_sharing(&key, person).await)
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
        })
    }

    pub async fn take_back(&self, turn: &KeyTurn, account: &str) -> Result<(), KeyProblem> {
        match self.key(&turn.page).await? {
            Some(key) => self.keys.stop_sharing(&key, account).await,
            None => Ok(()),
        }
    }

    pub async fn still_reads(
        &self,
        pages: &[String],
        key: &str,
        account: &str,
    ) -> Result<bool, KeyProblem> {
        for page in pages {
            if self.key(page).await?.as_deref() == Some(key) {
                let joined = self.people.joined(page).await;
                let joined = joined.map_err(|_| KeyProblem::Later)?;
                return Ok(joined.accounts.contains(account));
            }
        }
        Ok(false)
    }

    pub async fn has_key(&self, page: &str) -> Result<Option<Vec<String>>, KeyProblem> {
        match self.key(page).await? {
            Some(key) => Ok(Some(self.keys.readers(&key).await?.into_iter().collect())),
            None => Ok(None),
        }
    }
}
