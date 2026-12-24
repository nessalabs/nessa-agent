use nessa_contract_machines::methods::{
    PeerEnrollError, PeerFollowError, PeerForgetError, PeerListError, PeerRelayError,
};
use nessa_gateway_frame::Refused;
use nessa_peer_gateways::infrastructure::PeerError;
use nessa_product_values::SharedRefusal;

pub(super) struct NotPaired;
pub(super) struct ByPeer(pub PeerError);

macro_rules! from_peer_error {
    ($($error:ident {
        $($failure:ident => $how:ident $code:ident,)*
    } never { $($never:ident)* })*) => {$(
        impl From<NotPaired> for Refused<$error> {
            fn from(_: NotPaired) -> Self {
                Self::Because($error::PeerNotConfigured)
            }
        }

        impl From<ByPeer> for Refused<$error> {
            fn from(ByPeer(error): ByPeer) -> Self {
                match error {
                    $(PeerError::$failure => Self::$how($error::$code),)*
                    $(PeerError::$never => Self::UnknownShared(SharedRefusal::Unavailable),)*
                }
            }
        }
    )*};
}

from_peer_error! {
    PeerListError {
        Unavailable => Because PeerUnavailable,
    } never {
        Busy Unreachable InvitationRefused WrongInvitation OwnGateway Exists Capacity NotFound
        AuditUnavailable
    }
    PeerEnrollError {
        Busy => Because PeerBusy,
        WrongInvitation => Because PeerWrongInvitation,
        OwnGateway => Unknown PeerOwnGateway,
        Exists => Unknown PeerExists,
        Capacity => Unknown PeerCapacity,
        Unreachable => Unknown PeerUnreachable,
        InvitationRefused => Unknown PeerInvitationRefused,
        Unavailable => Unknown PeerUnavailable,
        AuditUnavailable => Unknown PeerAuditUnavailable,
    } never {
        NotFound
    }
    PeerRelayError {
        Busy => Because PeerBusy,
        NotFound => Because PeerNotFound,
        Unavailable => Unknown PeerUnavailable,
        AuditUnavailable => Unknown PeerAuditUnavailable,
    } never {
        Unreachable InvitationRefused WrongInvitation OwnGateway Exists Capacity
    }
    PeerForgetError {
        Busy => Because PeerBusy,
        NotFound => Because PeerNotFound,
        Unavailable => Unknown PeerUnavailable,
        AuditUnavailable => Unknown PeerAuditUnavailable,
    } never {
        Unreachable InvitationRefused WrongInvitation OwnGateway Exists Capacity
    }
    PeerFollowError {
        Busy => Because PeerBusy,
        NotFound => Because PeerNotFound,
        Unavailable => Unknown PeerUnavailable,
        AuditUnavailable => Unknown PeerAuditUnavailable,
    } never {
        Unreachable InvitationRefused WrongInvitation OwnGateway Exists Capacity
    }
}
