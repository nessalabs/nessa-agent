//! Owner approval carried through to an issued device credential.
//!
//! ```text
//! decide(Approve) --> Approved --stage_pairing (fresh admission)--> Staging
//!   --acquire_stage--> StageOwnership, held until the end
//!   --receivers.pair (same stage correlation on every retry)--> remember_receiver
//!   --receivers.current: still the paired receiver, active--> publish_pairing (fresh admission)
//!   --> Active
//! ```
//! Arrows are calls, in order (design rows P19–P25, O5, O6). Auth decides every
//! transition; the receiver authority owns the receiver. A step that does not
//! complete leaves the record where it stands, and approving again continues
//! from there with the same stage, never a second receiver or credential.
use super::cleanup::{CleanupError, SettleCleanup};
use super::owner::{OwnerError, PairingOwner};
use super::receivers::{ReceiverDispatch, ReceiverError, ReceiverRequest};
use super::recurrence::{access_refusal_kind, phase_kind, receiver_error_kind, store_error_kind};
use nessa_auth::{
    application::{
        pairing::{OwnerDecision, PairingStoreError, StageOwnership},
        session::AuthenticatedSession,
    },
    domain::{
        pairing::{AttemptId, DeviceKey, InvitationId, PairingError, PairingPhase, PairingRecord},
        CredentialId,
    },
};
use nessa_routing_core::pairing::{
    activation_failure_retryable, plan_activation, ActivationFailureKind, ActivationPlan,
};

/// Server-minted identities for a stage, used only if the record has none yet.
/// A retry keeps the stage the record already has.
pub struct FreshStage {
    /// The credential identity to reserve.
    pub credential: CredentialId,
    /// The stage correlation every receiver call is found by.
    pub request: AttemptId,
}

/// Why activation or its next attribution write stopped. Approval stands;
/// the canonical record says whether the credential already reached Active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationError {
    /// Current authorization or the registry refused a step.
    Owner(OwnerError),
    /// The receiver authority refused or failed.
    Receiver(ReceiverError),
    /// The credential's current receiver is no longer the one it was paired
    /// with, active, at that epoch or later (design rows O6, P46).
    ReceiverNotCurrent,
    /// The enrollment ended during activation and its cleanup did not complete.
    Cleanup(CleanupError),
}

impl ActivationError {
    /// Whether approving again can finish activation, as the one recurrence
    /// classifier decides: a failure that can clear, including an expired
    /// owner session (re-authenticate), is retryable; one that refuses the same
    /// way needs a cancel and a new pairing. An ended enrollment's unfinished
    /// cleanup follows the same rule as startup's restart policy.
    pub fn retryable(&self) -> bool {
        let kind = match self {
            Self::Owner(OwnerError::Authorization(error)) => {
                ActivationFailureKind::Access(access_refusal_kind(*error))
            }
            Self::Owner(OwnerError::Enrollment(error)) => {
                ActivationFailureKind::Store(store_error_kind(*error))
            }
            Self::Owner(OwnerError::Domain(_)) => ActivationFailureKind::Domain,
            // A generator that failed can succeed on the next approval.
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

/// What an approval produced: the canonical phase and any interruption of
/// activation or its next grant-store attribution write.
pub struct Approval {
    /// The canonical record after the approval and any activation steps.
    pub record: PairingRecord,
    /// Why activation or attribution stopped, including after Active. `None`
    /// when both completed, or cleanup completed after the enrollment ended.
    pub stopped: Option<ActivationError>,
}

impl PairingOwner<'_> {
    /// Approve the exact claimed key, then stage, pair the receiver and publish
    /// the credential. A record already Active is the historical receipt and is
    /// returned without a new stage. A step that does not complete is reported
    /// in `stopped`; the decision is not undone and nothing is rolled back.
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

    /// Continue a canonical approval already committed by signed owner-phone consent.
    /// This adds no second approval decision and keeps the existing physical stage owner.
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
            // Staging is the only step that consumes fresh identities. A caller
            // that reached an approved record without them cannot invent one.
            let fresh = fresh.ok_or(ActivationError::Owner(OwnerError::Entropy))?;
            // The decision advanced the revision, so this admission is fresh.
            let admission = self
                .admit(session, id)
                .await
                .map_err(ActivationError::Owner)?;
            self.enrollments
                .stage_pairing(id, fresh.credential, fresh.request, &admission, self.clock)
                .map_err(store)?;
        }
        // Held until this activation ends, so cleanup or another approval
        // cannot dispatch the same stage meanwhile (design row P48).
        let stage = self.enrollments.clone().acquire_stage(id).map_err(store)?;
        match self.pair_and_publish(session, &stage).await {
            Ok(record) => Ok(record),
            // Ended during activation: a late receiver was remembered above,
            // and is settled here under the same lease (design rows P23, A8).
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

    /// Pair the stage's receiver unless it has one, then publish if that
    /// receiver is still the credential's, active, at its paired epoch or later.
    async fn pair_and_publish(
        &self,
        session: &AuthenticatedSession,
        stage: &StageOwnership,
    ) -> Result<PairingRecord, ActivationError> {
        // Held through the credential publish. Export snapshots the receiver
        // authority and the registry under this same lock.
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
            // Auth correlates the outcome with the stage (design row P21).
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
        // Stage and receiver advanced the revision: admit again, fresh.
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
