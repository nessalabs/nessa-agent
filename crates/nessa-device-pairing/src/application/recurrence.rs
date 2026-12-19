//! Whether an enrollment failure will recur if the same step is tried again.
//!
//! The one classifier for it: approval's `activationStopped` (retryable or
//! permanent) and startup's restart policy for an unfinished cleanup both
//! derive from these functions, so the owner and the relaunch decision cannot
//! disagree (design rows A11, S8, S16).
use super::receivers::ReceiverError;
use nessa_auth::{
    application::{
        pairing::{PairingStoreError, PrivateStateError},
        ports::{AccessError, AccessRefusal},
    },
    domain::pairing::{PairingError, PairingPhase},
};
use nessa_routing_core::pairing::{
    self as core, AccessRefusalKind, PairingPhaseKind, ReceiverErrorKind, StoreErrorKind,
};

pub(crate) fn phase_kind(phase: PairingPhase) -> PairingPhaseKind {
    match phase {
        PairingPhase::Available => PairingPhaseKind::Available,
        PairingPhase::Claimed => PairingPhaseKind::Claimed,
        PairingPhase::Approved => PairingPhaseKind::Approved,
        PairingPhase::Staging => PairingPhaseKind::Staging,
        PairingPhase::Active => PairingPhaseKind::Active,
        PairingPhase::Terminal => PairingPhaseKind::Terminal,
    }
}

pub(crate) fn store_error_kind(error: PairingStoreError) -> StoreErrorKind {
    match error {
        PairingStoreError::GatewayKeyHistoryExists => StoreErrorKind::GatewayKeyHistoryExists,
        PairingStoreError::NotFound => StoreErrorKind::NotFound,
        PairingStoreError::Domain(PairingError::Conflict) => StoreErrorKind::DomainConflict,
        PairingStoreError::Domain(PairingError::Ineligible) => StoreErrorKind::DomainIneligible,
        PairingStoreError::Domain(PairingError::WrongActor) => StoreErrorKind::DomainWrongActor,
        PairingStoreError::Domain(PairingError::Expired) => StoreErrorKind::DomainExpired,
        PairingStoreError::Domain(PairingError::AttemptsExhausted) => {
            StoreErrorKind::DomainAttemptsExhausted
        }
        PairingStoreError::Domain(PairingError::StaleGeneration) => {
            StoreErrorKind::DomainStaleGeneration
        }
        PairingStoreError::Domain(PairingError::Capacity) => StoreErrorKind::DomainCapacity,
        PairingStoreError::Domain(PairingError::AvailableSlotOccupied) => {
            StoreErrorKind::DomainAvailableSlotOccupied
        }
        PairingStoreError::Domain(PairingError::Invalid) => StoreErrorKind::DomainInvalid,
        PairingStoreError::StageOccupied => StoreErrorKind::StageOccupied,
        PairingStoreError::WorkerFault(_) => StoreErrorKind::WorkerFault,
        PairingStoreError::StaleRevision => StoreErrorKind::StaleRevision,
        PairingStoreError::Unavailable => StoreErrorKind::Unavailable,
        PairingStoreError::PrivateState(PrivateStateError::Corrupt) => {
            StoreErrorKind::PrivateStateCorrupt
        }
        PairingStoreError::PrivateState(PrivateStateError::Conflict) => {
            StoreErrorKind::PrivateStateConflict
        }
        PairingStoreError::PrivateState(
            PrivateStateError::AuditUnavailable(_)
            | PrivateStateError::Publication(_)
            | PrivateStateError::AuditPublication { .. }
            | PrivateStateError::Locked
            | PrivateStateError::Unavailable
            | PrivateStateError::Uncertain,
        ) => StoreErrorKind::PrivateStateTransient,
    }
}

pub(crate) fn receiver_error_kind(error: ReceiverError) -> ReceiverErrorKind {
    match error {
        ReceiverError::Conflict => ReceiverErrorKind::Conflict,
        ReceiverError::Missing => ReceiverErrorKind::Missing,
        ReceiverError::Exhausted => ReceiverErrorKind::Exhausted,
        ReceiverError::NotPaired => ReceiverErrorKind::NotPaired,
        ReceiverError::Unavailable => ReceiverErrorKind::Unavailable,
    }
}

pub(crate) fn access_refusal_kind(error: AccessError) -> Option<AccessRefusalKind> {
    error.refusal().map(|refusal| match refusal {
        AccessRefusal::Denied => AccessRefusalKind::Denied,
        AccessRefusal::InvalidCredential => AccessRefusalKind::InvalidCredential,
        AccessRefusal::CredentialRevoked => AccessRefusalKind::CredentialRevoked,
        AccessRefusal::IdentityMismatch => AccessRefusalKind::IdentityMismatch,
        AccessRefusal::CredentialExpired => AccessRefusalKind::CredentialExpired,
        AccessRefusal::InactiveMembership => AccessRefusalKind::InactiveMembership,
    })
}

/// A registry failure that refuses the same way on the same records.
pub fn store_error_recurs(error: PairingStoreError) -> bool {
    core::store_error_recurs(store_error_kind(error))
}

/// A receiver-authority failure that refuses the same way on the same journal.
pub fn receiver_error_recurs(error: ReceiverError) -> bool {
    core::receiver_error_recurs(receiver_error_kind(error))
}

/// An owner authorization failure that cannot clear without a new pairing. An
/// expired session or an inactive membership can: by signing in again, or an
/// admin re-enabling the membership.
pub fn access_error_recurs(error: AccessError) -> bool {
    core::access_refusal_recurs(access_refusal_kind(error))
}
