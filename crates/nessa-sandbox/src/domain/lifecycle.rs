use std::time::Duration;

use nessa_deployment::StoreIncarnation;

use super::{
    Generation, InstanceKey, InstanceNonce, InstanceState, Listed, ProviderKind, SandboxId,
    SandboxRecord, SandboxState, SnapshotRef,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Decide {
    pub store: StoreIncarnation,
    pub now_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Wake {
    Ask {
        next: Box<SandboxRecord>,
        restore_from: Option<SnapshotRef>,
    },
    AlreadyLive,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WakeRefusal {
    Stopping,
    Destroyed,
    RollForwardFirst,
    GenerationExhausted,
}

pub fn wake(
    sandbox: &SandboxId,
    current: Option<&SandboxRecord>,
    provider: ProviderKind,
    spec_digest: [u8; 32],
    at: Decide,
) -> Result<Wake, WakeRefusal> {
    let waking = SandboxState::Waking {
        asked_at_ms: at.now_ms,
        attempt: 1,
    };
    let Some(record) = current else {
        return Ok(Wake::Ask {
            next: Box::new(SandboxRecord {
                sandbox: sandbox.clone(),
                conversation: sandbox.conversation().to_owned(),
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
        SandboxState::Waking { .. } | SandboxState::Awake { .. } => Ok(Wake::AlreadyLive),
        SandboxState::Stopping { .. } => Err(WakeRefusal::Stopping),
        SandboxState::Destroying => Err(WakeRefusal::Destroyed),
        SandboxState::Asleep => Ok(Wake::Ask {
            next: Box::new(SandboxRecord {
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
pub enum HelloRefusal {
    ForeignIncarnation,
    ForeignGeneration,
    Superseded,
    Destroyed,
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
    if key.store != at.store {
        return Hello::Refuse(HelloRefusal::ForeignIncarnation);
    }
    let Some(record) = current else {
        return Hello::Refuse(HelloRefusal::Destroyed);
    };
    if record.store != at.store {
        return Hello::Refuse(HelloRefusal::Superseded);
    }
    if record.state == SandboxState::Destroying {
        return Hello::Refuse(HelloRefusal::Destroyed);
    }
    if key.generation > record.generation {
        return Hello::Refuse(HelloRefusal::ForeignGeneration);
    }
    if key.generation < record.generation {
        return Hello::Refuse(HelloRefusal::Superseded);
    }
    match record.state {
        SandboxState::Waking { .. } => Hello::Accept {
            next: Box::new(SandboxRecord {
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
        } if bound == instance => Hello::Accept {
            next: Box::new(SandboxRecord {
                last_active_ms: at.now_ms,
                ..record.clone()
            }),
        },
        SandboxState::Awake { .. }
        | SandboxState::Asleep
        | SandboxState::Stopping { .. }
        | SandboxState::Destroying => Hello::Refuse(HelloRefusal::Superseded),
    }
}

pub fn wake_timeout(record: &SandboxRecord, budget: Duration, at: Decide) -> Option<SandboxRecord> {
    match record.state {
        SandboxState::Waking { asked_at_ms, .. }
            if record.store == at.store
                && at.now_ms.saturating_sub(asked_at_ms) >= millis(budget) =>
        {
            Some(SandboxRecord {
                state: SandboxState::Asleep,
                ..record.clone()
            })
        }
        _ => None,
    }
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
    let serving = matches!(asked.state, SandboxState::Awake { .. })
        && asked.store == at.store
        && snapshot.generation == asked.generation;
    serving.then(|| Stopping {
        replaced: asked.snapshot.clone(),
        next: SandboxRecord {
            state: SandboxState::Stopping {
                asked_at_ms: at.now_ms,
            },
            snapshot: Some(snapshot),
            ..asked.clone()
        },
    })
}

pub fn give_up(lost: &SandboxRecord, at: Decide) -> Option<SandboxRecord> {
    let serving = matches!(lost.state, SandboxState::Awake { .. }) && lost.store == at.store;
    serving.then(|| SandboxRecord {
        state: SandboxState::Stopping {
            asked_at_ms: at.now_ms,
        },
        ..lost.clone()
    })
}

pub fn settle(record: &SandboxRecord, state: InstanceState) -> Option<SandboxRecord> {
    let disk_gone = state == InstanceState::Gone;
    let serving_lost = matches!(record.state, SandboxState::Awake { .. }) && disk_gone;
    let stopping = matches!(record.state, SandboxState::Stopping { .. }) && state.at_rest();
    (stopping || serving_lost).then(|| SandboxRecord {
        state: SandboxState::Asleep,
        ..record.clone()
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reset {
    pub next: SandboxRecord,
    pub discarded: Option<SnapshotRef>,
    pub retire: InstanceKey,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResetRefusal {
    Stopping,
    Destroyed,
    RollForwardFirst,
}

pub fn reset(record: &SandboxRecord, at: Decide) -> Result<Reset, ResetRefusal> {
    if record.store != at.store {
        return Err(ResetRefusal::RollForwardFirst);
    }
    match record.state {
        SandboxState::Stopping { .. } => Err(ResetRefusal::Stopping),
        SandboxState::Destroying => Err(ResetRefusal::Destroyed),
        SandboxState::Asleep | SandboxState::Waking { .. } | SandboxState::Awake { .. } => {
            Ok(Reset {
                retire: record.instance_key(),
                discarded: record.snapshot.clone(),
                next: SandboxRecord {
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
    let Some(record) = current else {
        return Destroy {
            discarded: None,
            next: Some(SandboxRecord {
                sandbox: sandbox.clone(),
                conversation: sandbox.conversation().to_owned(),
                store: at.store,
                generation: Generation::FIRST,
                state: SandboxState::Destroying,
                snapshot: None,
                provider,
                spec_digest: [0; 32],
                last_active_ms: at.now_ms,
            }),
        };
    };
    Destroy {
        discarded: record.snapshot.clone(),
        next: (record.state != SandboxState::Destroying || record.snapshot.is_some()).then(|| {
            SandboxRecord {
                state: SandboxState::Destroying,
                snapshot: None,
                ..record.clone()
            }
        }),
    }
}

pub fn runner_lost(record: &SandboxRecord, absent: Duration, budget: Duration, at: Decide) -> bool {
    matches!(record.state, SandboxState::Awake { .. })
        && record.store == at.store
        && absent >= budget
        && at.now_ms.saturating_sub(record.last_active_ms) >= millis(budget)
}

pub fn roll_forward(record: &SandboxRecord, at: Decide) -> Option<SandboxRecord> {
    (record.store != at.store && record.state != SandboxState::Destroying).then(|| SandboxRecord {
        store: at.store,
        state: SandboxState::Asleep,
        ..record.clone()
    })
}

pub fn serving_key(record: &SandboxRecord) -> Option<InstanceKey> {
    matches!(
        record.state,
        SandboxState::Waking { .. } | SandboxState::Awake { .. } | SandboxState::Stopping { .. }
    )
    .then(|| record.instance_key())
}

pub fn orphans<'a>(record: Option<&SandboxRecord>, listed: &'a [Listed]) -> Vec<&'a Listed> {
    let serving = record.and_then(serving_key);
    listed
        .iter()
        .filter(|instance| Some(&instance.key) != serving.as_ref())
        .filter(|instance| instance.state != InstanceState::Gone)
        .collect()
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}
