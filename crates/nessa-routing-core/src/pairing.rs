//! Pure pairing activation, owner-phone staging, receiver dispatch, and failure
//! recurrence decisions.

/// Pure pairing lifecycle phase used for activation and dispatch routing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairingPhaseKind {
    Available,
    Claimed,
    Approved,
    Staging,
    Active,
    Terminal,
}

/// How an approved pairing record should proceed during activation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationPlan {
    /// Already Active and marked same-person: retry grant-store link publication.
    RetrySamePersonLink,
    /// Continue activation; `needs_stage` is true only when still in `Approved`.
    Activate { needs_stage: bool },
    /// Return the canonical record as-is without staging or publishing.
    ReturnReceipt,
}

/// Decide how `activate_approved` handles a canonical pairing record.
pub const fn plan_activation(phase: PairingPhaseKind, same_person: bool) -> ActivationPlan {
    match phase {
        PairingPhaseKind::Active if same_person => ActivationPlan::RetrySamePersonLink,
        PairingPhaseKind::Approved => ActivationPlan::Activate { needs_stage: true },
        PairingPhaseKind::Staging => ActivationPlan::Activate { needs_stage: false },
        PairingPhaseKind::Available
        | PairingPhaseKind::Claimed
        | PairingPhaseKind::Active
        | PairingPhaseKind::Terminal => ActivationPlan::ReturnReceipt,
    }
}

/// Whether owner-phone authorization needs to reuse or mint fresh stage identities.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerPhoneStagePlan {
    /// The record is still `Approved` and the first commit already minted a stage.
    ReuseStaged,
    /// The record is still `Approved` and needs a fresh stage minted now.
    MintStage,
    /// The record is not `Approved`; do not draw from the generator.
    NoStageNeeded,
}

/// Decide whether owner-phone activation reuses, mints, or skips stage identities.
pub const fn plan_owner_phone_stage(
    phase: PairingPhaseKind,
    has_staged_fresh: bool,
) -> OwnerPhoneStagePlan {
    match (phase, has_staged_fresh) {
        (PairingPhaseKind::Approved, true) => OwnerPhoneStagePlan::ReuseStaged,
        (PairingPhaseKind::Approved, false) => OwnerPhoneStagePlan::MintStage,
        _ => OwnerPhoneStagePlan::NoStageNeeded,
    }
}

/// Whether a staged record may dispatch an original receiver `pair` call.
pub const fn can_dispatch_pair(phase: PairingPhaseKind, has_receiver_binding: bool) -> bool {
    matches!(phase, PairingPhaseKind::Staging) && !has_receiver_binding
}

/// Whether an ended stage may dispatch a receiver `fence` call.
pub const fn can_dispatch_fence(cleanup_pending: bool, has_receiver_binding: bool) -> bool {
    cleanup_pending && has_receiver_binding
}

/// Pure classification of pairing store errors for recurrence decisions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreErrorKind {
    GatewayKeyHistoryExists,
    NotFound,
    DomainConflict,
    DomainIneligible,
    DomainWrongActor,
    DomainExpired,
    DomainAttemptsExhausted,
    DomainStaleGeneration,
    DomainCapacity,
    DomainAvailableSlotOccupied,
    DomainInvalid,
    StageOccupied,
    WorkerFault,
    StaleRevision,
    Unavailable,
    PrivateStateCorrupt,
    PrivateStateConflict,
    PrivateStateTransient,
}

/// Pure classification of receiver authority errors for recurrence decisions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReceiverErrorKind {
    Conflict,
    Missing,
    Exhausted,
    NotPaired,
    Unavailable,
}

/// Pure classification of owner access refusals for recurrence decisions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessRefusalKind {
    Denied,
    InvalidCredential,
    CredentialRevoked,
    IdentityMismatch,
    CredentialExpired,
    InactiveMembership,
}

/// Pure classification of an activation failure for retryability decisions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationFailureKind {
    Access(Option<AccessRefusalKind>),
    Store(StoreErrorKind),
    Domain,
    Entropy,
    Receiver(ReceiverErrorKind),
    ReceiverNotCurrent,
    CleanupStore(StoreErrorKind),
    CleanupReceiver(ReceiverErrorKind),
}

