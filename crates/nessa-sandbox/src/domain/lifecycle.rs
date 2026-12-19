use std::time::Duration;

use nessa_deployment_core::StoreIncarnation;
use nessa_sandbox_core::lifecycle as core;
pub use nessa_sandbox_core::lifecycle::{HelloRefusal, ResetRefusal, WakeRefusal};

use super::{
    InstanceKey, InstanceNonce, InstanceState, Listed, ProviderKind, SandboxId, SandboxRecord,
    SnapshotRef,
};

pub type Decide = core::Decide<StoreIncarnation>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Wake {
    Ask {
        next: Box<SandboxRecord>,
        restore_from: Option<SnapshotRef>,
    },
    AlreadyLive,
}

pub fn wake(
    sandbox: &SandboxId,
    current: Option<&SandboxRecord>,
    provider: ProviderKind,
    spec_digest: [u8; 32],
    at: Decide,
) -> Result<Wake, WakeRefusal> {
    let current = current.map(SandboxRecord::to_core);
    core::wake(sandbox, current.as_ref(), provider, spec_digest, at).map(|result| match result {
        core::WakeCore::Ask { next, restore_from } => Wake::Ask {
            next: Box::new(SandboxRecord::from(*next)),
            restore_from,
        },
        core::WakeCore::AlreadyLive => Wake::AlreadyLive,
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Hello {
    Accept { next: Box<SandboxRecord> },
    Refuse(HelloRefusal),
}

pub fn hello(
    current: Option<&SandboxRecord>,
    key: &InstanceKey,
    instance: InstanceNonce,
    at: Decide,
) -> Hello {
    let current = current.map(SandboxRecord::to_core);
    let key = key.to_core();
    match core::hello(current.as_ref(), &key, instance, at) {
        core::HelloCore::Accept { next } => Hello::Accept {
            next: Box::new(SandboxRecord::from(*next)),
        },
        core::HelloCore::Refuse(refusal) => Hello::Refuse(refusal),
    }
}

pub fn wake_timeout(record: &SandboxRecord, budget: Duration, at: Decide) -> Option<SandboxRecord> {
    core::wake_timeout(&record.to_core(), budget, at).map(SandboxRecord::from)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Stopping {
    pub next: SandboxRecord,
    pub replaced: Option<SnapshotRef>,
}

pub fn commit_snapshot(
    asked: &SandboxRecord,
    snapshot: SnapshotRef,
    at: Decide,
) -> Option<Stopping> {
    core::commit_snapshot(&asked.to_core(), snapshot, at).map(|stopping| Stopping {
        next: SandboxRecord::from(stopping.next),
        replaced: stopping.replaced,
    })
}

pub fn give_up(lost: &SandboxRecord, at: Decide) -> Option<SandboxRecord> {
    core::give_up(&lost.to_core(), at).map(SandboxRecord::from)
}

pub fn settle(record: &SandboxRecord, state: InstanceState) -> Option<SandboxRecord> {
    core::settle(&record.to_core(), state).map(SandboxRecord::from)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reset {
    pub next: SandboxRecord,
    pub discarded: Option<SnapshotRef>,
    pub retire: InstanceKey,
}

pub fn reset(record: &SandboxRecord, at: Decide) -> Result<Reset, ResetRefusal> {
    core::reset(&record.to_core(), at).map(|reset| Reset {
        next: SandboxRecord::from(reset.next),
        discarded: reset.discarded,
        retire: InstanceKey::from(reset.retire),
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Destroy {
    pub next: Option<SandboxRecord>,
    pub discarded: Option<SnapshotRef>,
}

pub fn destroy(
    sandbox: &SandboxId,
    current: Option<&SandboxRecord>,
    provider: ProviderKind,
    at: Decide,
) -> Destroy {
    let current = current.map(SandboxRecord::to_core);
    let destroyed = core::destroy(sandbox, current.as_ref(), provider, at);
    Destroy {
        next: destroyed.next.map(SandboxRecord::from),
        discarded: destroyed.discarded,
    }
}

pub fn runner_lost(record: &SandboxRecord, absent: Duration, budget: Duration, at: Decide) -> bool {
    core::runner_lost(&record.to_core(), absent, budget, at)
}

pub fn roll_forward(record: &SandboxRecord, at: Decide) -> Option<SandboxRecord> {
    core::roll_forward(&record.to_core(), at).map(SandboxRecord::from)
}

pub fn serving_key(record: &SandboxRecord) -> Option<InstanceKey> {
    core::serving_key(&record.to_core()).map(InstanceKey::from)
}

pub fn orphans<'a>(record: Option<&SandboxRecord>, listed: &'a [Listed]) -> Vec<&'a Listed> {
    let serving = record.and_then(|rec| core::serving_key(&rec.to_core()));
    listed
        .iter()
        .filter(|instance| {
            core::is_orphan(serving.as_ref(), &instance.key.to_core(), instance.state)
        })
        .collect()
}
