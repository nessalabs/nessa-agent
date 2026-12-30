use super::LiveLease;
use nessa_agent_domain::agent_execution::leases::{Lease, LeaseCleanup, LeasePhase};
use nessa_agent_engine::agent_execution::sessions::{
    LeaseCommit, LeaseRecordError, SessionManager,
};
use nessa_agent_ports::agent_execution::sessions::{CurrentLease, LeaseRecord};

impl LiveLease {
    pub(super) async fn cleaned(&self, manager: &SessionManager, cleanup: LeaseCleanup) {
        let lease = self.lease.clone();
        let _ = self
            .record(manager, move |held| match held.map(Lease::phase) {
                Some(LeasePhase::Ending { .. }) => vec![LeaseRecord::Ended { lease, cleanup }],
                Some(LeasePhase::Interrupted {
                    late_cleanup: None, ..
                }) => vec![LeaseRecord::CleanupReported { lease, cleanup }],
                _ => Vec::new(),
            })
            .await;
    }

    pub(super) async fn interrupt(&self, manager: &SessionManager) {
        let lease = self.lease.clone();
        let _ = self
            .record(manager, move |held| match held.map(Lease::phase) {
                Some(LeasePhase::Ending { .. }) => vec![LeaseRecord::Interrupted { lease }],
                _ => Vec::new(),
            })
            .await;
    }

    pub(super) async fn record_drops(&self, manager: &SessionManager) {
        let drops = self.fence.take_drops();
        if !drops.is_empty() {
            let _ = self.record(manager, move |_| drops).await;
        }
    }

    pub(super) async fn record(
        &self,
        manager: &SessionManager,
        decide: impl FnOnce(Option<&Lease>) -> Vec<LeaseRecord>,
    ) -> Result<(), LeaseRecordError> {
        let lease = &self.lease;
        let commit = manager
            .record_lease(|current| {
                let held = current
                    .and_then(CurrentLease::held)
                    .filter(|held| held.id() == lease);
                (decide(held), ())
            })
            .await;
        let failure = match commit {
            Ok(LeaseCommit { saved: Ok(()), .. }) => return Ok(()),
            Ok(LeaseCommit {
                saved: Err(error), ..
            })
            | Err(error) => error,
        };
        tracing::error!(lease = lease.as_str(), %failure, "a lease record was not saved");
        Err(failure)
    }
}
