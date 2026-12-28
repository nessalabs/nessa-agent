use super::{AccountCommandError, AccountStoreFailed, AgentAccounts};
use nessa_types::agents::accounts::{admissible, AccountPresence, AgentAccountId};
use nessa_types::agents::launch::{
    AccountRef, LaunchIdentity, OpeningGate, OpeningLease, OpeningPurpose, OpeningRefusal,
};
use nessa_types::agents::AgentId;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

pub const ACCOUNT_UNAVAILABLE: &str = "account_unavailable";
pub const ACCOUNT_STORE_UNAVAILABLE: &str = "unavailable";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessRecord {
    pub sequence: i64,
    pub agent: AgentId,
    pub account: AgentAccountId,
    pub run: String,
    pub spawned: Option<(u32, u64)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewProcessRecord<'a> {
    pub agent: AgentId,
    pub account: &'a AgentAccountId,
    pub purpose: OpeningPurpose,
    pub gateway_run: &'a str,
    pub admitted_at_ms: i64,
}

pub trait AccountProcessRecords: Send + Sync {
    fn presence(
        &self,
        agent: AgentId,
        account: &AgentAccountId,
    ) -> Result<AccountPresence, AccountStoreFailed>;
    fn record(&self, record: &NewProcessRecord<'_>) -> Result<i64, AccountStoreFailed>;
    fn spawned(&self, sequence: i64, group: u32, started: u64) -> Result<(), AccountStoreFailed>;
    fn forget(&self, sequence: i64) -> Result<(), AccountStoreFailed>;
    fn left_by_other_runs(&self, run: &str) -> Result<Vec<ProcessRecord>, AccountStoreFailed>;
}

pub trait ProcessGroups: Send + Sync {
    fn started(&self, group: u32) -> Option<u64>;
    fn boot(&self) -> Option<u64>;
    fn still_runs(&self, group: u32, started: u64) -> bool;
    fn end(&self, group: u32, started: u64) -> GroupEnd;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupEnd {
    Gone,
    Unconfirmed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct HeldGroup {
    sequence: i64,
    group: u32,
    started: u64,
}

#[derive(Default)]
pub(super) struct LeaseState {
    counts: BTreeMap<(AgentId, AgentAccountId), usize>,
    held: BTreeMap<(AgentId, AgentAccountId), Vec<HeldGroup>>,
}

#[derive(Default)]
pub(super) struct Leases(Mutex<LeaseState>);

impl Leases {
    pub(super) fn lock(&self) -> MutexGuard<'_, LeaseState> {
        self.0.lock().unwrap_or_else(|poison| poison.into_inner())
    }
}

pub struct AdmissionParts {
    pub records: Box<dyn AccountProcessRecords>,
    pub groups: Box<dyn ProcessGroups>,
    pub gateway_run: String,
    pub now_ms: fn() -> i64,
}

pub fn gateway_run(boot: Option<u64>, unique: &str) -> String {
    match boot {
        Some(boot) => format!("{boot}/{unique}"),
        None => format!("unknown/{unique}"),
    }
}

fn boot_of(run: &str) -> Option<&str> {
    run.split_once('/')
        .map(|(boot, _)| boot)
        .filter(|boot| *boot != "unknown")
}

fn store_name(purpose: OpeningPurpose) -> &'static str {
    match purpose {
        OpeningPurpose::Turn => "turn",
        OpeningPurpose::Resume => "resume",
        OpeningPurpose::Read => "read",
        OpeningPurpose::Delivery => "delivery",
        OpeningPurpose::App => "app",
        OpeningPurpose::WarmUp => "warmup",
        OpeningPurpose::Delete => "erase",
        OpeningPurpose::StatusProbe => "status",
        OpeningPurpose::Logout => "logout",
    }
}

pub fn purpose_name(purpose: OpeningPurpose) -> &'static str {
    store_name(purpose)
}

impl AgentAccounts {
    pub fn admit(
        self: &Arc<Self>,
        agent: AgentId,
        account: &AgentAccountId,
        purpose: OpeningPurpose,
    ) -> Result<AccountLease, OpeningRefusal> {
        let unavailable = |_| OpeningRefusal {
            code: ACCOUNT_STORE_UNAVAILABLE,
        };
        let mut leases = self.leases.lock();
        let mut presence = self
            .admission
            .records
            .presence(agent, account)
            .map_err(unavailable)?;
        if presence == AccountPresence::Gone
            && account.is_default()
            && self.catalog.current().agents().get(agent).is_some()
        {
            self.seed_defaults(&[agent]).map_err(|_| OpeningRefusal {
                code: ACCOUNT_STORE_UNAVAILABLE,
            })?;
            presence = self
                .admission
                .records
                .presence(agent, account)
                .map_err(unavailable)?;
        }
        let busy = purpose == OpeningPurpose::Logout
            && leases.counts.contains_key(&(agent, account.clone()));
        if !admissible(presence, true, purpose)
            || busy
            || self.still_held(&mut leases, agent, account)
        {
            return Err(OpeningRefusal {
                code: ACCOUNT_UNAVAILABLE,
            });
        }
        let sequence = self
            .admission
            .records
            .record(&NewProcessRecord {
                agent,
                account,
                purpose,
                gateway_run: &self.admission.gateway_run,
                admitted_at_ms: (self.admission.now_ms)(),
            })
            .map_err(unavailable)?;
        *leases.counts.entry((agent, account.clone())).or_default() += 1;
        Ok(AccountLease {
            registry: self.clone(),
            agent,
            account: account.clone(),
            sequence,
            spawned: None,
        })
    }

