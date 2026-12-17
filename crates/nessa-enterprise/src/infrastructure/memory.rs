use crate::application::{
    EnterpriseFeed, EnterpriseStore, StoreAnswer, StoreFacts, StoreRead, ViewAnswer,
};
use crate::domain::{
    decide, found, holder_among, not_modified, view_for, Actor, AuditEntry, AuditedRequest, Change,
    ChangeFacts, Commit, Decision, EnterpriseId, EnterpriseRecord, HeldMark, OrgHolder, Refusal,
    Revision,
};
use async_trait::async_trait;
use nessa_auth::domain::OrganizationId;
use std::collections::BTreeMap;
use tokio::sync::Mutex;

#[derive(Default)]
struct State {
    enterprises: BTreeMap<EnterpriseId, EnterpriseRecord>,
    audit: BTreeMap<EnterpriseId, Vec<AuditEntry>>,
    versions: BTreeMap<(EnterpriseId, Revision), EnterpriseRecord>,
}

impl State {
    fn holder(&self, organization: &OrganizationId) -> OrgHolder {
        holder_among(organization, self.enterprises.values())
    }

    fn record_audit(&mut self, entry: AuditEntry) {
        self.audit
            .entry(entry.enterprise().clone())
            .or_default()
            .push(entry);
    }

    fn keep(&mut self, record: EnterpriseRecord) {
        self.versions
            .insert((record.id().clone(), record.revision()), record.clone());
        self.enterprises.insert(record.id().clone(), record);
    }

    fn used(&self, enterprise: &EnterpriseId) -> bool {
        self.enterprises.contains_key(enterprise) || self.audit.contains_key(enterprise)
    }

    fn commit(&mut self, commit: Commit, entries: Vec<AuditEntry>) -> Result<Revision, Refusal> {
        if let Some(created) = &commit.create {
            if self.used(created.id()) {
                return Err(Refusal::EnterpriseIdTaken);
            }
        }
        let revision = commit.record.revision();
        if let Some(retired) = &commit.retire {
            self.enterprises.remove(retired);
        }
        if let Some(created) = commit.create {
            self.keep(created);
        }
        self.keep(commit.record);
        for entry in entries {
            self.record_audit(entry);
        }
        Ok(revision)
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
}

#[async_trait]
impl EnterpriseStore for MemoryAuthority {
    async fn found(&self, record: EnterpriseRecord, actor: &Actor, now_ms: u64) -> StoreAnswer {
        let mut state = self.state.lock().await;
        if state.used(record.id()) {
            return StoreAnswer::Refused(Refusal::EnterpriseIdTaken);
        }
        if let Err(refusal) = found(&record, &|organization: &OrganizationId| {
            state.holder(organization)
        }) {
            return StoreAnswer::Refused(refusal);
        }
        let revision = record.revision();
        let entry = AuditEntry::founded(record.id().clone(), revision, actor.clone(), now_ms);
        state.keep(record);
        state.record_audit(entry);
        StoreAnswer::Committed(revision)
    }

    async fn read(&self, enterprise: &EnterpriseId) -> StoreRead<Option<EnterpriseRecord>> {
        Ok(self.state.lock().await.enterprises.get(enterprise).cloned())
    }

    async fn holder_of(&self, organization: &OrganizationId) -> StoreRead<Option<EnterpriseId>> {
        Ok(self
            .state
            .lock()
            .await
            .holder(organization)
            .enterprise()
            .cloned())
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
        let request = AuditedRequest {
            enterprise,
            before: record.revision(),
            actor: facts.actor,
            change,
            permission: facts.permission,
            at_ms: facts.now_ms,
        };
        let refusal = match decision {
            Decision::Committed(commit) => {
                let entries = request.committed(&commit);
                match state.commit(*commit, entries) {
                    Ok(revision) => return StoreAnswer::Committed(revision),
                    Err(refusal) => refusal,
                }
            }
            Decision::Unchanged => return StoreAnswer::Unchanged,
            Decision::Conflict => return StoreAnswer::Conflict,
            Decision::Refused(refusal) => refusal,
        };
        state.record_audit(request.refused(refusal));
        StoreAnswer::Refused(refusal)
    }

    async fn audit(&self, enterprise: &EnterpriseId) -> StoreRead<Vec<AuditEntry>> {
        Ok(self
            .state
            .lock()
            .await
            .audit
            .get(enterprise)
            .cloned()
            .unwrap_or_default())
    }

    async fn record_at(
        &self,
        enterprise: &EnterpriseId,
        revision: Revision,
    ) -> StoreRead<Option<EnterpriseRecord>> {
        Ok(self
            .state
            .lock()
            .await
            .versions
            .get(&(enterprise.clone(), revision))
            .cloned())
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
        let Some(enterprise) = state.holder(organization).enterprise().cloned() else {
            return ViewAnswer::NotHeld;
        };
        let Some(record) = state.enterprises.get(&enterprise) else {
            return ViewAnswer::NotHeld;
        };
        if not_modified(after.as_ref(), record, now_ms, self.max_age_ms) {
            return ViewAnswer::NotModified;
        }
        match view_for(record, organization, now_ms, self.max_age_ms) {
            Some(view) => ViewAnswer::View(Box::new(view)),
            None => ViewAnswer::NotHeld,
        }
    }
}
