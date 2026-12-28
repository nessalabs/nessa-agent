use nessa_auth::application::credential_admin::CredentialAdminError;
use nessa_contract_people::methods::{
    CredentialsIssueError, CredentialsIssueForWindowError, CredentialsListError,
    CredentialsRevokeError,
};
use nessa_gateway_frame::{reason, Reason, Refused};
use nessa_product_values::ErrorCode;

pub(super) trait FromCredentials: ErrorCode + Sized {
    const UNAVAILABLE: Reason<Self>;

    fn refused(error: CredentialAdminError) -> Option<Reason<Self>>;

    fn asked(error: CredentialAdminError) -> Refused<Self> {
        Self::refused(error).map_or(
            Refused::maybe_done(Self::UNAVAILABLE),
            Refused::nothing_done,
        )
    }
}

macro_rules! from_credentials {
    ($($error:ident { $($from:ident => $code:ident,)* } never { $($never:ident)* })*) => {$(
        impl FromCredentials for $error {
            const UNAVAILABLE: Reason<Self> = reason!(Self, CredentialStoreUnavailable);

            fn refused(error: CredentialAdminError) -> Option<Reason<Self>> {
                match error {
                    $(CredentialAdminError::$from => Some(reason!(Self, $code)),)*
                    $(CredentialAdminError::$never)|+ => None,
                }
            }
        }
    )*};
}

from_credentials! {
    CredentialsIssueError {
        Conflict => CredentialConflict,
        OriginRecoveryRequired => CredentialConflict,
        Capacity => CredentialCapacity,
        NameRequired => DisplayNameRequired,
    } never { NotFound Unavailable }
    CredentialsIssueForWindowError {
        Conflict => CredentialConflict,
        OriginRecoveryRequired => CredentialConflict,
        Capacity => CredentialCapacity,
        NotFound => CredentialNotFound,
    } never { NameRequired Unavailable }
    CredentialsListError {
    } never { Conflict OriginRecoveryRequired Capacity NotFound NameRequired Unavailable }
    CredentialsRevokeError {
        Conflict => CredentialConflict,
        OriginRecoveryRequired => CredentialConflict,
        Capacity => CredentialCapacity,
        NotFound => CredentialNotFound,
    } never { NameRequired Unavailable }
}
