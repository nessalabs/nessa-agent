use super::receivers::{PairingReceivers, ReceiverDispatch, ReceiverError, ReceiverRequest};
use super::recurrence::{receiver_error_recurs, store_error_recurs};
use nessa_auth_pairing::{
    application::pairing::resolve_terminal_stage, application::pairing::PairingStore,
    application::pairing::PairingStoreError, application::pairing::ReceiverOutcome,
    application::pairing::StageOwnership, application::pairing::StageReceiptLookup,
    application::pairing::StageResolution, domain::pairing::InvitationId,
    domain::pairing::PairingError, domain::pairing::PairingRecord,
};
use nessa_auth_ports::{application::ports::Clock, application::ports::PortFuture};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupError {
    Enrollment(PairingStoreError),
    Receiver(ReceiverError),
}

impl CleanupError {
    pub fn recurs(&self) -> bool {
        match self {
            Self::Enrollment(error) => store_error_recurs(*error),
            Self::Receiver(error) => receiver_error_recurs(*error),
        }
    }
}

pub struct SettleCleanup<'a> {
    pub enrollments: &'a Arc<dyn PairingStore>,
    pub receivers: &'a dyn PairingReceivers,
    pub clock: &'a dyn Clock,
}
impl SettleCleanup<'_> {
    pub async fn execute(&self, id: InvitationId) -> Result<PairingRecord, CleanupError> {
        let record = self
            .enrollments
            .read_pairing(id)
            .map_err(CleanupError::Enrollment)?;
        if !record.cleanup_pending() {
            return Ok(record);
        }
        let stage = self
            .enrollments
            .clone()
            .acquire_stage(id)
            .map_err(CleanupError::Enrollment)?;
        self.with_stage(stage).await
    }

    pub async fn with_stage(&self, stage: StageOwnership) -> Result<PairingRecord, CleanupError> {
        let current = stage.current().map_err(CleanupError::Enrollment)?;
        if !current.cleanup_pending() {
            return Ok(current);
        }
        let id = current.id();
        let request = ReceiverRequest::for_stage(&current).ok_or(CleanupError::Enrollment(
            PairingStoreError::Domain(PairingError::Conflict),
        ))?;
        let (_stage, receiver, epoch) = match current.receiver_binding() {
            Some((receiver, epoch)) => (stage, receiver.clone(), epoch),
            None => {
                let receipts = Receipts {
                    receivers: self.receivers,
                    request: &request,
                    failed: Mutex::new(None),
                };
                let resolved = resolve_terminal_stage(stage, &receipts).await;
                if let Some(error) = receipts.failed.lock().ok().and_then(|failed| *failed) {
                    return Err(CleanupError::Receiver(error));
                }
                match resolved.map_err(CleanupError::Enrollment)? {
                    StageResolution::NoReceiver(proof) => {
                        return self
                            .enrollments
                            .finish_no_receiver(&proof, self.clock)
                            .map_err(CleanupError::Enrollment);
                    }
                    StageResolution::Receiver { ownership, outcome } => {
                        self.enrollments
                            .remember_receiver(id, &outcome, self.clock)
                            .map_err(CleanupError::Enrollment)?;
                        (ownership, outcome.receiver().clone(), outcome.epoch())
                    }
                }
            }
        };
        let dispatch = ReceiverDispatch::for_fence(&_stage).map_err(CleanupError::Enrollment)?;
        let fence = self
            .receivers
            .fence(&dispatch, &receiver, epoch)
            .map_err(CleanupError::Receiver)?;
        self.enrollments
            .finish_cleanup(id, &fence, self.clock)
            .map_err(CleanupError::Enrollment)
    }
}

struct Receipts<'a> {
    receivers: &'a dyn PairingReceivers,
    request: &'a ReceiverRequest,
    failed: Mutex<Option<ReceiverError>>,
}
impl StageReceiptLookup for Receipts<'_> {
    fn lookup<'a>(
        &'a self,
        stage: StageOwnership,
    ) -> PortFuture<'a, (StageOwnership, Option<ReceiverOutcome>), PairingStoreError> {
        Box::pin(async move {
            let receipt = self.receivers.paired(self.request).map_err(|error| {
                if let Ok(mut failed) = self.failed.lock() {
                    *failed = Some(error);
                }
                PairingStoreError::Unavailable
            })?;
            Ok((stage, receipt))
        })
    }
}
