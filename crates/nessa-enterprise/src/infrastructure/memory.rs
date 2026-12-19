use crate::application::{
    apply_in, found_in, holder_of_in, view_in, AuditAppended, AuthorityAudit, EnterpriseFeed,
    EnterpriseStore, StoreAnswer, StoreFacts, StoreRead, StoreTransaction, StoreUnavailable,
    ViewAnswer, Writes,
};
use crate::domain::{
    Actor, AuditEntry, AuthorityAppend, AuthorityAuditEntry, AuthorityHistory, Change,
    EnterpriseId, EnterpriseRecord, HeldMark, Revision,
};
use async_trait::async_trait;
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::OrganizationId;
use std::collections::BTreeMap;
use std::sync::Arc;
use tokio::sync::Mutex;

#[derive(Default)]
struct State {
    enterprises: BTreeMap<EnterpriseId, EnterpriseRecord>,
    audit: BTreeMap<EnterpriseId, Vec<AuditEntry>>,
    versions: BTreeMap<(EnterpriseId, Revision), EnterpriseRecord>,
    authority_audit: AuthorityHistory,
}

#[derive(Debug)]
struct Broken(String);

impl State {
    fn keep(&mut self, record: &EnterpriseRecord) {
        self.versions
            .insert((record.id().clone(), record.revision()), record.clone());
        self.enterprises.insert(record.id().clone(), record.clone());
    }

    fn at(&self, enterprise: &EnterpriseId, revision: Revision) -> bool {
        self.enterprises
            .get(enterprise)
            .is_some_and(|record| record.revision() == revision)
    }
}

impl StoreTransaction for State {
    type Error = Broken;

    fn current(&mut self, enterprise: &EnterpriseId) -> Result<Option<EnterpriseRecord>, Broken> {
        Ok(self.enterprises.get(enterprise).cloned())
    }

    fn naming(&mut self, organization: &OrganizationId) -> Result<Vec<EnterpriseRecord>, Broken> {
        Ok(self
            .enterprises
            .values()
            .filter(|record| record.org(organization).is_some())
            .cloned()
            .collect())
    }

    fn used(&mut self, enterprise: &EnterpriseId) -> Result<bool, Broken> {
        Ok(self.enterprises.contains_key(enterprise) || self.audit.contains_key(enterprise))
    }

    fn commit(&mut self, writes: Writes<'_>, entries: &[AuditEntry]) -> Result<(), Broken> {
        let retired_current = writes
            .retire
            .is_none_or(|(retired, revision)| self.at(retired, revision));
        if !self.at(writes.record.id(), writes.before) || !retired_current {
            return Err(Broken("a record moved under the lock".into()));
        }
        if let Some((retired, _)) = writes.retire {
            self.enterprises.remove(retired);
        }
        if let Some(created) = writes.create {
            self.keep(created);
        }
        self.keep(writes.record);
        self.append(entries)
    }

    fn create(&mut self, record: &EnterpriseRecord, entry: &AuditEntry) -> Result<(), Broken> {
        self.keep(record);
        self.append(std::slice::from_ref(entry))
    }

    fn append(&mut self, entries: &[AuditEntry]) -> Result<(), Broken> {
        for entry in entries {
            self.audit
                .entry(entry.enterprise().clone())
                .or_default()
                .push(entry.clone());
        }
        Ok(())
    }
}

fn settled<T>(answer: Result<T, Broken>, failed: T) -> T {
    answer.unwrap_or_else(|Broken(why)| {
        tracing::error!(
            why,
            "the in-memory enterprise store broke its own invariant"
        );
        failed
    })
}

pub struct MemoryAuthority {
    state: Mutex<State>,
    max_age_ms: u64,
    clock: Arc<dyn Clock>,
}

impl MemoryAuthority {
    pub fn new(max_age_ms: u64, clock: Arc<dyn Clock>) -> Self {
        Self {
            state: Mutex::new(State::default()),
            max_age_ms,
            clock,
        }
    }
}

#[async_trait]
impl EnterpriseStore for MemoryAuthority {
    async fn found(&self, record: EnterpriseRecord, actor: &Actor) -> StoreAnswer {
        let mut state = self.state.lock().await;
        let now_ms = self.clock.unix_milliseconds();
        settled(
            found_in(&mut *state, &record, actor, now_ms),
            StoreAnswer::Unavailable,
        )
    }

    async fn read(&self, enterprise: &EnterpriseId) -> StoreRead<Option<EnterpriseRecord>> {
        Ok(self.state.lock().await.enterprises.get(enterprise).cloned())
    }

    async fn holder_of(&self, organization: &OrganizationId) -> StoreRead<Option<EnterpriseId>> {
        let mut state = self.state.lock().await;
        holder_of_in(&mut *state, organization).map_err(|_| StoreUnavailable)
    }

    async fn apply(
        &self,
        enterprise: &EnterpriseId,
        expected: Revision,
        change: &Change,
        facts: StoreFacts<'_>,
    ) -> StoreAnswer {
        let mut state = self.state.lock().await;
        let now_ms = self.clock.unix_milliseconds();
        settled(
            apply_in(
                &mut *state,
                enterprise,
                expected,
                change,
                &facts,
                now_ms,
                self.max_age_ms,
            ),
            StoreAnswer::Unavailable,
        )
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

    async fn leaving(
        &self,
    ) -> StoreRead<Vec<(EnterpriseId, OrganizationId, crate::domain::Milliseconds)>> {
        let state = self.state.lock().await;
        let mut out = Vec::new();
        for record in state.enterprises.values() {
            for row in record.orgs() {
                if row.state() == crate::domain::OrgState::Leaving {
                    if let Some(due) = row.leave_due_at_ms() {
                        out.push((record.id().clone(), row.organization().clone(), due));
                    }
                }
            }
        }
        Ok(out)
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
        let mut state = self.state.lock().await;
        settled(
            view_in(
                &mut *state,
                organization,
                after.as_ref(),
                now_ms,
                self.max_age_ms,
            ),
            ViewAnswer::Unavailable,
        )
    }
}

#[async_trait]
impl AuthorityAudit for MemoryAuthority {
    async fn append(&self, appends: Vec<AuthorityAppend>) -> AuditAppended {
        let mut state = self.state.lock().await;
        let at_ms = self.clock.unix_milliseconds();
        let mut next = state.authority_audit.clone();
        let mut numbers = Vec::new();
        for append in appends {
            match next.append(AuthorityAuditEntry::stamped(append, at_ms)) {
                Ok(number) => numbers.push(number),
                Err(impossible) => return AuditAppended::Refused(impossible),
            }
        }
        state.authority_audit = next;
        AuditAppended::Appended(numbers)
    }

    async fn read(&self) -> StoreRead<AuthorityHistory> {
        Ok(self.state.lock().await.authority_audit.clone())
    }
}
