use crate::application::{EnterpriseFeed, EnterpriseStore, StoreAnswer, StoreFacts, ViewAnswer};
use crate::domain::{
    decide, view_for, Change, ChangeFacts, Decision, EnterpriseId, EnterpriseOfOne,
    EnterpriseRecord, OrgHolder, OrgState, Revision,
};
use async_trait::async_trait;
use nessa_auth::domain::OrganizationId;
use std::collections::BTreeMap;
use tokio::sync::Mutex;

#[derive(Default)]
struct State {
    enterprises: BTreeMap<EnterpriseId, EnterpriseRecord>,
}

impl State {
    fn holder(&self, organization: &OrganizationId) -> OrgHolder {
        let mut alone = None;
        for record in self.enterprises.values() {
            if !record.holds(organization) {
                continue;
            }
            if record.is_of_one() {
                alone = Some(record.id().clone());
            } else {
                return OrgHolder::Held {
                    by: record.id().clone(),
                };
            }
        }
        match alone {
            Some(of_one) => OrgHolder::Alone { of_one },
            None => OrgHolder::Unknown,
        }
    }

    fn holder_of(&self, organization: &OrganizationId) -> Option<EnterpriseId> {
        match self.holder(organization) {
            OrgHolder::Held { by } => Some(by),
            OrgHolder::Alone { of_one } => Some(of_one),
            OrgHolder::Unknown => None,
        }
    }

    fn commit(&mut self, before: &EnterpriseRecord, change: &Change, after: EnterpriseRecord) {
        match change {
            Change::Join { acceptance } => {
                if let OrgHolder::Alone { of_one } = self.holder(&acceptance.organization) {
                    self.enterprises.remove(&of_one);
                }
            }
            Change::FinishLeave {
                organization,
                next_of_one,
            } => {
                if let Some(row) = before.org(organization) {
                    let alone = EnterpriseRecord::of_one(EnterpriseOfOne {
                        id: next_of_one.clone(),
                        name: before.name().clone(),
                        identity: before.identity().clone(),
                        organization: organization.clone(),
                        organization_name: row.name().clone(),
                        keys: row.keys().clone(),
                        origin: row.origin().cloned(),
                    });
                    self.enterprises.insert(next_of_one.clone(), alone);
                }
            }
            _ => {}
        }
        self.enterprises.insert(after.id().clone(), after);
    }
}

pub struct MemoryAuthority {
    state: Mutex<State>,
    max_age_ms: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CreateRefusal {
    EnterpriseExists,
    OrganizationHeld,
}

impl MemoryAuthority {
    pub fn new(max_age_ms: u64) -> Self {
        Self {
            state: Mutex::new(State::default()),
            max_age_ms,
        }
    }

    pub async fn create(&self, record: EnterpriseRecord) -> Result<(), CreateRefusal> {
        let mut state = self.state.lock().await;
        if state.enterprises.contains_key(record.id()) {
            return Err(CreateRefusal::EnterpriseExists);
        }
        let held = record
            .orgs()
            .filter(|row| row.state() != OrgState::Left)
            .any(|row| state.holder(row.organization()) != OrgHolder::Unknown);
        if held {
            return Err(CreateRefusal::OrganizationHeld);
        }
        state.enterprises.insert(record.id().clone(), record);
        Ok(())
    }
}

#[async_trait]
impl EnterpriseStore for MemoryAuthority {
    async fn read(&self, enterprise: &EnterpriseId) -> Option<EnterpriseRecord> {
        self.state.lock().await.enterprises.get(enterprise).cloned()
    }

    async fn holder_of(&self, organization: &OrganizationId) -> Option<EnterpriseId> {
        self.state.lock().await.holder_of(organization)
    }

    async fn apply(
        &self,
        enterprise: &EnterpriseId,
        expected: Revision,
        change: &Change,
        facts: StoreFacts<'_>,
    ) -> StoreAnswer {
        let mut state = self.state.lock().await;
        let Some(record) = state.enterprises.get(enterprise).cloned() else {
            return StoreAnswer::UnknownEnterprise;
        };
        let decision = {
            let holder = |organization: &OrganizationId| state.holder(organization);
            decide(
                &record,
                expected,
                change,
                &ChangeFacts {
                    actor: facts.actor,
                    permission: facts.permission,
                    now_ms: facts.now_ms,
                    holder: &holder,
                },
            )
        };
        match decision {
            Decision::Committed(after) => {
                let revision = after.revision();
                state.commit(&record, change, *after);
                StoreAnswer::Committed(revision)
            }
            Decision::Unchanged => StoreAnswer::Unchanged,
            Decision::Conflict => StoreAnswer::Conflict,
            Decision::Refused(refusal) => StoreAnswer::Refused(refusal),
        }
    }
}

#[async_trait]
impl EnterpriseFeed for MemoryAuthority {
    async fn view(
        &self,
        organization: &OrganizationId,
        after: Option<Revision>,
        now_ms: u64,
    ) -> ViewAnswer {
        let state = self.state.lock().await;
        let Some(enterprise) = state.holder_of(organization) else {
            return ViewAnswer::NotHeld;
        };
        let Some(record) = state.enterprises.get(&enterprise) else {
            return ViewAnswer::NotHeld;
        };
        if after == Some(record.revision()) {
            return ViewAnswer::NotModified;
        }
        match view_for(record, organization, now_ms, self.max_age_ms) {
            Some(view) => ViewAnswer::View(Box::new(view)),
            None => ViewAnswer::NotHeld,
        }
    }
}
