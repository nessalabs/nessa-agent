use crate::pairing::{
    access_refusal_recurs, activation_failure_retryable, can_dispatch_fence, can_dispatch_pair,
    plan_activation, plan_owner_phone_stage, receiver_error_recurs, store_error_recurs,
    AccessRefusalKind, ActivationFailureKind, ActivationPlan, OwnerPhoneStagePlan,
    PairingPhaseKind, ReceiverErrorKind, StoreErrorKind,
};

fn any_phase() -> PairingPhaseKind {
    match kani::any::<u8>() % 6 {
        0 => PairingPhaseKind::Available,
        1 => PairingPhaseKind::Claimed,
        2 => PairingPhaseKind::Approved,
        3 => PairingPhaseKind::Staging,
        4 => PairingPhaseKind::Active,
        _ => PairingPhaseKind::Terminal,
    }
}

fn any_store_error() -> StoreErrorKind {
    match kani::any::<u8>() % 18 {
        0 => StoreErrorKind::GatewayKeyHistoryExists,
        1 => StoreErrorKind::NotFound,
        2 => StoreErrorKind::DomainConflict,
        3 => StoreErrorKind::DomainIneligible,
        4 => StoreErrorKind::DomainWrongActor,
        5 => StoreErrorKind::DomainExpired,
        6 => StoreErrorKind::DomainAttemptsExhausted,
        7 => StoreErrorKind::DomainStaleGeneration,
        8 => StoreErrorKind::DomainCapacity,
        9 => StoreErrorKind::DomainAvailableSlotOccupied,
        10 => StoreErrorKind::DomainInvalid,
        11 => StoreErrorKind::StageOccupied,
        12 => StoreErrorKind::WorkerFault,
        13 => StoreErrorKind::StaleRevision,
        14 => StoreErrorKind::Unavailable,
        15 => StoreErrorKind::PrivateStateCorrupt,
        16 => StoreErrorKind::PrivateStateConflict,
        _ => StoreErrorKind::PrivateStateTransient,
    }
}

fn any_receiver_error() -> ReceiverErrorKind {
    match kani::any::<u8>() % 5 {
        0 => ReceiverErrorKind::Conflict,
        1 => ReceiverErrorKind::Missing,
        2 => ReceiverErrorKind::Exhausted,
        3 => ReceiverErrorKind::NotPaired,
        _ => ReceiverErrorKind::Unavailable,
    }
}

fn any_access_refusal() -> Option<AccessRefusalKind> {
    match kani::any::<u8>() % 7 {
        0 => None,
        1 => Some(AccessRefusalKind::Denied),
        2 => Some(AccessRefusalKind::InvalidCredential),
        3 => Some(AccessRefusalKind::CredentialRevoked),
        4 => Some(AccessRefusalKind::IdentityMismatch),
        5 => Some(AccessRefusalKind::CredentialExpired),
        _ => Some(AccessRefusalKind::InactiveMembership),
    }
}

#[kani::proof]
fn proof_pairing_activation_and_dispatch_invariants() {
    let phase = any_phase();
    let same_person: bool = kani::any();
    let has_staged_fresh: bool = kani::any();
    let has_receiver_binding: bool = kani::any();
    let cleanup_pending: bool = kani::any();

    let activation = plan_activation(phase, same_person);
    let stage_plan = plan_owner_phone_stage(phase, has_staged_fresh);

    // Owner-phone stage minting/reuse happens if and only if activation needs staging.
    let needs_stage = matches!(activation, ActivationPlan::Activate { needs_stage: true });
    assert_eq!(
        needs_stage,
        matches!(
            stage_plan,
            OwnerPhoneStagePlan::ReuseStaged | OwnerPhoneStagePlan::MintStage
        )
    );
    assert_eq!(
        activation == ActivationPlan::RetrySamePersonLink,
        phase == PairingPhaseKind::Active && same_person
    );

    // Pair and fence dispatches are always mutually exclusive (opposite receiver_binding guards).
    let pair = can_dispatch_pair(phase, has_receiver_binding);
    let fence = can_dispatch_fence(cleanup_pending, has_receiver_binding);
    assert!(!(pair && fence));

    kani::cover!(activation == ActivationPlan::RetrySamePersonLink);
    kani::cover!(activation == ActivationPlan::Activate { needs_stage: true });
    kani::cover!(activation == ActivationPlan::Activate { needs_stage: false });
    kani::cover!(activation == ActivationPlan::ReturnReceipt);
    kani::cover!(stage_plan == OwnerPhoneStagePlan::ReuseStaged);
    kani::cover!(stage_plan == OwnerPhoneStagePlan::MintStage);
    kani::cover!(pair);
    kani::cover!(fence);
}

#[kani::proof]
fn proof_pairing_recurrence_and_retryable_agreement() {
    let store = any_store_error();
    let receiver = any_receiver_error();
    let access = any_access_refusal();

    // Approval retryability and startup cleanup recurrence must be exact duals.
    assert_eq!(
        activation_failure_retryable(ActivationFailureKind::Store(store)),
        !store_error_recurs(store)
    );
    assert_eq!(
        activation_failure_retryable(ActivationFailureKind::CleanupStore(store)),
        !store_error_recurs(store)
    );
    assert_eq!(
        activation_failure_retryable(ActivationFailureKind::Receiver(receiver)),
        !receiver_error_recurs(receiver)
    );
    assert_eq!(
        activation_failure_retryable(ActivationFailureKind::CleanupReceiver(receiver)),
        !receiver_error_recurs(receiver)
    );
    assert_eq!(
        activation_failure_retryable(ActivationFailureKind::Access(access)),
        !access_refusal_recurs(access)
    );
    assert!(activation_failure_retryable(ActivationFailureKind::Entropy));
    assert!(!activation_failure_retryable(ActivationFailureKind::Domain));
    assert!(!activation_failure_retryable(
        ActivationFailureKind::ReceiverNotCurrent
    ));

    kani::cover!(store_error_recurs(store));
    kani::cover!(!store_error_recurs(store));
    kani::cover!(receiver_error_recurs(receiver));
    kani::cover!(!receiver_error_recurs(receiver));
    kani::cover!(access_refusal_recurs(access));
    kani::cover!(!access_refusal_recurs(access));
}
