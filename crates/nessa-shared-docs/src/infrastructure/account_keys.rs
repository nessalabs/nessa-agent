use crate::application::{KeyKeeper, KeyProblem, PageKeys, SharedPages};
use async_trait::async_trait;
use nessa_account_key::application::{
    AccountKeys, Initiator, KeyReaders, KeySecret, Order, StillReads,
};
use nessa_account_key::domain::{AccountKeyProblem, KeyServiceProblem};
use nessa_cloud_contract::{KeyRef, KeyUse};
use std::collections::BTreeSet;
use std::sync::Arc;

pub struct AccountPageKeys {
    keys: Arc<AccountKeys>,
}

impl AccountPageKeys {
    pub fn new(keys: Arc<AccountKeys>) -> Self {
        Self { keys }
    }

    async fn order(&self, by: Initiator) -> Result<Order, KeyProblem> {
        self.keys.admits(by).await.map_err(problem)
    }
}

fn problem(problem: AccountKeyProblem) -> KeyProblem {
    tracing::warn!(cause = problem.cause(), "a page's key could not be used");
    match problem {
        AccountKeyProblem::PersonChanged { .. } => KeyProblem::PersonChanged,
        AccountKeyProblem::KeyNotFound => KeyProblem::NotFound,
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
        let by = self.order(Initiator::Upkeep).await?;
        let found = self.keys.artifact_key_for(by, key, KeyUse::Page).await;
        found.map_err(problem)
    }

    async fn open(&self, key: &KeyRef) -> Result<KeySecret, KeyProblem> {
        let order = self.order(Initiator::Upkeep).await?;
        self.open_of(&order.session().account, key).await
    }

    async fn check_code(&self, account: &str) -> Result<String, KeyProblem> {
        self.keys.check_code(account).await.map_err(problem)
    }

    async fn open_of(&self, owner: &str, key: &KeyRef) -> Result<KeySecret, KeyProblem> {
        self.keys
            .open_artifact_key(owner, &key.key, KeyUse::Page, Some(key.version))
            .await
            .map_err(problem)
    }

    async fn readers(&self, key: &str) -> Result<BTreeSet<String>, KeyProblem> {
        let people = self.keys.people_with_key(key).await.map_err(problem)?;
        Ok(people.into_iter().collect())
    }

    async fn share(&self, key: &str, account: &str) -> Result<(), KeyProblem> {
        let by = self.order(Initiator::Upkeep).await?;
        let shared = self.keys.share_artifact_key(by, key, account);
        shared.await.map_err(problem)
    }

    async fn stop_sharing(
        &self,
        by: Initiator,
        key: &str,
        account: &str,
    ) -> Result<(), KeyProblem> {
        let by = self.order(by).await?;
        let stopped = self.keys.stop_sharing_artifact_key(by, key, account);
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
    async fn still_reads(&self, key: &str, person: &str) -> Result<StillReads, KeyServiceProblem> {
        let shared = self.pages.shared().await;
        let private: Vec<String> = shared
            .map_err(|_| KeyServiceProblem::Unavailable)?
            .private()
            .into_iter()
            .collect();
        self.keeper
            .still_reads(&private, key, person)
            .await
            .map(|known| match known {
                Some(true) => StillReads::Yes,
                Some(false) => StillReads::No,
                None => StillReads::NotKnownHere,
            })
            .map_err(|_| KeyServiceProblem::Unavailable)
    }
}
