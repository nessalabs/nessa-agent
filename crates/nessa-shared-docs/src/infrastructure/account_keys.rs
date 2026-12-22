use crate::application::{KeyKeeper, KeyProblem, PageKeys, SharedPages};
use async_trait::async_trait;
use nessa_account_key::application::{
    AccountKeys, Caller, Initiator, KeyReaders, KeySecret, KeySeen, Sessions,
};
use nessa_account_key::domain::{AccountKeyProblem, KeyServiceProblem};
use nessa_cloud_contract::{KeyRef, Mode};
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub struct AccountPageKeys {
    keys: Arc<AccountKeys>,
    sessions: Arc<dyn Sessions>,
    caller: Caller,
    seen: Mutex<HashMap<String, KeySeen>>,
}

impl AccountPageKeys {
    pub fn new(keys: Arc<AccountKeys>, sessions: Arc<dyn Sessions>, caller: Caller) -> Self {
        Self {
            keys,
            sessions,
            caller,
            seen: Mutex::default(),
        }
    }

    fn seen(&self) -> MutexGuard<'_, HashMap<String, KeySeen>> {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn problem(problem: AccountKeyProblem) -> KeyProblem {
    tracing::warn!(cause = problem.cause(), "a page's key could not be used");
    match problem {
        AccountKeyProblem::PersonChanged { .. } => KeyProblem::PersonChanged,
        AccountKeyProblem::NotTrusted
        | AccountKeyProblem::NotAllowed
        | AccountKeyProblem::TooManyPeople
        | AccountKeyProblem::Service(KeyServiceProblem::Forbidden | KeyServiceProblem::Refused) => {
            KeyProblem::Refused
        }
        _ => KeyProblem::Later,
    }
}

#[async_trait]
impl PageKeys for AccountPageKeys {
    async fn key_for(&self, key: &str) -> Result<KeySecret, KeyProblem> {
        let by = Initiator::Person(self.caller.clone());
        let seen = self.seen().get(key).copied();
        let found = self.keys.artifact_key_for(by, key, seen).await;
        let (secret, seen) = found.map_err(problem)?;
        self.seen().insert(key.to_owned(), seen);
        Ok(secret)
    }

    async fn open(&self, key: &KeyRef) -> Result<KeySecret, KeyProblem> {
        let session = self.sessions.current().ok_or(KeyProblem::Later)?;
        self.keys
            .open_artifact_key(&session.account, &key.key, Some(key.version), None)
            .await
            .map(|(secret, _)| secret)
            .map_err(problem)
    }

    async fn readers(&self, key: &str) -> Result<BTreeSet<String>, KeyProblem> {
        let people = self.keys.people_with_key(key).await.map_err(problem)?;
        Ok(people.into_iter().collect())
    }

    async fn share(&self, key: &str, account: &str) -> Result<(), KeyProblem> {
        let shared = self
            .keys
            .share_artifact_key(self.caller.clone(), key, account);
        shared.await.map_err(problem)
    }

    async fn stop_sharing(&self, key: &str, account: &str) -> Result<(), KeyProblem> {
        let stopped = self
            .keys
            .stop_sharing_artifact_key(self.caller.clone(), key, account);
        stopped.await.map_err(problem)
    }
}

pub struct PageKeyReaders {
    pages: Arc<dyn SharedPages>,
    keeper: Arc<KeyKeeper>,
}

impl PageKeyReaders {
    pub fn new(pages: Arc<dyn SharedPages>, keeper: Arc<KeyKeeper>) -> Self {
        Self { pages, keeper }
    }
}

#[async_trait]
impl KeyReaders for PageKeyReaders {
    async fn still_reads(&self, key: &str, person: &str) -> Result<bool, KeyServiceProblem> {
        let shared = self.pages.shared().await;
        let private: Vec<String> = shared
            .map_err(|_| KeyServiceProblem::Unavailable)?
            .into_iter()
            .filter(|one| one.mode == Mode::Private)
            .map(|one| one.page)
            .collect();
        self.keeper
            .still_reads(&private, key, person)
            .await
            .map_err(|_| KeyServiceProblem::Unavailable)
    }
}
