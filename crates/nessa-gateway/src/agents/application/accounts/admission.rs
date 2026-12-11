//! The one admission every process on an account goes through, and the
//! start step that ends what older gateway runs left running
//! (docs/state/services/gateway/agent-accounts.md: `AtomicLease`,
//! `OneAdmission`, `StartProcessSweep`).
//!
//! ```text
//! admit(agent, account, purpose) ─[lock]─▶ presence ─▶ admissible? ─▶ record ─▶ lease
//! lease.spawned(group)           ──▶ record names group and start ──▶ child runs
//! lease dropped                  ─[lock]─▶ lease count down; group still runs? hold its account
//!                                    ──▶ end the group ──▶ confirmed gone? ─[lock]─▶ drop the hold,
//!                                    delete the record : keep both
//! start                          ──▶ every record of an older run: end its group if still
//!                                    that group ──▶ confirmed gone? delete the record
//!                                    : keep it and hold its account ──▶ folder sweep
//! admit on a held account        ─[lock]─▶ held group gone? forget it : refuse
//! admit a logout                  ─[lock]─▶ refused while any other lease holds the account
//! ```
//!
//! A group the start cannot confirm gone (a process can sit in
//! uninterruptible I/O past the wait) keeps its record, so the next start
//! tries again, and its account admits nothing, not even a removal's logout,
//! until an admission finds that group gone (`HoldUnconfirmed`). Every other
//! account is served as usual.
//!
//! The check, the record and the lease count change under one lock. The
//! registry is the only writer of an account's state, and marking an account
//! removing must take this same lock (`AtomicLease`), so no opening is granted
//! on an account a removal has already marked. A logout, the removal's own
//! opening, is admitted only once no other lease holds the account
//! (`WaitLeases`).

use super::{AccountCommandError, AccountStoreFailed, AgentAccounts};
use nessa_types::agents::accounts::{admissible, AccountPresence, AgentAccountId};
use nessa_types::agents::launch::{
    AccountRef, LaunchIdentity, OpeningGate, OpeningLease, OpeningPurpose, OpeningRefusal,
};
use nessa_types::agents::AgentId;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

/// The refusal an opening on an account it may not use gets.
pub const ACCOUNT_UNAVAILABLE: &str = "account_unavailable";
/// The refusal an opening gets when the registry could not record it.
pub const ACCOUNT_STORE_UNAVAILABLE: &str = "account_store_unavailable";

/// One process record: what the registry wrote at admission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessRecord {
    pub sequence: i64,
    pub agent: AgentId,
    pub account: AgentAccountId,
    /// The gateway run that wrote it.
    pub run: String,
    /// The process group and its leader's start time, once it was spawned.
    pub spawned: Option<(u32, u64)>,
}

/// What a new record holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewProcessRecord<'a> {
    pub agent: AgentId,
    pub account: &'a AgentAccountId,
    pub purpose: OpeningPurpose,
    pub gateway_run: &'a str,
    pub admitted_at_ms: i64,
}

/// The durable process records. Only the registry writes them.
pub trait AccountProcessRecords: Send + Sync {
    /// Whether the account's row is there, and in which state.
    fn presence(
        &self,
        agent: AgentId,
        account: &AgentAccountId,
    ) -> Result<AccountPresence, AccountStoreFailed>;
    /// Write a record before the process starts; its sequence names it.
    fn record(&self, record: &NewProcessRecord<'_>) -> Result<i64, AccountStoreFailed>;
    /// The spawned process's group and its leader's start time.
    fn spawned(&self, sequence: i64, group: u32, started: u64) -> Result<(), AccountStoreFailed>;
    /// Delete a record once its process has ended.
    fn forget(&self, sequence: i64) -> Result<(), AccountStoreFailed>;
    /// Every record another gateway run wrote.
    fn left_by_other_runs(&self, run: &str) -> Result<Vec<ProcessRecord>, AccountStoreFailed>;
}

/// The machine's process groups.
pub trait ProcessGroups: Send + Sync {
    /// When the process `group` is named after started, in the system's own
    /// units; `None` when it cannot be read (or on a system this cannot read
    /// at all). A record then keeps no start, and the start step goes by
    /// whether the group still has members.
    fn started(&self, group: u32) -> Option<u64>;
    /// When the machine last booted, in seconds since the epoch; `None` when
    /// it cannot be read.
    fn boot(&self) -> Option<u64>;
    /// Whether `group`, recorded in this boot with its leader started at
    /// `started`, is still that group: its leader is there with that start,
    /// or the leader has exited and a member started at or after it still
    /// runs. An unknown start (`0`) is never taken as still running.
    fn still_runs(&self, group: u32, started: u64) -> bool;
    /// End every process in `group`, recorded with its leader started at
    /// `started`, and wait a bounded time for it to be gone.
    fn end(&self, group: u32, started: u64) -> GroupEnd;
}

/// What ending a process group found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupEnd {
    /// The group no longer runs.
    Gone,
    /// The signal could not be sent, or the group still ran when the wait
    /// ran out.
    Unconfirmed,
}

