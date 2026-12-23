use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::methods::{
    AgentAccountAddError, AgentAccountListError, AgentAccountRemoveError, AgentAccountRenameError,
    AgentAccountSetDefaultError, AgentAccountSetKeyError, AgentAccountSignInCommandError,
};

use crate::agents::application::AccountCommandError;

pub(super) trait OfAccounts {
    const NONE_KEPT: Self;
}

macro_rules! from_accounts {
    ($($error:ident {
        $($found:ident => $how:ident $code:ident,)*
    } never { $($never:ident)* })*) => {$(
        impl OfAccounts for $error {
            const NONE_KEPT: Self = $error::AccountStoreUnavailable;
        }

        impl From<AccountCommandError> for Refused<$error> {
            fn from(error: AccountCommandError) -> Self {
                match error {
                    $(AccountCommandError::$found => Self::$how($error::$code),)*
                    $(AccountCommandError::$never)|* => {
                        Self::UnknownShared(SharedRefusal::Unavailable)
                    }
                    AccountCommandError::InvalidLabel
                    | AccountCommandError::InvalidKey
                    | AccountCommandError::KindNotOffered
                    | AccountCommandError::RequestReused => {
                        Self::Shared(SharedRefusal::InvalidRequest)
                    }
                    AccountCommandError::Forbidden => Self::Shared(SharedRefusal::NotAllowed),
                    AccountCommandError::RevisionMoved(revision) => {
                        Self::Shared(SharedRefusal::RevisionMoved { revision })
                    }
                    AccountCommandError::ProviderUnanswered => {
                        Self::Shared(SharedRefusal::Unavailable)
                    }
                }
            }
        }
    )*};
}

from_accounts! {
    AgentAccountListError {
        Unavailable => Because AccountStoreUnavailable,
    } never { AgentUnavailable NotFound LabelTaken NotActive NotInstalled TooMany SignsInWithItsProvider }
    AgentAccountAddError {
        AgentUnavailable => Because AgentUnavailable,
        NotFound => Because AccountNotFound,
        LabelTaken => Because LabelTaken,
        TooMany => Because AccountLimitReached,
        Unavailable => Unknown AccountStoreUnavailable,
    } never { NotActive NotInstalled SignsInWithItsProvider }
    AgentAccountRenameError {
        NotFound => Because AccountNotFound,
        LabelTaken => Because LabelTaken,
        Unavailable => Unknown AccountStoreUnavailable,
    } never { AgentUnavailable NotActive NotInstalled TooMany SignsInWithItsProvider }
    AgentAccountSetDefaultError {
        NotFound => Because AccountNotFound,
        NotActive => Because AccountNotActive,
        Unavailable => Unknown AccountStoreUnavailable,
    } never { AgentUnavailable LabelTaken NotInstalled TooMany SignsInWithItsProvider }
    AgentAccountSetKeyError {
        AgentUnavailable => Because AgentUnavailable,
        NotFound => Because AccountNotFound,
        NotActive => Because AccountNotActive,
        Unavailable => Unknown AccountStoreUnavailable,
    } never { LabelTaken NotInstalled TooMany SignsInWithItsProvider }
    AgentAccountRemoveError {
        NotFound => Because AccountNotFound,
        Unavailable => Unknown AccountStoreUnavailable,
    } never { AgentUnavailable LabelTaken NotActive NotInstalled TooMany SignsInWithItsProvider }
    AgentAccountSignInCommandError {
        AgentUnavailable => Because AgentUnavailable,
        NotFound => Because AccountNotFound,
        NotActive => Because AccountNotActive,
        NotInstalled => Because AgentNotInstalled,
        SignsInWithItsProvider => Because AgentSignsInWithItsProvider,
        Unavailable => Because AccountStoreUnavailable,
    } never { LabelTaken TooMany }
}
