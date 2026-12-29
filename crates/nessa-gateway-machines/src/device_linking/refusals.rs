use nessa_auth_pairing::{application::pairing::PairingStoreError, domain::pairing::PairingError};
use nessa_auth_ports::application::ports::{AccessError, AccessRefusal};
use nessa_contract_machines::methods::{
    PairingsApproveError, PairingsCancelError, PairingsCreateError, PairingsDenyError,
    PairingsGetError, PairingsGetTunnelError, PairingsListError, PairingsSetAccountDevicesError,
    PairingsSetLinkingError, PairingsSetTunnelError, PhonesAuthorizeError,
    PhonesGetAuthorizationError, PhonesGetEndpointError,
};
use nessa_device_pairing::application::{LinkingError, OwnerError};
use nessa_device_pairing::infrastructure::{PairingRuntimeError, RegistrationError};
use nessa_gateway_frame::{refused, Refused};
use nessa_product_values::SharedRefusal;

use crate::refusing::already_changed;

pub(super) struct NotPaired;
pub(super) struct ByPairing(pub PairingRuntimeError);
pub(super) struct ByLinking(pub LinkingError);

macro_rules! not_paired {
    ($($error:ident)*) => {$(
        impl From<NotPaired> for Refused<$error> {
            fn from(_: NotPaired) -> Self {
                Refused::Shared(SharedRefusal::NotSupported)
            }
        }
    )*};
}

not_paired! {
    PairingsCreateError PairingsListError PairingsGetError PairingsApproveError PairingsDenyError
    PairingsCancelError PhonesGetEndpointError PhonesAuthorizeError PhonesGetAuthorizationError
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
                    $(Why::$why => refused!(Because $error, $code),)*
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
    PairingsCreateError {
        NotFound => PairingNotFound,
        SlotOccupied => PairingSlotOccupied,
        Capacity => PairingLimitReached,
        Conflict => PairingConflict,
        Ineligible => PairingIneligible,
        Busy => Busy,
        Unavailable => Unavailable,
    } never {}
    PhonesAuthorizeError {
        NotFound => PairingNotFound,
        SlotOccupied => PairingSlotOccupied,
        Capacity => PairingLimitReached,
        Conflict => PairingConflict,
        Ineligible => PairingIneligible,
        Busy => Busy,
        Unavailable => Unavailable,
    } never {}
    PairingsListError {
        NotFound => PairingNotFound,
        Conflict => PairingConflict,
        Ineligible => PairingIneligible,
        Busy => Busy,
        Unavailable => Unavailable,
    } never {
        SlotOccupied Capacity
    }
    PairingsGetError {
        NotFound => PairingNotFound,
        Conflict => PairingConflict,
        Ineligible => PairingIneligible,
        Busy => Busy,
        Unavailable => Unavailable,
    } never {
        SlotOccupied Capacity
    }
    PairingsApproveError {
        NotFound => PairingNotFound,
        Conflict => PairingConflict,
        Ineligible => PairingIneligible,
        Busy => Busy,
        Unavailable => Unavailable,
    } never {
        SlotOccupied Capacity
    }
    PairingsDenyError {
        NotFound => PairingNotFound,
        Conflict => PairingConflict,
        Ineligible => PairingIneligible,
        Busy => Busy,
        Unavailable => Unavailable,
    } never {
        SlotOccupied Capacity
    }
    PairingsCancelError {
        NotFound => PairingNotFound,
        Conflict => PairingConflict,
        Ineligible => PairingIneligible,
        Busy => Busy,
        Unavailable => Unavailable,
    } never {
        SlotOccupied Capacity
    }
    PhonesGetAuthorizationError {
        NotFound => PairingNotFound,
        Conflict => PairingConflict,
        Ineligible => PairingIneligible,
        Busy => Busy,
        Unavailable => Unavailable,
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

pub(super) fn may_have_authorized(error: PairingRuntimeError) -> Refused<PhonesAuthorizeError> {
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
                    $(LinkingError::$failure => refused!($how $error, $code),)*
                    $(LinkingError::$never => Self::UnknownShared(SharedRefusal::Unavailable),)*
                }
            }
        }
    )*};
}

from_linking_error! {
    PairingsSetLinkingError {
        Busy => Because Busy,
        AddressInUse => Because PairingAddressInUse,
        Unavailable => Unknown Unavailable,
        AuditUnavailable => Unknown AuditUnavailable,
    } never {
        LinkingOff TunnelIncomplete
    }
    PairingsSetTunnelError {
        Busy => Because Busy,
        AddressInUse => Because PairingAddressInUse,
        LinkingOff => Because PairingLinkingOff,
        TunnelIncomplete => Because PairingTunnelIncomplete,
        Unavailable => Unknown Unavailable,
        AuditUnavailable => Unknown AuditUnavailable,
    } never {}
    PairingsSetAccountDevicesError {
        Busy => Because Busy,
        LinkingOff => Because PairingLinkingOff,
        Unavailable => Unknown Unavailable,
        AuditUnavailable => Unknown AuditUnavailable,
    } never {
        AddressInUse TunnelIncomplete
    }
    PairingsGetTunnelError {
        Busy => Because Busy,
        Unavailable => Because Unavailable,
    } never {
        AddressInUse AuditUnavailable LinkingOff TunnelIncomplete
    }
}
