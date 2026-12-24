use nessa_auth::application::pairing::PairingStoreError;
use nessa_auth::application::ports::{AccessError, AccessRefusal};
use nessa_auth::domain::pairing::PairingError;
use nessa_contract_machines::methods::{
    PairingApproveError, PairingCancelError, PairingCreateError, PairingDenyError,
    PairingPendingError, PairingSetLinkingError, PairingSetTunnelError, PairingStatusError,
    PairingTunnelError, PhoneAuthorizeError, PhoneEndpointError, PhoneStatusError,
};
use nessa_device_pairing::application::{LinkingError, OwnerError};
use nessa_device_pairing::infrastructure::{PairingRuntimeError, RegistrationError};
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;

use crate::refusing::already_changed;

pub(super) struct NotPaired;
pub(super) struct ByPairing(pub PairingRuntimeError);
pub(super) struct ByLinking(pub LinkingError);

macro_rules! not_paired {
    ($($error:ident)*) => {$(
        impl From<NotPaired> for Refused<$error> {
            fn from(_: NotPaired) -> Self {
                Self::Because($error::PairingNotConfigured)
            }
        }
    )*};
}

not_paired! {
    PairingCreateError PairingPendingError PairingStatusError PairingApproveError PairingDenyError
    PairingCancelError PhoneEndpointError PhoneAuthorizeError PhoneStatusError
}

enum Why {
    NotFound,
    SlotOccupied,
    Capacity,
    Conflict,
    Ineligible,
    Busy,
    Unavailable,
}

macro_rules! from_pairing_error {
    ($($error:ident { $($why:ident => $code:ident,)* } never { $($never:ident)* })*) => {$(
        impl From<ByPairing> for Refused<$error> {
            fn from(ByPairing(error): ByPairing) -> Self {
                let named = |why| match why {
                    $(Why::$why => Self::Because($error::$code),)*
                    $(Why::$never => Self::UnknownShared(SharedRefusal::Unavailable),)*
                };
                match refused(error) {
                    Refused::Because(why) => named(why),
                    Refused::Unknown(why) => already_changed(named(why)),
                    Refused::Shared(shared) => Self::Shared(shared),
                    Refused::UnknownShared(shared) => Self::UnknownShared(shared),
                }
            }
        }
    )*};
}

from_pairing_error! {
    PairingCreateError {
        NotFound => PairingNotFound,
        SlotOccupied => PairingSlotOccupied,
        Capacity => PairingCapacity,
        Conflict => PairingConflict,
        Ineligible => PairingIneligible,
        Busy => PairingBusy,
        Unavailable => PairingUnavailable,
    } never {}
    PhoneAuthorizeError {
        NotFound => PairingNotFound,
        SlotOccupied => PairingSlotOccupied,
        Capacity => PairingCapacity,
        Conflict => PairingConflict,
        Ineligible => PairingIneligible,
        Busy => PairingBusy,
        Unavailable => PairingUnavailable,
    } never {}
    PairingPendingError {
        NotFound => PairingNotFound,
        Conflict => PairingConflict,
        Ineligible => PairingIneligible,
        Busy => PairingBusy,
        Unavailable => PairingUnavailable,
    } never {
        SlotOccupied Capacity
    }
    PairingStatusError {
        NotFound => PairingNotFound,
        Conflict => PairingConflict,
        Ineligible => PairingIneligible,
        Busy => PairingBusy,
        Unavailable => PairingUnavailable,
    } never {
        SlotOccupied Capacity
    }
    PairingApproveError {
        NotFound => PairingNotFound,
        Conflict => PairingConflict,
        Ineligible => PairingIneligible,
        Busy => PairingBusy,
        Unavailable => PairingUnavailable,
    } never {
        SlotOccupied Capacity
    }
    PairingDenyError {
        NotFound => PairingNotFound,
        Conflict => PairingConflict,
        Ineligible => PairingIneligible,
        Busy => PairingBusy,
        Unavailable => PairingUnavailable,
    } never {
        SlotOccupied Capacity
    }
    PairingCancelError {
        NotFound => PairingNotFound,
        Conflict => PairingConflict,
        Ineligible => PairingIneligible,
        Busy => PairingBusy,
        Unavailable => PairingUnavailable,
    } never {
        SlotOccupied Capacity
    }
    PhoneStatusError {
        NotFound => PairingNotFound,
        Conflict => PairingConflict,
        Ineligible => PairingIneligible,
        Busy => PairingBusy,
        Unavailable => PairingUnavailable,
    } never {
        SlotOccupied Capacity
    }
}

