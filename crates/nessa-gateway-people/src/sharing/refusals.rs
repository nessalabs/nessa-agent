use nessa_contract_people::methods::{
    SharesGetCandidatesError, SharesListError, SharesListReceivedError, SharesListSessionsError,
    SharesRevokeError, SharesSetError,
};
use nessa_gateway_frame::Refused;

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
    SharesSetError {
        NotFound => ShareNotFound,
        Changed => RevisionMoved,
        Full => ShareLimitReached,
    } never { Invalid Unavailable }
    SharesRevokeError {
        NotFound => ShareNotFound,
        Changed => RevisionMoved,
    } never { Invalid Full Unavailable }
    SharesListError {
        NotFound => ShareNotFound,
    } never { Invalid Changed Full Unavailable }
    SharesListReceivedError {
    } never { Invalid NotFound Changed Full Unavailable }
    SharesListSessionsError {
    } never { Invalid NotFound Changed Full Unavailable }
    SharesGetCandidatesError {
    } never { Invalid NotFound Changed Full Unavailable }
}
