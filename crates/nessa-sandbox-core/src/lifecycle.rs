use std::time::Duration;

use crate::ids::{
    Generation, InstanceKeyCore, InstanceNonce, SandboxId, SandboxIdentity, SnapshotRefCore,
};
use crate::instance::{InstanceState, ListedCore, ProviderKind};
use crate::record::{SandboxRecordCore, SandboxState};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Decide<St = [u8; 16]> {
    pub store: St,
    pub now_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WakeCore<S = SandboxId, C = String, St = [u8; 16], SnapId = String, D = [u8; 32]> {
    Ask {
        next: Box<SandboxRecordCore<S, C, St, SnapId, D>>,
        restore_from: Option<SnapshotRefCore<SnapId, D>>,
    },
    AlreadyLive,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum WakeRefusal {
    Stopping,
    Destroyed,
    RollForwardFirst,
    GenerationExhausted,
}

pub fn wake<S, St, SnapId, D>(
    sandbox: &S,
    current: Option<&SandboxRecordCore<S, S::Conversation, St, SnapId, D>>,
    provider: ProviderKind,
    spec_digest: D,
    at: Decide<St>,
) -> Result<WakeCore<S, S::Conversation, St, SnapId, D>, WakeRefusal>
where
    S: SandboxIdentity + Clone,
    St: Copy + PartialEq,
    SnapId: Clone,
    D: Clone,
{
    let waking = SandboxState::Waking {
        asked_at_ms: at.now_ms,
        attempt: 1,
    };
    let Some(record) = current else {
        return Ok(WakeCore::Ask {
            next: Box::new(SandboxRecordCore {
                sandbox: sandbox.clone(),
                conversation: sandbox.conversation_id(),
                store: at.store,
                generation: Generation::FIRST,
                state: waking,
                snapshot: None,
                provider,
                spec_digest,
                last_active_ms: at.now_ms,
            }),
            restore_from: None,
        });
    };
    if record.store != at.store {
        return Err(WakeRefusal::RollForwardFirst);
    }
    match record.state {
        SandboxState::Waking { .. } | SandboxState::Awake { .. } => Ok(WakeCore::AlreadyLive),
        SandboxState::Stopping { .. } => Err(WakeRefusal::Stopping),
        SandboxState::Destroying => Err(WakeRefusal::Destroyed),
        SandboxState::Asleep => Ok(WakeCore::Ask {
            next: Box::new(SandboxRecordCore {
                generation: record
                    .generation
                    .next()
                    .map_err(|_| WakeRefusal::GenerationExhausted)?,
                state: waking,
                provider,
                spec_digest,
                last_active_ms: at.now_ms,
                ..record.clone()
            }),
            restore_from: record.snapshot.clone(),
        }),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum HelloRefusal {
    ForeignIncarnation,
    ForeignGeneration,
    Superseded,
    Destroyed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HelloCore<S = SandboxId, C = String, St = [u8; 16], SnapId = String, D = [u8; 32]> {
    Accept {
        next: Box<SandboxRecordCore<S, C, St, SnapId, D>>,
    },
    Refuse(HelloRefusal),
}

pub fn hello<S, C, St, SnapId, D>(
    current: Option<&SandboxRecordCore<S, C, St, SnapId, D>>,
    key: &InstanceKeyCore<S, St>,
    instance: InstanceNonce,
    at: Decide<St>,
) -> HelloCore<S, C, St, SnapId, D>
where
    S: Clone + PartialEq,
    C: Clone,
    St: Copy + PartialEq,
    SnapId: Clone,
    D: Clone,
{
    if key.store != at.store {
        return HelloCore::Refuse(HelloRefusal::ForeignIncarnation);
    }
    let Some(record) = current else {
        return HelloCore::Refuse(HelloRefusal::Destroyed);
    };
    if record.sandbox != key.sandbox {
        return HelloCore::Refuse(HelloRefusal::Superseded);
    }
    if record.store != at.store {
        return HelloCore::Refuse(HelloRefusal::Superseded);
    }
    if record.state == SandboxState::Destroying {
        return HelloCore::Refuse(HelloRefusal::Destroyed);
    }
    if key.generation > record.generation {
        return HelloCore::Refuse(HelloRefusal::ForeignGeneration);
    }
    if key.generation < record.generation {
        return HelloCore::Refuse(HelloRefusal::Superseded);
    }
    match record.state {
        SandboxState::Waking { .. } => HelloCore::Accept {
            next: Box::new(SandboxRecordCore {
                state: SandboxState::Awake {
                    instance,
                    since_ms: at.now_ms,
                },
                last_active_ms: at.now_ms,
                ..record.clone()
            }),
        },
        SandboxState::Awake {
            instance: bound, ..
        } if bound == instance => HelloCore::Accept {
            next: Box::new(SandboxRecordCore {
                last_active_ms: at.now_ms,
                ..record.clone()
            }),
        },
        SandboxState::Awake { .. }
        | SandboxState::Asleep
        | SandboxState::Stopping { .. }
        | SandboxState::Destroying => HelloCore::Refuse(HelloRefusal::Superseded),
    }
}

pub fn wake_timeout<S, C, St, SnapId, D>(
    record: &SandboxRecordCore<S, C, St, SnapId, D>,
    budget: Duration,
    at: Decide<St>,
) -> Option<SandboxRecordCore<S, C, St, SnapId, D>>
where
    S: Clone,
    C: Clone,
    St: Copy + PartialEq,
    SnapId: Clone,
    D: Clone,
{
    match record.state {
        SandboxState::Waking { asked_at_ms, .. }
            if record.store == at.store
                && at.now_ms.saturating_sub(asked_at_ms) >= millis(budget) =>
        {
            Some(SandboxRecordCore {
                state: SandboxState::Asleep,
                ..record.clone()
            })
        }
        _ => None,
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoppingCore<S = SandboxId, C = String, St = [u8; 16], SnapId = String, D = [u8; 32]> {
    pub next: SandboxRecordCore<S, C, St, SnapId, D>,
    pub replaced: Option<SnapshotRefCore<SnapId, D>>,
}

pub fn commit_snapshot<S, C, St, SnapId, D>(
    asked: &SandboxRecordCore<S, C, St, SnapId, D>,
    snapshot: SnapshotRefCore<SnapId, D>,
    at: Decide<St>,
) -> Option<StoppingCore<S, C, St, SnapId, D>>
where
    S: Clone,
    C: Clone,
    St: Copy + PartialEq,
    SnapId: Clone,
    D: Clone,
{
    let serving = matches!(asked.state, SandboxState::Awake { .. })
        && asked.store == at.store
        && snapshot.generation == asked.generation;
    serving.then(|| StoppingCore {
        replaced: asked.snapshot.clone(),
        next: SandboxRecordCore {
            state: SandboxState::Stopping {
                asked_at_ms: at.now_ms,
            },
            snapshot: Some(snapshot),
            ..asked.clone()
        },
    })
}

pub fn give_up<S, C, St, SnapId, D>(
    lost: &SandboxRecordCore<S, C, St, SnapId, D>,
    at: Decide<St>,
) -> Option<SandboxRecordCore<S, C, St, SnapId, D>>
where
    S: Clone,
    C: Clone,
    St: Copy + PartialEq,
    SnapId: Clone,
    D: Clone,
{
    let serving = matches!(lost.state, SandboxState::Awake { .. }) && lost.store == at.store;
    serving.then(|| SandboxRecordCore {
        state: SandboxState::Stopping {
            asked_at_ms: at.now_ms,
        },
        ..lost.clone()
    })
}

pub fn settle<S, C, St, SnapId, D>(
    record: &SandboxRecordCore<S, C, St, SnapId, D>,
    state: InstanceState,
) -> Option<SandboxRecordCore<S, C, St, SnapId, D>>
where
    S: Clone,
    C: Clone,
    St: Copy,
    SnapId: Clone,
    D: Clone,
{
    let disk_gone = state == InstanceState::Gone;
    let serving_lost = matches!(record.state, SandboxState::Awake { .. }) && disk_gone;
    let stopping = matches!(record.state, SandboxState::Stopping { .. }) && state.at_rest();
    (stopping || serving_lost).then(|| SandboxRecordCore {
        state: SandboxState::Asleep,
        ..record.clone()
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResetCore<S = SandboxId, C = String, St = [u8; 16], SnapId = String, D = [u8; 32]> {
    pub next: SandboxRecordCore<S, C, St, SnapId, D>,
    pub discarded: Option<SnapshotRefCore<SnapId, D>>,
    pub retire: InstanceKeyCore<S, St>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum ResetRefusal {
    Stopping,
    Destroyed,
    RollForwardFirst,
}

pub fn reset<S, C, St, SnapId, D>(
    record: &SandboxRecordCore<S, C, St, SnapId, D>,
    at: Decide<St>,
) -> Result<ResetCore<S, C, St, SnapId, D>, ResetRefusal>
where
    S: Clone,
    C: Clone,
    St: Copy + PartialEq,
    SnapId: Clone,
    D: Clone,
{
    if record.store != at.store {
        return Err(ResetRefusal::RollForwardFirst);
    }
    match record.state {
        SandboxState::Stopping { .. } => Err(ResetRefusal::Stopping),
        SandboxState::Destroying => Err(ResetRefusal::Destroyed),
        SandboxState::Asleep | SandboxState::Waking { .. } | SandboxState::Awake { .. } => {
            Ok(ResetCore {
                retire: record.instance_key(),
                discarded: record.snapshot.clone(),
                next: SandboxRecordCore {
                    state: SandboxState::Asleep,
                    snapshot: None,
                    last_active_ms: at.now_ms,
                    ..record.clone()
                },
            })
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DestroyCore<S = SandboxId, C = String, St = [u8; 16], SnapId = String, D = [u8; 32]> {
    pub next: Option<SandboxRecordCore<S, C, St, SnapId, D>>,
    pub discarded: Option<SnapshotRefCore<SnapId, D>>,
}

pub fn destroy<S, St, SnapId, D>(
    sandbox: &S,
    current: Option<&SandboxRecordCore<S, S::Conversation, St, SnapId, D>>,
    provider: ProviderKind,
    at: Decide<St>,
) -> DestroyCore<S, S::Conversation, St, SnapId, D>
where
    S: SandboxIdentity + Clone,
    St: Copy,
    SnapId: Clone,
    D: Clone + Default,
{
    let Some(record) = current else {
        return DestroyCore {
            discarded: None,
            next: Some(SandboxRecordCore {
                sandbox: sandbox.clone(),
                conversation: sandbox.conversation_id(),
                store: at.store,
                generation: Generation::FIRST,
                state: SandboxState::Destroying,
                snapshot: None,
                provider,
                spec_digest: D::default(),
                last_active_ms: at.now_ms,
            }),
        };
    };
    DestroyCore {
        discarded: record.snapshot.clone(),
        next: (record.state != SandboxState::Destroying || record.snapshot.is_some()).then(|| {
            SandboxRecordCore {
                state: SandboxState::Destroying,
                snapshot: None,
                ..record.clone()
            }
        }),
    }
}

pub fn runner_lost<S, C, St, SnapId, D>(
    record: &SandboxRecordCore<S, C, St, SnapId, D>,
    absent: Duration,
    budget: Duration,
    at: Decide<St>,
) -> bool
where
    St: PartialEq,
{
    matches!(record.state, SandboxState::Awake { .. })
        && record.store == at.store
        && absent >= budget
        && at.now_ms.saturating_sub(record.last_active_ms) >= millis(budget)
}

pub fn roll_forward<S, C, St, SnapId, D>(
    record: &SandboxRecordCore<S, C, St, SnapId, D>,
    at: Decide<St>,
) -> Option<SandboxRecordCore<S, C, St, SnapId, D>>
where
    S: Clone,
    C: Clone,
    St: Copy + PartialEq,
    SnapId: Clone,
    D: Clone,
{
    (record.store != at.store && record.state != SandboxState::Destroying).then(|| {
        SandboxRecordCore {
            store: at.store,
            state: SandboxState::Asleep,
            ..record.clone()
        }
    })
}

pub fn serving_key<S, C, St, SnapId, D>(
    record: &SandboxRecordCore<S, C, St, SnapId, D>,
) -> Option<InstanceKeyCore<S, St>>
where
    S: Clone,
    St: Copy,
{
    matches!(
        record.state,
        SandboxState::Waking { .. } | SandboxState::Awake { .. } | SandboxState::Stopping { .. }
    )
    .then(|| record.instance_key())
}

pub fn is_orphan<S: PartialEq, St: PartialEq>(
    serving: Option<&InstanceKeyCore<S, St>>,
    key: &InstanceKeyCore<S, St>,
    state: InstanceState,
) -> bool {
    Some(key) != serving && state != InstanceState::Gone
}

pub fn orphans<'a, S, C, St, SnapId, D, P>(
    record: Option<&SandboxRecordCore<S, C, St, SnapId, D>>,
    listed: &'a [ListedCore<S, St, P>],
) -> Vec<&'a ListedCore<S, St, P>>
where
    S: Clone + PartialEq,
    St: Copy + PartialEq,
{
    let serving = record.and_then(serving_key);
    listed
        .iter()
        .filter(|instance| is_orphan(serving.as_ref(), &instance.key, instance.state))
        .collect()
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_sandbox(n: u8) -> SandboxId {
        SandboxId::for_conversation(&format!("0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4{n:02x}")).unwrap()
    }

    #[test]
    fn hello_refuses_mismatched_sandbox_id() {
        let sbx_a = test_sandbox(1);
        let sbx_b = test_sandbox(2);
        let store = [1u8; 16];
        let at = Decide { store, now_ms: 100 };
        let WakeCore::Ask { next: waking, .. } = wake(
            &sbx_a,
            None::<&SandboxRecordCore>,
            ProviderKind::Memory,
            [0; 32],
            at,
        )
        .unwrap() else {
            panic!("expected Ask");
        };
        let foreign_key = InstanceKeyCore {
            sandbox: sbx_b,
            store,
            generation: waking.generation,
        };
        assert_eq!(
            hello(Some(&waking), &foreign_key, InstanceNonce([7; 16]), at),
            HelloCore::Refuse(HelloRefusal::Superseded),
        );
    }
}
