use super::authority::Authority;
use super::ports::{EnterpriseIdSource, StoreAnswer};
use crate::domain::{
    Actor, Binding, Change, EnterpriseId, FeedCursor, ListedPerson, Milliseconds, ProviderRole,
    VerifiedEmail,
};
use async_trait::async_trait;
use nessa_auth::domain::PersonName;
use std::sync::Arc;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryPersonFact {
    pub binding: Binding,
    pub listed: bool,
    pub provider_role: Option<ProviderRole>,
    pub email: Option<VerifiedEmail>,
    pub display_name: PersonName,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryResyncPerson {
    pub binding: Binding,
    pub provider_role: Option<ProviderRole>,
    pub email: Option<VerifiedEmail>,
    pub display_name: PersonName,
}

#[async_trait]
pub trait EnterpriseDirectorySync: Send + Sync {
    async fn sync_person(
        &self,
        enterprise: &EnterpriseId,
        fact: DirectoryPersonFact,
        cursor: Option<FeedCursor>,
    ) -> StoreAnswer;

    async fn resync(
        &self,
        enterprise: &EnterpriseId,
        listed: Vec<DirectoryResyncPerson>,
        cursor: Option<FeedCursor>,
        taken_at_ms: Milliseconds,
    ) -> StoreAnswer;

    async fn set_caught_up(&self, enterprise: &EnterpriseId, caught_up: bool) -> StoreAnswer;
}

pub struct AuthorityDirectorySync {
    authority: Arc<Authority>,
    ids: Arc<dyn EnterpriseIdSource>,
}

impl AuthorityDirectorySync {
    pub fn new(authority: Arc<Authority>, ids: Arc<dyn EnterpriseIdSource>) -> Self {
        Self { authority, ids }
    }
}

#[async_trait]
impl EnterpriseDirectorySync for AuthorityDirectorySync {
    async fn sync_person(
        &self,
        enterprise: &EnterpriseId,
        fact: DirectoryPersonFact,
        cursor: Option<FeedCursor>,
    ) -> StoreAnswer {
        let change = Change::SyncPerson {
            binding: fact.binding,
            listed: fact.listed,
            provider_role: fact.provider_role,
            email: fact.email,
            display_name: fact.display_name,
            cursor,
            minted: self.ids.person_id(),
        };
        self.authority
            .apply_current(enterprise, &Actor::Authority, &change)
            .await
    }

    async fn resync(
        &self,
        enterprise: &EnterpriseId,
        listed: Vec<DirectoryResyncPerson>,
        cursor: Option<FeedCursor>,
        taken_at_ms: Milliseconds,
    ) -> StoreAnswer {
        let listed = listed
            .into_iter()
            .map(|entry| ListedPerson {
                binding: entry.binding,
                provider_role: entry.provider_role,
                email: entry.email,
                display_name: entry.display_name,
                minted: self.ids.person_id(),
            })
            .collect();
        let change = Change::Resync {
            listed,
            cursor,
            taken_at_ms,
        };
        self.authority
            .apply_current(enterprise, &Actor::Authority, &change)
            .await
    }

    async fn set_caught_up(&self, enterprise: &EnterpriseId, caught_up: bool) -> StoreAnswer {
        let change = Change::SetDirectoryCaughtUp { caught_up };
        self.authority
            .apply_current(enterprise, &Actor::Authority, &change)
            .await
    }
}
