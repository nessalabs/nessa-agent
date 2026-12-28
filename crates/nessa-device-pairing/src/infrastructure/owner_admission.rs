use std::sync::Arc;
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore, TryAcquireError};

const OWNER_COMMAND_CAPACITY: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OwnerAdmissionRefusal {
    Closed,
    Full,
}

pub(crate) struct OwnerAdmission {
    leases: Arc<Semaphore>,
    drained: Arc<Notify>,
}

pub(crate) struct OwnerLease {
    permit: Option<OwnedSemaphorePermit>,
    drained: Arc<Notify>,
}

impl OwnerAdmission {
    pub(crate) fn new() -> Self {
        Self {
            leases: Arc::new(Semaphore::new(OWNER_COMMAND_CAPACITY)),
            drained: Arc::new(Notify::new()),
        }
    }

    pub(crate) fn admit(&self) -> Result<OwnerLease, OwnerAdmissionRefusal> {
        let permit = self
            .leases
            .clone()
            .try_acquire_owned()
            .map_err(|error| match error {
                TryAcquireError::Closed => OwnerAdmissionRefusal::Closed,
                TryAcquireError::NoPermits => OwnerAdmissionRefusal::Full,
            })?;
        Ok(OwnerLease {
            permit: Some(permit),
            drained: self.drained.clone(),
        })
    }

    pub(crate) fn close(&self) {
        self.leases.close();
    }

    pub(crate) async fn drained(&self) {
        loop {
            let notified = self.drained.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.leases.available_permits() == OWNER_COMMAND_CAPACITY {
                return;
            }
            notified.await;
        }
    }
}

impl Drop for OwnerLease {
    fn drop(&mut self) {
        drop(self.permit.take());
        self.drained.notify_waiters();
    }
}

#[cfg(test)]
#[path = "../../tests/owner_admission.rs"]
mod tests;
