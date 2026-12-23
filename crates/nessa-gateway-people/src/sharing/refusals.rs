use nessa_gateway_frame::Refused;
use nessa_protocol::product::methods::{
    ShareCandidatesError, ShareChatsError, ShareGrantError, ShareListError, ShareReceivedError,
    ShareRevokeError,
};

use super::{invalid, NotShared};

pub(super) trait FromShares: Sized {
    const UNAVAILABLE: Self;

    fn refused(error: NotShared) -> Option<Self>;

    fn asked(error: NotShared) -> Refused<Self> {
        match error {
            NotShared::Invalid => invalid(),
            error => {
                Self::refused(error).map_or(Refused::Unknown(Self::UNAVAILABLE), Refused::Because)
            }
        }
    }
}

macro_rules! from_shares {
    ($($error:ident { $($from:ident => $code:ident,)* } never { $($never:ident)* })*) => {$(
        impl FromShares for $error {
            const UNAVAILABLE: Self = Self::ShareStoreUnavailable;

            fn refused(error: NotShared) -> Option<Self> {
                match error {
                    $(NotShared::$from => Some(Self::$code),)*
                    $(NotShared::$never)|+ => None,
                }
            }
        }
    )*};
}

from_shares! {
    ShareGrantError {
        NotFound => ShareNotFound,
        Changed => ShareChanged,
        Full => ShareCapacity,
    } never { Invalid Unavailable }
    ShareRevokeError {
        NotFound => ShareNotFound,
        Changed => ShareChanged,
    } never { Invalid Full Unavailable }
    ShareListError {
        NotFound => ShareNotFound,
    } never { Invalid Changed Full Unavailable }
    ShareReceivedError {
    } never { Invalid NotFound Changed Full Unavailable }
    ShareChatsError {
    } never { Invalid NotFound Changed Full Unavailable }
    ShareCandidatesError {
    } never { Invalid NotFound Changed Full Unavailable }
}
