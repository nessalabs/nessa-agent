use crate::{
    agent_warm_up::{
        application::{
            AgentWarmUp, WarmUpAudit, WarmUpLaunchOwnership, WarmUpRecords, WarmUpSessionPorts,
        },
        domain::{RuntimeFingerprint, RuntimeFingerprintError},
    },
    conversation::application::{ConversationAgent, ConversationError, RuntimeReadiness},
};
use nessa_auth::application::ports::Clock;
use nessa_sdk::providers::AgentProvider;
use nessa_sdk::session_storage::InMemoryStorage;
use std::{
    future::Future,
    pin::Pin,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
};
use tokio::sync::watch;

#[derive(Clone)]
pub(super) struct PreparedRuntime(pub(super) AgentWarmUp);

impl RuntimeReadiness for PreparedRuntime {
    fn wait(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(self.0.wait_until_settled())
    }
}

#[derive(Clone)]
pub(super) struct CurrentKeyedWarmUp {
    inner: Arc<CurrentKeyedWarmUpInner>,
}

struct CurrentKeyedWarmUpInner {
    state: Mutex<Option<ActiveWarmUp>>,
    changed: watch::Sender<u64>,
    next_id: AtomicU64,
    records: Arc<dyn WarmUpRecords>,
    audit: Arc<dyn WarmUpAudit>,
    clock: Arc<dyn Clock>,
    tasks: nessa_deployment::infrastructure::TermTasks,
}

struct ActiveWarmUp {
    id: u64,
    runtime: RuntimeFingerprint,
    warm_up: AgentWarmUp,
}

pub(super) enum CurrentWarmUpAdmission {
    Prepared(PreparedRuntime),
    Reobserve(CurrentWarmUpWait),
}

pub(super) struct CurrentWarmUpWait {
    changed: watch::Receiver<u64>,
}

impl CurrentWarmUpWait {
    pub(super) async fn released(mut self) {
        let _ = self.changed.changed().await;
    }
}

impl CurrentKeyedWarmUp {
    pub(super) fn may_hold_resources(&self) -> bool {
        self.inner
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
            .is_some_and(|active| active.warm_up.may_hold_resources())
    }

    pub(super) fn new(
        records: Arc<dyn WarmUpRecords>,
        audit: Arc<dyn WarmUpAudit>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            inner: Arc::new(CurrentKeyedWarmUpInner {
                state: Mutex::new(None),
                changed: watch::channel(0).0,
                next_id: AtomicU64::new(1),
                records,
                audit,
                clock,
                tasks: nessa_deployment::infrastructure::TermTasks::new(),
            }),
        }
    }

    pub(super) fn admit(
        &self,
        agent: &ConversationAgent,
    ) -> Result<CurrentWarmUpAdmission, ConversationError> {
        let runtime = runtime_fingerprint_for(agent.provider.as_ref())
            .map_err(|_| ConversationError::Unavailable)?;
        let (warm_up, id, created) = {
            let mut state = self.inner.state.lock().unwrap();
            if let Some(active) = state.as_ref() {
                if active.runtime == runtime {
                    (active.warm_up.clone(), active.id, false)
                } else {
                    return Ok(CurrentWarmUpAdmission::Reobserve(CurrentWarmUpWait {
                        changed: self.inner.changed.subscribe(),
                    }));
                }
            } else {
                let id = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
                let warm_up = AgentWarmUp::new(
                    agent.provider.clone(),
                    agent.execution_audit.clone(),
                    WarmUpSessionPorts {
                        storage: Arc::new(InMemoryStorage::new()),
                        message_commit_clock: Arc::new(
                            nessa_sdk::session_storage::RuntimeMessageCommitClock::new(),
                        ),
                    },
                    self.inner.records.clone(),
                    self.inner.audit.clone(),
                    self.inner.clock.clone(),
                    runtime.clone(),
                );
                *state = Some(ActiveWarmUp {
                    id,
                    runtime,
                    warm_up: warm_up.clone(),
                });
                (warm_up, id, true)
            }
        };
        if created {
            warm_up.start();
            let owner = self.clone();
            let observing = warm_up.clone();
            self.inner.tasks.spawn_future(async move {
                let terminal = observing.wait_for_terminal().await;
                if terminal.launch_ownership() == WarmUpLaunchOwnership::Released {
                    owner.release(id);
                }
            });
        }
        Ok(CurrentWarmUpAdmission::Prepared(PreparedRuntime(warm_up)))
    }

    fn release(&self, id: u64) {
        let released = {
            let mut state = self.inner.state.lock().unwrap();
            if state.as_ref().is_some_and(|active| active.id == id) {
                *state = None;
                true
            } else {
                false
            }
        };
        if released {
            self.inner.changed.send_modify(|revision| *revision += 1);
        }
    }
}

pub(super) fn runtime_fingerprint_for(
    provider: &dyn AgentProvider,
) -> Result<RuntimeFingerprint, RuntimeFingerprintError> {
    let identity = provider.identity();
    let launch = provider.launch_fingerprint();
    let configuration = if launch.is_empty() {
        identity.context().to_owned()
    } else {
        format!("{}\n{launch}", identity.context())
    };
    RuntimeFingerprint::new(identity.name(), identity.model_id(), &configuration)
}

#[cfg(test)]
#[path = "../../tests/conversation/prepared_runtime.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/composition/current_warm_up.rs"]
mod coordinator_tests;
