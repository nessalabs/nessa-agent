use super::ports::{
    EnterpriseIdSource, EnterprisePolicyEvaluator, EnterpriseStore, StoreAnswer, StoreFacts,
    StoreUnavailable,
};
use crate::domain::{
    Actor, Binding, Change, EnterpriseId, Permission, PersonId, Refusal, Revision, VerifiedEmail,
};
use nessa_auth::domain::PersonName;
use std::sync::Arc;

pub const MAX_ATTEMPTS: usize = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BindAnswer {
    Refused(Refusal),
    Busy,
    UnknownEnterprise,
    Unavailable,
}

pub struct Authority {
    store: Arc<dyn EnterpriseStore>,
    policy: Arc<dyn EnterprisePolicyEvaluator>,
    ids: Arc<dyn EnterpriseIdSource>,
}

impl Authority {
    pub fn new(
        store: Arc<dyn EnterpriseStore>,
        policy: Arc<dyn EnterprisePolicyEvaluator>,
        ids: Arc<dyn EnterpriseIdSource>,
    ) -> Self {
        Self { store, policy, ids }
    }

    pub fn ids(&self) -> &dyn EnterpriseIdSource {
        self.ids.as_ref()
    }

    pub async fn apply(
        &self,
        enterprise: &EnterpriseId,
        expected: Revision,
        actor: &Actor,
        change: &Change,
    ) -> StoreAnswer {
        let record = match self.store.read(enterprise).await {
            Ok(Some(record)) => record,
            Ok(None) => return StoreAnswer::UnknownEnterprise,
            Err(StoreUnavailable) => return StoreAnswer::Unavailable,
        };
        let permission = Permission {
            allowed: self.policy.evaluate(actor, change, &record),
            checked_at: record.revision(),
        };
        self.store
            .apply(
                enterprise,
                expected,
                change,
                StoreFacts { actor, permission },
            )
            .await
    }

    pub async fn apply_current(
        &self,
        enterprise: &EnterpriseId,
        actor: &Actor,
        change: &Change,
    ) -> StoreAnswer {
        let mut answer = StoreAnswer::Conflict;
        for _ in 0..MAX_ATTEMPTS {
            let record = match self.store.read(enterprise).await {
                Ok(Some(record)) => record,
                Ok(None) => return StoreAnswer::UnknownEnterprise,
                Err(StoreUnavailable) => return StoreAnswer::Unavailable,
            };
            answer = self
                .apply(enterprise, record.revision(), actor, change)
                .await;
            if answer != StoreAnswer::Conflict {
                return answer;
            }
        }
        answer
    }

    pub async fn bind(
        &self,
        enterprise: &EnterpriseId,
        actor: &Actor,
        binding: Binding,
        email: Option<VerifiedEmail>,
        display_name: PersonName,
    ) -> Result<(PersonId, Revision), BindAnswer> {
        let change = Change::Bind {
            minted: PersonId::of(&binding),
            binding: binding.clone(),
            email,
            display_name,
        };
        let mut answer = StoreAnswer::Conflict;
        for _ in 0..MAX_ATTEMPTS {
            let record = match self.store.read(enterprise).await {
                Ok(Some(record)) => record,
                Ok(None) => return Err(BindAnswer::UnknownEnterprise),
                Err(StoreUnavailable) => return Err(BindAnswer::Unavailable),
            };
            if !record.directory_caught_up() {
                return Err(BindAnswer::Busy);
            }
            answer = self
                .apply(enterprise, record.revision(), actor, &change)
                .await;
            if answer != StoreAnswer::Conflict {
                break;
            }
        }
        let committed = match answer {
            StoreAnswer::Committed(revision) => Some(revision),
            StoreAnswer::Unchanged => None,
            StoreAnswer::Conflict => return Err(BindAnswer::Busy),
            StoreAnswer::Refused(refusal) => return Err(BindAnswer::Refused(refusal)),
            StoreAnswer::UnknownEnterprise => return Err(BindAnswer::UnknownEnterprise),
            StoreAnswer::Unavailable => return Err(BindAnswer::Unavailable),
        };
        match self.store.read(enterprise).await {
            Ok(record) => record
                .and_then(|record| {
                    let person = record.resolve(&binding)?.id().clone();
                    Some((person, committed.unwrap_or(record.revision())))
                })
                .ok_or(BindAnswer::UnknownEnterprise),
            Err(StoreUnavailable) => Err(BindAnswer::Unavailable),
        }
    }
}