/// Whether a registry failure refuses the same way on the same records.
pub const fn store_error_recurs(kind: StoreErrorKind) -> bool {
    matches!(
        kind,
        StoreErrorKind::GatewayKeyHistoryExists
            | StoreErrorKind::NotFound
            | StoreErrorKind::DomainConflict
            | StoreErrorKind::DomainIneligible
            | StoreErrorKind::DomainWrongActor
            | StoreErrorKind::DomainExpired
            | StoreErrorKind::DomainAttemptsExhausted
            | StoreErrorKind::DomainStaleGeneration
            | StoreErrorKind::DomainCapacity
            | StoreErrorKind::DomainAvailableSlotOccupied
            | StoreErrorKind::PrivateStateCorrupt
            | StoreErrorKind::PrivateStateConflict
    )
}

/// Whether a receiver-authority failure refuses the same way on the same journal.
pub const fn receiver_error_recurs(kind: ReceiverErrorKind) -> bool {
    matches!(
        kind,
        ReceiverErrorKind::Conflict
            | ReceiverErrorKind::Missing
            | ReceiverErrorKind::Exhausted
            | ReceiverErrorKind::NotPaired
    )
}

/// Whether an owner authorization failure cannot clear without a new pairing.
pub const fn access_refusal_recurs(refusal: Option<AccessRefusalKind>) -> bool {
    matches!(
        refusal,
        Some(
            AccessRefusalKind::Denied
                | AccessRefusalKind::InvalidCredential
                | AccessRefusalKind::CredentialRevoked
                | AccessRefusalKind::IdentityMismatch
        )
    )
}

/// Whether approving again can finish activation, derived from the single
/// recurrence classifier so approval and cleanup restart policies cannot disagree.
pub const fn activation_failure_retryable(kind: ActivationFailureKind) -> bool {
    !match kind {
        ActivationFailureKind::Access(refusal) => access_refusal_recurs(refusal),
        ActivationFailureKind::Store(store) | ActivationFailureKind::CleanupStore(store) => {
            store_error_recurs(store)
        }
        ActivationFailureKind::Domain | ActivationFailureKind::ReceiverNotCurrent => true,
        ActivationFailureKind::Entropy => false,
        ActivationFailureKind::Receiver(receiver)
        | ActivationFailureKind::CleanupReceiver(receiver) => receiver_error_recurs(receiver),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activation_plan_and_owner_phone_stage_agree() {
        assert_eq!(
            plan_activation(PairingPhaseKind::Approved, false),
            ActivationPlan::Activate { needs_stage: true }
        );
        assert_eq!(
            plan_activation(PairingPhaseKind::Staging, false),
            ActivationPlan::Activate { needs_stage: false }
        );
        assert_eq!(
            plan_activation(PairingPhaseKind::Active, true),
            ActivationPlan::RetrySamePersonLink
        );
        assert_eq!(
            plan_activation(PairingPhaseKind::Active, false),
            ActivationPlan::ReturnReceipt
        );
        assert_eq!(
            plan_owner_phone_stage(PairingPhaseKind::Approved, true),
            OwnerPhoneStagePlan::ReuseStaged
        );
        assert_eq!(
            plan_owner_phone_stage(PairingPhaseKind::Approved, false),
            OwnerPhoneStagePlan::MintStage
        );
        assert_eq!(
            plan_owner_phone_stage(PairingPhaseKind::Staging, true),
            OwnerPhoneStagePlan::NoStageNeeded
        );
    }

    #[test]
    fn recurrence_and_retryable_are_exact_duals() {
        assert!(!store_error_recurs(StoreErrorKind::Unavailable));
        assert!(activation_failure_retryable(ActivationFailureKind::Store(
            StoreErrorKind::Unavailable
        )));
        assert!(receiver_error_recurs(ReceiverErrorKind::NotPaired));
        assert!(!activation_failure_retryable(
            ActivationFailureKind::CleanupReceiver(ReceiverErrorKind::NotPaired)
        ));
        assert!(!access_refusal_recurs(Some(
            AccessRefusalKind::CredentialExpired
        )));
        assert!(activation_failure_retryable(ActivationFailureKind::Access(
            Some(AccessRefusalKind::CredentialExpired)
        )));
    }
}
