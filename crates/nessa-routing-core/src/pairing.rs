#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairingPhaseKind {
    Available,
    Claimed,
    Approved,
    Staging,
    Active,
    Terminal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationPlan {
    RetrySamePersonLink,
    Activate { needs_stage: bool },
    ReturnReceipt,
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerPhoneStagePlan {
    ReuseStaged,
    MintStage,
    NoStageNeeded,
}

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

pub const fn can_dispatch_pair(phase: PairingPhaseKind, has_receiver_binding: bool) -> bool {
    matches!(phase, PairingPhaseKind::Staging) && !has_receiver_binding
}

pub const fn can_dispatch_fence(cleanup_pending: bool, has_receiver_binding: bool) -> bool {
    cleanup_pending && has_receiver_binding
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReceiverErrorKind {
    Conflict,
    Missing,
    Exhausted,
    NotPaired,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessRefusalKind {
    Denied,
    InvalidCredential,
    CredentialRevoked,
    IdentityMismatch,
    CredentialExpired,
    InactiveMembership,
}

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

pub const fn receiver_error_recurs(kind: ReceiverErrorKind) -> bool {
    matches!(
        kind,
        ReceiverErrorKind::Conflict
            | ReceiverErrorKind::Missing
            | ReceiverErrorKind::Exhausted
            | ReceiverErrorKind::NotPaired
    )
}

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
