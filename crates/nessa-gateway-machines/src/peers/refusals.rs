use nessa_contract_machines::methods::{
    PeerGatewaysAddError, PeerGatewaysListError, PeerGatewaysRemoveError,
    PeerGatewaysSetCopiedError, PeerGatewaysSetRelayError,
};
use nessa_gateway_frame::{refused, Refused};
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
                Refused::Shared(SharedRefusal::NotSupported)
            }
        }

        impl From<ByPeer> for Refused<$error> {
            fn from(ByPeer(error): ByPeer) -> Self {
                match error {
                    $(PeerError::$failure => refused!($how $error, $code),)*
                    $(PeerError::$never => Self::UnknownShared(SharedRefusal::Unavailable),)*
                }
            }
        }
    )*};
}

from_peer_error! {
    PeerGatewaysListError {
        Unavailable => Because Unavailable,
    } never {
        Busy Unreachable InvitationRefused WrongInvitation OwnGateway Exists Capacity NotFound
        AuditUnavailable
    }
    PeerGatewaysAddError {
        Busy => Because Busy,
        WrongInvitation => Because PeerWrongInvitation,
        OwnGateway => Unknown PeerOwnGateway,
        Exists => Unknown PeerExists,
        Capacity => Unknown PeerLimitReached,
        Unreachable => Unknown PeerUnreachable,
        InvitationRefused => Unknown PeerInvitationRefused,
        Unavailable => Unknown Unavailable,
        AuditUnavailable => Unknown AuditUnavailable,
    } never {
        NotFound
    }
    PeerGatewaysSetRelayError {
        Busy => Because Busy,
        NotFound => Because PeerNotFound,
        Unavailable => Unknown Unavailable,
        AuditUnavailable => Unknown AuditUnavailable,
    } never {
        Unreachable InvitationRefused WrongInvitation OwnGateway Exists Capacity
    }
    PeerGatewaysRemoveError {
        Busy => Because Busy,
        NotFound => Because PeerNotFound,
        Unavailable => Unknown Unavailable,
        AuditUnavailable => Unknown AuditUnavailable,
    } never {
        Unreachable InvitationRefused WrongInvitation OwnGateway Exists Capacity
    }
    PeerGatewaysSetCopiedError {
        Busy => Because Busy,
        NotFound => Because PeerNotFound,
        Unavailable => Unknown Unavailable,
        AuditUnavailable => Unknown AuditUnavailable,
    } never {
        Unreachable InvitationRefused WrongInvitation OwnGateway Exists Capacity
    }
}
