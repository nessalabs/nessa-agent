use nessa_auth::application::credential_admin::CredentialAdminError;
use nessa_gateway_frame::Refused;
use nessa_product_values::ErrorCode;
use nessa_protocol::product::methods::{
    CredentialIssueError, CredentialIssueWindowError, CredentialListError, CredentialRevokeError,
};

pub(super) trait FromCredentials: ErrorCode + Sized {
    const UNAVAILABLE: Self;

    fn refused(error: CredentialAdminError) -> Option<Self>;

    fn asked(error: CredentialAdminError) -> Refused<Self> {
        Self::refused(error).map_or(Refused::Unknown(Self::UNAVAILABLE), Refused::Because)
    }
}

macro_rules! from_credentials {
    ($($error:ident { $($from:ident => $code:ident),* })*) => {$(
        impl FromCredentials for $error {
            const UNAVAILABLE: Self = Self::CredentialStoreUnavailable;

            fn refused(error: CredentialAdminError) -> Option<Self> {
                match error {
                    $(CredentialAdminError::$from => Some(Self::$code),)*
                    _ => None,
                }
            }
        }
    )*};
}

from_credentials! {
    CredentialIssueError {
        Conflict => CredentialConflict,
        OriginRecoveryRequired => CredentialConflict,
        Capacity => CredentialCapacity,
        NotFound => CredentialNotFound,
        NameRequired => DisplayNameRequired
    }
    CredentialIssueWindowError {
        Conflict => CredentialConflict,
        OriginRecoveryRequired => CredentialConflict,
        Capacity => CredentialCapacity,
        NotFound => CredentialNotFound
    }
    CredentialListError {}
    CredentialRevokeError {
        Conflict => CredentialConflict,
        OriginRecoveryRequired => CredentialConflict,
        Capacity => CredentialCapacity,
        NotFound => CredentialNotFound
    }
}