/// A group an older run left that the start could not confirm gone.
#[derive(Clone, Debug, PartialEq, Eq)]
struct HeldGroup {
    sequence: i64,
    group: u32,
    started: u64,
}

/// The registry's in-memory admission state, under one lock: the openings
/// that hold each account now, and the older runs' groups that hold one.
#[derive(Default)]
pub(super) struct LeaseState {
    counts: BTreeMap<(AgentId, AgentAccountId), usize>,
    held: BTreeMap<(AgentId, AgentAccountId), Vec<HeldGroup>>,
}

/// [`LeaseState`] behind its lock.
#[derive(Default)]
pub(super) struct Leases(Mutex<LeaseState>);

impl Leases {
    pub(super) fn lock(&self) -> MutexGuard<'_, LeaseState> {
        self.0.lock().unwrap_or_else(|poison| poison.into_inner())
    }
}

/// What admission needs besides the rows: the records, the machine's
/// process groups and this gateway run's id.
pub struct AdmissionParts {
    pub records: Box<dyn AccountProcessRecords>,
    pub groups: Box<dyn ProcessGroups>,
    /// This gateway run's id, unique per run. [`gateway_run`] makes one that
    /// names the boot it ran in.
    pub gateway_run: String,
    /// The wall clock, in milliseconds, for a record's admission time.
    pub now_ms: fn() -> i64,
}

/// A gateway run id that names the boot it runs in: `<boot>/<unique>`, or
/// `unknown/<unique>` when the boot cannot be read.
pub fn gateway_run(boot: Option<u64>, unique: &str) -> String {
    match boot {
        Some(boot) => format!("{boot}/{unique}"),
        None => format!("unknown/{unique}"),
    }
}

/// The boot a run id names, when it names one.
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

/// The name a purpose has in the process records.
pub fn purpose_name(purpose: OpeningPurpose) -> &'static str {
    store_name(purpose)
}

impl AgentAccounts {
    /// Admit one process of `agent` on `account` for `purpose`. On yes the
    /// record is written and the lease taken in the same step, under the
    /// lock a removal marks an account with.
    ///
    /// Whether the account is signed in is the sign-in checks' answer, which
    /// arrive later; until then admission treats it as signed in.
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
            let label = crate::agents::domain::accounts::AccountLabel::parse(super::DEFAULT_LABEL)
                .map_err(|_| OpeningRefusal {
                    code: ACCOUNT_STORE_UNAVAILABLE,
                })?;
            self.store
                .seed_defaults(&[agent], &label)
                .map_err(unavailable)?;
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

    /// Whether a group an older run left on `account` may still run. One
    /// found gone is forgotten here, its record with it.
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

    /// How many openings hold `account` now.
    pub fn leases_on(&self, agent: AgentId, account: &AgentAccountId) -> usize {
        self.leases
            .lock()
            .counts
            .get(&(agent, account.clone()))
            .copied()
            .unwrap_or(0)
    }

    /// End every process group an older gateway run of this boot recorded
    /// that still runs, and delete its record once it is gone. A group not
    /// confirmed gone keeps its record and holds its account. A record from
    /// an earlier boot, or from a run whose boot is unknown, names no
    /// process that can still run, so it is only deleted. Runs at start,
    /// before serving.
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

/// One admitted process's hold on its account. Dropping it gives the lease
/// back. The record goes only once its group is confirmed gone: a lease
/// dropped while its group still runs (a stop that cancels the task owning
/// it) first holds its account, as for an older run's group, then ends the
/// group. A group confirmed gone drops the hold and the record; otherwise
/// both stay, so no opening is admitted beside it and the next start sweeps it.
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

/// The registry as the gate every agent launch asks.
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