fn refused(error: PairingRuntimeError) -> Refused<Why> {
    match error {
        PairingRuntimeError::Owner(OwnerError::Authorization(error)) => not_admitted(error),
        PairingRuntimeError::Owner(OwnerError::Enrollment(error))
        | PairingRuntimeError::Enrollment(error) => not_kept(error),
        PairingRuntimeError::Owner(OwnerError::Domain(error)) => Refused::Because(rule(error)),
        PairingRuntimeError::Busy | PairingRuntimeError::Registration(RegistrationError::Busy) => {
            Refused::Because(Why::Busy)
        }
        PairingRuntimeError::NoInvitation => Refused::Because(Why::NotFound),
        PairingRuntimeError::Owner(OwnerError::Entropy)
        | PairingRuntimeError::Registration(RegistrationError::Crypto(_))
        | PairingRuntimeError::Crypto(_)
        | PairingRuntimeError::Handshake { .. }
        | PairingRuntimeError::Entropy
        | PairingRuntimeError::ShuttingDown => Refused::Because(Why::Unavailable),
        PairingRuntimeError::WorkerFault(_)
        | PairingRuntimeError::Receiver(_)
        | PairingRuntimeError::Cleanup(_) => Refused::Unknown(Why::Unavailable),
    }
}

fn not_admitted(error: AccessError) -> Refused<Why> {
    match error.refusal() {
        None => Refused::Unknown(Why::Unavailable),
        Some(AccessRefusal::Denied) => Refused::Shared(SharedRefusal::NotAllowed),
        Some(AccessRefusal::IdentityMismatch) => Refused::Because(Why::NotFound),
        Some(
            AccessRefusal::InvalidCredential
            | AccessRefusal::CredentialRevoked
            | AccessRefusal::CredentialExpired
            | AccessRefusal::InactiveMembership,
        ) => Refused::Shared(SharedRefusal::NotSignedIn),
    }
}

fn not_kept(error: PairingStoreError) -> Refused<Why> {
    match error {
        PairingStoreError::NotFound => Refused::Because(Why::NotFound),
        PairingStoreError::Domain(error) => Refused::Because(rule(error)),
        PairingStoreError::StageOccupied
        | PairingStoreError::GatewayKeyHistoryExists
        | PairingStoreError::PrivateState(_)
        | PairingStoreError::WorkerFault(_)
        | PairingStoreError::StaleRevision
        | PairingStoreError::Unavailable => Refused::Unknown(Why::Unavailable),
    }
}

fn rule(error: PairingError) -> Why {
    match error {
        PairingError::AvailableSlotOccupied => Why::SlotOccupied,
        PairingError::Capacity => Why::Capacity,
        PairingError::Conflict => Why::Conflict,
        PairingError::Expired
        | PairingError::AttemptsExhausted
        | PairingError::Ineligible
        | PairingError::WrongActor
        | PairingError::StaleGeneration
        | PairingError::Invalid => Why::Ineligible,
    }
}

pub(super) fn may_have_authorized(error: PairingRuntimeError) -> Refused<PhoneAuthorizeError> {
    let read_again_after_it = matches!(
        error,
        PairingRuntimeError::Owner(
            OwnerError::Authorization(_) | OwnerError::Enrollment(_) | OwnerError::Entropy
        ) | PairingRuntimeError::Receiver(_)
    );
    let refused = Refused::from(ByPairing(error));
    if read_again_after_it {
        already_changed(refused)
    } else {
        refused
    }
}

macro_rules! from_linking_error {
    ($($error:ident {
        $($failure:ident => $how:ident $code:ident,)*
    } never { $($never:ident)* })*) => {$(
        impl From<ByLinking> for Refused<$error> {
            fn from(ByLinking(error): ByLinking) -> Self {
                match error {
                    $(LinkingError::$failure => Self::$how($error::$code),)*
                    $(LinkingError::$never => Self::UnknownShared(SharedRefusal::Unavailable),)*
                }
            }
        }
    )*};
}

from_linking_error! {
    PairingSetLinkingError {
        Busy => Because PairingBusy,
        AddressInUse => Because PairingAddressInUse,
        Unavailable => Unknown PairingUnavailable,
        AuditUnavailable => Unknown PairingAuditUnavailable,
    } never {
        LinkingOff TunnelIncomplete
    }
    PairingSetTunnelError {
        Busy => Because PairingBusy,
        AddressInUse => Because PairingAddressInUse,
        LinkingOff => Because PairingLinkingOff,
        TunnelIncomplete => Because PairingTunnelIncomplete,
        Unavailable => Unknown PairingUnavailable,
        AuditUnavailable => Unknown PairingAuditUnavailable,
    } never {}
    PairingTunnelError {
        Busy => Because PairingBusy,
        Unavailable => Because PairingUnavailable,
    } never {
        AddressInUse AuditUnavailable LinkingOff TunnelIncomplete
    }
}
