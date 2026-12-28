use super::cleanup::{CleanupError, SettleCleanup};
use super::owner::{OwnerError, PairingOwner};
use super::receivers::{ReceiverDispatch, ReceiverError, ReceiverRequest};
use super::recurrence::{access_refusal_kind, phase_kind, receiver_error_kind, store_error_kind};
use nessa_auth_pairing::{
    application::pairing::OwnerDecision, application::pairing::PairingStoreError,
    application::pairing::StageOwnership, domain::pairing::AttemptId, domain::pairing::DeviceKey,
    domain::pairing::InvitationId, domain::pairing::PairingError, domain::pairing::PairingPhase,
    domain::pairing::PairingRecord,
};
use nessa_auth_ports::{application::session::AuthenticatedSession, domain::CredentialId};
use nessa_routing_core::pairing::{
    activation_failure_retryable, plan_activation, ActivationFailureKind, ActivationPlan,
};

pub struct FreshStage {
    pub credential: CredentialId,
    pub request: AttemptId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationError {
    Owner(OwnerError),
    Receiver(ReceiverError),
    ReceiverNotCurrent,
    Cleanup(CleanupError),
}

impl ActivationError {
    pub fn retryable(&self) -> bool {
        let kind = match self {
            Self::Owner(OwnerError::Authorization(error)) => {
                ActivationFailureKind::Access(access_refusal_kind(*error))
            }
            Self::Owner(OwnerError::Enrollment(error)) => {
                ActivationFailureKind::Store(store_error_kind(*error))
            }
            Self::Owner(OwnerError::Domain(_)) => ActivationFailureKind::Domain,
            Self::Owner(OwnerError::Entropy) => ActivationFailureKind::Entropy,
            Self::Receiver(error) => ActivationFailureKind::Receiver(receiver_error_kind(*error)),
            Self::ReceiverNotCurrent => ActivationFailureKind::ReceiverNotCurrent,
            Self::Cleanup(CleanupError::Enrollment(error)) => {
                ActivationFailureKind::CleanupStore(store_error_kind(*error))
            }
            Self::Cleanup(CleanupError::Receiver(error)) => {
                ActivationFailureKind::CleanupReceiver(receiver_error_kind(*error))
            }
        };
        activation_failure_retryable(kind)
    }
}

pub struct Approval {
    pub record: PairingRecord,
    pub stopped: Option<ActivationError>,
}

impl PairingOwner<'_> {
    pub async fn approve(
        &self,
        session: &AuthenticatedSession,
        id: InvitationId,
        key: DeviceKey,
        fresh: FreshStage,
    ) -> Result<Approval, OwnerError> {
        let decided = self
            .decide(session, id, OwnerDecision::Approve(key))
            .await?;
        self.activate_approved(session, decided, Some(fresh)).await
    }

    pub(super) async fn activate_approved(
        &self,
        session: &AuthenticatedSession,
        decided: PairingRecord,
        fresh: Option<FreshStage>,
    ) -> Result<Approval, OwnerError> {
        let id = decided.id();
        let result =
            match plan_activation(phase_kind(decided.phase()), decided.intent().same_person()) {
                ActivationPlan::ReturnReceipt => {
                    return Ok(Approval {
                        record: decided,
                        stopped: None,
                    });
                }
                ActivationPlan::RetrySamePersonLink => self.publish_current(session, id).await,
                ActivationPlan::Activate { .. } => self.activate(session, decided, fresh).await,
            };
        match result {
            Ok(record) => Ok(Approval {
                record,
                stopped: None,
            }),
            Err(stopped) => Ok(Approval {
                record: self
                    .enrollments
                    .read_pairing(id)
                    .map_err(OwnerError::Enrollment)?,
                stopped: Some(stopped),
            }),
        }
    }

    async fn activate(
        &self,
        session: &AuthenticatedSession,
        record: PairingRecord,
        fresh: Option<FreshStage>,
    ) -> Result<PairingRecord, ActivationError> {
        let id = record.id();
        if record.phase() == PairingPhase::Approved {
            let fresh = fresh.ok_or(ActivationError::Owner(OwnerError::Entropy))?;
            let admission = self
                .admit(session, id)
                .await
                .map_err(ActivationError::Owner)?;
            self.enrollments
                .stage_pairing(id, fresh.credential, fresh.request, &admission, self.clock)
                .map_err(store)?;
        }
        let stage = self.enrollments.clone().acquire_stage(id).map_err(store)?;
        match self.pair_and_publish(session, &stage).await {
            Ok(record) => Ok(record),
            Err(stopped) => match stage.current() {
                Ok(now) if now.cleanup_pending() => SettleCleanup {
                    enrollments: self.enrollments,
                    receivers: self.receivers,
                    clock: self.clock,
                }
                .with_stage(stage)
                .await
                .map_err(ActivationError::Cleanup),
                _ => Err(stopped),
            },
        }
    }

    async fn pair_and_publish(
        &self,
        session: &AuthenticatedSession,
        stage: &StageOwnership,
    ) -> Result<PairingRecord, ActivationError> {
        let _publication = self
            .receivers
            .lock_publication()
            .map_err(ActivationError::Receiver)?;
        let mut current = stage.current().map_err(store)?;
        let id = current.id();
        let request = ReceiverRequest::for_stage(&current).ok_or_else(conflict)?;
        if current.receiver_binding().is_none() {
            let dispatch = ReceiverDispatch::for_pair(stage).map_err(store)?;
            let outcome = self
                .receivers
                .pair(&dispatch)
                .map_err(ActivationError::Receiver)?;
            current = self
                .enrollments
                .remember_receiver(id, &outcome, self.clock)
                .map_err(store)?;
        }
        let (receiver, epoch) = current.receiver_binding().ok_or_else(conflict)?;
        let still_paired = self
            .receivers
            .holding(&request, receiver, epoch)
            .map_err(ActivationError::Receiver)?
            .is_some();
        if !still_paired {
            return Err(ActivationError::ReceiverNotCurrent);
        }
        self.publish_current(session, id).await
    }

    async fn publish_current(
        &self,
        session: &AuthenticatedSession,
        id: InvitationId,
    ) -> Result<PairingRecord, ActivationError> {
        let admission = self
            .admit(session, id)
            .await
            .map_err(ActivationError::Owner)?;
        self.enrollments
            .publish_pairing(id, &admission, self.clock)
            .map_err(store)
    }
}

fn store(error: PairingStoreError) -> ActivationError {
    ActivationError::Owner(OwnerError::Enrollment(error))
}
fn conflict() -> ActivationError {
    store(PairingStoreError::Domain(PairingError::Conflict))
}
