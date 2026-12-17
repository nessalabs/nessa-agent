use crate::application::{EnterpriseFeed, EnterpriseStore, StoreAnswer, StoreFacts, ViewAnswer};
use crate::domain::{
    decide, found, not_modified, view_for, Actor, AuditEntry, AuditOutcome, Change, ChangeFacts,
    Commit, Decision, EnterpriseId, EnterpriseRecord, HeldMark, OrgHolder, Refusal, Revision,
};
use async_trait::async_trait;
use nessa_auth::domain::OrganizationId;
use std::collections::BTreeMap;
use tokio::sync::Mutex;

#[derive(Default)]
struct State {
    enterprises: BTreeMap<EnterpriseId, EnterpriseRecord>,
    audit: BTreeMap<EnterpriseId, Vec<AuditEntry>>,
}

impl State {
    fn holder(&self, organization: &OrganizationId) -> OrgHolder {
        let mut alone = None;
        for record in self.enterprises.values() {
            if !record.holds(organization) {
                continue;
            }
            if record.is_of_one() {
                alone = Some((
                    record.id().clone(),
                    record.people().map(|person| person.id().clone()).collect(),
                ));
            } else {
                return OrgHolder::Held {
                    by: record.id().clone(),
                };
            }
        }
        match alone {
            Some((of_one, people)) => OrgHolder::Alone { of_one, people },
            None => OrgHolder::Unknown,
        }
    }

    fn holder_of(&self, organization: &OrganizationId) -> Option<EnterpriseId> {
        match self.holder(organization) {
            OrgHolder::Held { by } => Some(by),
            OrgHolder::Alone { of_one, .. } => Some(of_one),
            OrgHolder::Unknown => None,
        }
    }

    fn record_audit(&mut self, entry: AuditEntry) {
        self.audit
            .entry(entry.enterprise().clone())
            .or_default()
            .push(entry);
    }

    fn commit(&mut self, commit: Commit) -> Result<AuditOutcome, Refusal> {
        if let Some(created) = &commit.create {
            if self.enterprises.contains_key(created.id()) {
                return Err(Refusal::EnterpriseIdTaken);
            }
        }
        let outcome = AuditOutcome::Committed {
            revision: commit.record.revision(),
            retired: commit.retire.clone(),
            created: commit.create.as_ref().map(|created| created.id().clone()),
        };
        if let Some(retired) = &commit.retire {
            self.enterprises.remove(retired);
        }
        if let Some(created) = commit.create {
            self.enterprises.insert(created.id().clone(), created);
        }
        self.enterprises
            .insert(commit.record.id().clone(), commit.record);
        Ok(outcome)
    }
}

pub struct MemoryAuthority {
    state: Mutex<State>,
    max_age_ms: u64,
}

impl MemoryAuthority {
    pub fn new(max_age_ms: u64) -> Self {
        Self {
            state: Mutex::new(State::default()),
            max_age_ms,
        }
    }

    pub async fn create(
        &self,
        record: EnterpriseRecord,
        actor: Actor,
        now_ms: u64,
    ) -> Result<(), Refusal> {
        let mut state = self.state.lock().await;
        if state.enterprises.contains_key(record.id()) {
            return Err(Refusal::EnterpriseIdTaken);
        }
        found(&record, &|organization: &OrganizationId| {
            state.holder(organization)
        })?;
        let entry = AuditEntry::founded(record.id().clone(), record.revision(), actor, now_ms);
        state.enterprises.insert(record.id().clone(), record);
        state.record_audit(entry);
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
        let outcome = match decision {
            Decision::Committed(commit) => match state.commit(*commit) {
                Ok(outcome) => outcome,
                Err(refusal) => AuditOutcome::Refused(refusal),
            },
            Decision::Unchanged => return StoreAnswer::Unchanged,
            Decision::Conflict => return StoreAnswer::Conflict,
            Decision::Refused(refusal) => AuditOutcome::Refused(refusal),
        };
        let answer = match &outcome {
            AuditOutcome::Committed { revision, .. } | AuditOutcome::Founded { revision } => {
                StoreAnswer::Committed(*revision)
            }
            AuditOutcome::Refused(refusal) => StoreAnswer::Refused(*refusal),
        };
        state.record_audit(AuditEntry::requested(
            enterprise.clone(),
            record.revision(),
            facts.actor.clone(),
            change.clone(),
            facts.permission,
            facts.now_ms,
            outcome,
        ));
        answer
    }

    async fn audit(&self, enterprise: &EnterpriseId) -> Vec<AuditEntry> {
        self.state
            .lock()
            .await
            .audit
            .get(enterprise)
            .cloned()
            .unwrap_or_default()
    }
}

#[async_trait]
impl EnterpriseFeed for MemoryAuthority {
    async fn view(
        &self,
        organization: &OrganizationId,
        after: Option<HeldMark>,
        now_ms: u64,
    ) -> ViewAnswer {
        let state = self.state.lock().await;
        let Some(enterprise) = state.holder_of(organization) else {
            return ViewAnswer::NotHeld;
        };
        let Some(record) = state.enterprises.get(&enterprise) else {
            return ViewAnswer::NotHeld;
        };
        if not_modified(after, record.revision(), now_ms, self.max_age_ms) {
            return ViewAnswer::NotModified;
        }
        match view_for(record, organization, now_ms, self.max_age_ms) {
            Some(view) => ViewAnswer::View(Box::new(view)),
            None => ViewAnswer::NotHeld,
        }
    }
}
