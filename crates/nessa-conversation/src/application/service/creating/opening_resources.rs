//! The opening transaction retains its actual environment cleanup capability.
//! Completion describes SDK preparation separately from the acquired lease.
//! Root/child adapters keep this owner, never the successful Slot or Agent.
use super::super::{ActionContext, Agent, LiveLease};
use crate::application::{StopCause, StopFault};
use futures_util::FutureExt;
use nessa_agent_domain::agent_execution::leases::LeaseId;
use std::panic::AssertUnwindSafe;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, OnceLock,
};
use std::time::Duration;
use tokio::sync::Mutex;

struct Acquired {
    lease: Arc<LiveLease>,
    prepared: Option<(Agent, ActionContext)>,
}

#[derive(Default)]
pub(in crate::application::service) struct OpeningResources {
    pub(in crate::application::service) completion: OnceLock<bool>,
    sdk_started: AtomicBool,
    acquired: Mutex<Option<Acquired>>,
}
impl OpeningResources {
    pub(in crate::application::service) fn start_sdk_attachment(&self) {
        self.sdk_started.store(true, Ordering::Release);
    }
    // This exact completed opening can establish SDK non-acquisition only for
    // its own current lease. An earlier absence cannot release a later grant.
    pub(in crate::application::service) fn sdk_never_started_for(
        &self,
        current: Option<&LeaseId>,
    ) -> bool {
        self.completion.get() == Some(&false)
            && !self.sdk_started.load(Ordering::Acquire)
            && current.is_none_or(|id| {
                self.acquired
                    .try_lock()
                    .is_ok_and(|held| held.as_ref().is_some_and(|held| held.lease.id() == id))
            })
    }

    pub(in crate::application::service) fn acquired(&self, lease: Arc<LiveLease>) {
        let mut retained = self.acquired.try_lock().expect("opening owns preparation");
        assert!(retained.is_none());
        *retained = Some(Acquired {
            lease,
            prepared: None,
        });
    }

    pub(in crate::application::service) fn prepared(&self, agent: Agent, actor: ActionContext) {
        let mut retained = self.acquired.try_lock().expect("opening owns issuance");
        retained
            .as_mut()
            .expect("acquired before preparation")
            .prepared = Some((agent, actor));
    }

    pub(in crate::application::service) fn has_prepared(&self) -> bool {
        self.acquired
            .try_lock()
            .is_ok_and(|held| held.as_ref().is_some_and(|held| held.prepared.is_some()))
    }

    pub(in crate::application::service) fn can_retire(&self) -> bool {
        self.completion.get() == Some(&false)
            && self.acquired.try_lock().is_ok_and(|held| {
                held.as_ref()
                    .is_none_or(|held| held.prepared.is_none() && held.lease.release_answered())
            })
    }

    pub(in crate::application::service) fn transferred(&self) {
        self.acquired
            .try_lock()
            .expect("opening owns transfer")
            .take();
    }

    pub(in crate::application::service) async fn complete(&self, holds: bool, deadline: Duration) {
        if !holds {
            if let Err(error) = self.release(deadline).await {
                tracing::error!(%error, "a failed opening's cleanup remains pending");
            }
        }
        let _ = self.completion.set(holds);
    }

    async fn release(&self, deadline: Duration) -> Result<(), StopFault> {
        let mut retained = self.acquired.lock().await;
        let Some(held) = retained.as_mut() else {
            return Ok(());
        };
        if let Some((agent, actor)) = &held.prepared {
            AssertUnwindSafe(held.lease.close_opening(agent, actor.clone(), deadline))
                .catch_unwind()
                .await
                .map_err(|payload| {
                    std::mem::forget(payload);
                    StopFault::from(StopCause::Unreleased)
                })??;
            held.prepared = None;
        } else if !held.lease.release_answered() && !held.lease.release_preparation(deadline).await
        {
            return Err(StopCause::Unreleased.into());
        }
        Ok(())
    }

    pub(in crate::application::service) async fn stop(
        &self,
        deadline: Duration,
    ) -> Result<(), StopFault> {
        if self.completion.get() != Some(&false) {
            return Err(StopCause::Unreleased.into());
        }
        self.release(deadline).await
    }

    pub(in crate::application::service) async fn released(&self, deadline: Duration) -> bool {
        self.stop(deadline).await.is_ok()
    }
}

#[cfg(test)]
#[path = "../../../../tests/conversation/owned_preparation.rs"]
mod tests;