    fn still_held(
        &self,
        leases: &mut LeaseState,
        agent: AgentId,
        account: &AgentAccountId,
    ) -> bool {
        let key = (agent, account.clone());
        let Some(held) = leases.held.get_mut(&key) else {
            return false;
        };
        held.retain(|old| {
            if self.admission.groups.still_runs(old.group, old.started) {
                return true;
            }
            if self.admission.records.forget(old.sequence).is_err() {
                tracing::warn!(
                    agent = agent.name(),
                    sequence = old.sequence,
                    "a gone group's record could not be deleted; the next start drops it"
                );
            }
            false
        });
        if held.is_empty() {
            leases.held.remove(&key);
            false
        } else {
            true
        }
    }

    pub fn leases_on(&self, agent: AgentId, account: &AgentAccountId) -> usize {
        self.leases
            .lock()
            .counts
            .get(&(agent, account.clone()))
            .copied()
            .unwrap_or(0)
    }

    pub(super) fn end_older_processes(&self) -> Result<(), AccountCommandError> {
        let records = &self.admission.records;
        let groups = &self.admission.groups;
        let boot = boot_of(&self.admission.gateway_run);
        let mut leases = self.leases.lock();
        for record in records.left_by_other_runs(&self.admission.gateway_run)? {
            let this_boot = boot.is_some() && boot_of(&record.run) == boot;
            if let (true, Some((group, started))) = (this_boot, record.spawned) {
                if groups.still_runs(group, started)
                    && groups.end(group, started) == GroupEnd::Unconfirmed
                {
                    tracing::warn!(
                        agent = record.agent.name(),
                        group,
                        "a process group an older run left could not be confirmed gone; \
                         its account admits nothing until it is"
                    );
                    leases
                        .held
                        .entry((record.agent, record.account))
                        .or_default()
                        .push(HeldGroup {
                            sequence: record.sequence,
                            group,
                            started,
                        });
                    continue;
                }
            }
            records.forget(record.sequence)?;
        }
        Ok(())
    }

    fn release(
        &self,
        agent: AgentId,
        account: &AgentAccountId,
        sequence: i64,
        spawned: Option<(u32, u64)>,
    ) {
        let groups = &self.admission.groups;
        let key = (agent, account.clone());
        let running = {
            let mut leases = self.leases.lock();
            if let Some(count) = leases.counts.get_mut(&key) {
                *count -= 1;
                if *count == 0 {
                    leases.counts.remove(&key);
                }
            }
            let running = spawned.filter(|&(group, started)| groups.still_runs(group, started));
            if let Some((group, started)) = running {
                leases.held.entry(key.clone()).or_default().push(HeldGroup {
                    sequence,
                    group,
                    started,
                });
            }
            running
        };
        if let Some((group, started)) = running {
            if groups.end(group, started) == GroupEnd::Unconfirmed {
                tracing::warn!(
                    agent = agent.name(),
                    group,
                    "a released process group could not be confirmed gone; \
                     its record stays and its account admits nothing until it is"
                );
                return;
            }
            let mut leases = self.leases.lock();
            let Some(held) = leases.held.get_mut(&key) else {
                return;
            };
            let before = held.len();
            held.retain(|old| old.sequence != sequence);
            let ours = held.len() != before;
            if held.is_empty() {
                leases.held.remove(&key);
            }
            if !ours {
                return;
            }
            self.forget_ended(agent, sequence);
            return;
        }
        self.forget_ended(agent, sequence);
    }

    fn forget_ended(&self, agent: AgentId, sequence: i64) {
        if self.admission.records.forget(sequence).is_err() {
            tracing::warn!(
                agent = agent.name(),
                sequence,
                "an ended process's record could not be deleted; the next start sweeps it"
            );
        }
    }
}

pub struct AccountLease {
    registry: Arc<AgentAccounts>,
    agent: AgentId,
    account: AgentAccountId,
    sequence: i64,
    spawned: Option<(u32, u64)>,
}

impl OpeningLease for AccountLease {
    fn spawned(&mut self, group: u32) -> Result<(), OpeningRefusal> {
        let unavailable = OpeningRefusal {
            code: ACCOUNT_STORE_UNAVAILABLE,
        };
        let started = self.registry.admission.groups.started(group).unwrap_or(0);
        self.spawned = Some((group, started));
        self.registry
            .admission
            .records
            .spawned(self.sequence, group, started)
            .map_err(|_| unavailable)
    }
}

impl Drop for AccountLease {
    fn drop(&mut self) {
        self.registry
            .release(self.agent, &self.account, self.sequence, self.spawned);
    }
}

pub struct AccountGate(pub Arc<AgentAccounts>);

impl OpeningGate for AccountGate {
    fn admit(
        &self,
        identity: &LaunchIdentity,
        purpose: OpeningPurpose,
    ) -> Result<Box<dyn OpeningLease>, OpeningRefusal> {
        let account = match &identity.account {
            AccountRef::Default => AgentAccountId::default_account(),
            AccountRef::Registered(id) => id.clone(),
        };
        Ok(Box::new(self.0.admit(identity.agent, &account, purpose)?))
    }
}
