use nessa_contract_machines::methods::{
    AgentAccountsAddError, AgentAccountsDeleteError, AgentAccountsGetSignInCommandError,
    AgentAccountsListError, AgentAccountsRenameError, AgentAccountsSetDefaultError,
    AgentAccountsSetKeyError,
};
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;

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
    AgentAccountsListError {
        Unavailable => Because Unavailable,
    } never { AgentUnavailable NotFound LabelTaken NotActive NotInstalled TooMany SignsInWithItsProvider }
    AgentAccountsAddError {
        AgentUnavailable => Because AgentUnavailable,
        NotFound => Because AccountNotFound,
        LabelTaken => Because LabelTaken,
        TooMany => Because AccountLimitReached,
        Unavailable => Unknown Unavailable,
    } never { NotActive NotInstalled SignsInWithItsProvider }
    AgentAccountsRenameError {
        NotFound => Because AccountNotFound,
        LabelTaken => Because LabelTaken,
        Unavailable => Unknown Unavailable,
    } never { AgentUnavailable NotActive NotInstalled TooMany SignsInWithItsProvider }
    AgentAccountsSetDefaultError {
        NotFound => Because AccountNotFound,
        NotActive => Because AccountNotActive,
        Unavailable => Unknown Unavailable,
    } never { AgentUnavailable LabelTaken NotInstalled TooMany SignsInWithItsProvider }
    AgentAccountsSetKeyError {
        AgentUnavailable => Because AgentUnavailable,
        NotFound => Because AccountNotFound,
        NotActive => Because AccountNotActive,
        Unavailable => Unknown Unavailable,
    } never { LabelTaken NotInstalled TooMany SignsInWithItsProvider }
    AgentAccountsDeleteError {
        NotFound => Because AccountNotFound,
        Unavailable => Unknown Unavailable,
    } never { AgentUnavailable LabelTaken NotActive NotInstalled TooMany SignsInWithItsProvider }
    AgentAccountsGetSignInCommandError {
        AgentUnavailable => Because AgentUnavailable,
        NotFound => Because AccountNotFound,
        NotActive => Because AccountNotActive,
        NotInstalled => Because AgentNotInstalled,
        SignsInWithItsProvider => Because AgentSignsInWithItsProvider,
        Unavailable => Because Unavailable,
    } never { LabelTaken TooMany }
}
