use nessa_gateway_frame::Refused;
use nessa_installed_apps::application::{reason, AppsError};
use nessa_installed_apps::transfer::TransferError;
use nessa_product_values::ErrorCode;
use nessa_protocol::product::methods::{
    AppsApproveVersionError, AppsBlockSourceError, AppsCatalogueError, AppsCatalogueReadError,
    AppsInstallError, AppsInstalledError, AppsIssueCredentialError, AppsPermissionsError,
    AppsReadError, AppsReviewError, AppsRevokeCredentialsError, AppsSetMountedError,
    AppsSetPermissionError, AppsStarterError, AppsStopError, AppsTransferBeginError,
    AppsTransferReadError, AppsTransferWriteError, AppsUninstallError, AppsUpdateError,
};

use super::malformed;

pub(super) trait Told: ErrorCode + Sized {
    const NOT_CONFIGURED: Self;
}

pub(super) trait FromApps: Told {
    const UNAVAILABLE: Self;

    fn told(error: AppsError) -> Option<Self>;
}

pub(super) trait FromTransfer: Told {
    fn told(error: TransferError) -> Option<Self>;
}

fn said<E: FromApps>(error: AppsError) -> E {
    E::told(error).unwrap_or_else(|| {
        tracing::warn!(
            reason = reason(error),
            "an apps method was refused for a reason it does not list"
        );
        E::UNAVAILABLE
    })
}

pub(super) fn unread<E: FromApps>(error: AppsError) -> Refused<E> {
    Refused::Because(said(error))
}

pub(super) fn half_done<E: FromApps>(error: AppsError) -> Refused<E> {
    Refused::Unknown(said(error))
}

pub(super) fn unchanged<E: FromApps>(error: AppsError) -> Refused<E> {
    match error {
        AppsError::PackageInvalid
        | AppsError::PackageTooLarge
        | AppsError::ReviewStale
        | AppsError::AlreadyInstalled
        | AppsError::LimitReached
        | AppsError::NotInstalled
        | AppsError::RequestsNothing
        | AppsError::Blocked
        | AppsError::TeamRulesFull
        | AppsError::SourceMissing
        | AppsError::RequestConflict
        | AppsError::PermissionNotRequested => unread(error),
        AppsError::StorageUnavailable
        | AppsError::AuditUnavailable
        | AppsError::CredentialConflict
        | AppsError::CredentialsUnavailable
        | AppsError::ConversationsUnavailable => half_done(error),
    }
}

pub(super) fn not_held<E: FromTransfer>(error: TransferError) -> Refused<E> {
    E::told(error).map_or_else(malformed, Refused::Because)
}

macro_rules! told {
    ($($error:ident or $unavailable:ident { $($why:ident => $code:ident)* })*) => {$(
        impl Told for $error {
            const NOT_CONFIGURED: Self = Self::AppsNotConfigured;
        }

        impl FromApps for $error {
            const UNAVAILABLE: Self = Self::$unavailable;

            fn told(error: AppsError) -> Option<Self> {
                match error {
                    $(AppsError::$why => Some(Self::$code),)*
                    _ => None,
                }
            }
        }
    )*};
}

told! {
    AppsStarterError or AppsStorageUnavailable {
        PackageInvalid => AppPackageInvalid
        PackageTooLarge => AppPackageTooLarge
        StorageUnavailable => AppsStorageUnavailable
    }
    AppsReviewError or AppsStorageUnavailable {
        PackageInvalid => AppPackageInvalid
        PackageTooLarge => AppPackageTooLarge
        StorageUnavailable => AppsStorageUnavailable
    }
    AppsReadError or AppsStorageUnavailable {
        PackageInvalid => AppPackageInvalid
        PackageTooLarge => AppPackageTooLarge
        NotInstalled => AppNotInstalled
        StorageUnavailable => AppsStorageUnavailable
    }
    AppsCatalogueError or AppsStorageUnavailable {
        StorageUnavailable => AppsStorageUnavailable
    }
    AppsCatalogueReadError or AppsStorageUnavailable {
        PackageInvalid => AppPackageInvalid
        PackageTooLarge => AppPackageTooLarge
        NotInstalled => AppNotInstalled
        StorageUnavailable => AppsStorageUnavailable
    }
    AppsInstalledError or AppsStorageUnavailable {
        StorageUnavailable => AppsStorageUnavailable
    }
    AppsInstallError or AppsStorageUnavailable {
        PackageInvalid => AppPackageInvalid
        PackageTooLarge => AppPackageTooLarge
        ReviewStale => AppReviewStale
        Blocked => AppBlocked
        AlreadyInstalled => AppAlreadyInstalled
        LimitReached => AppsLimitReached
        NotInstalled => AppNotInstalled
        StorageUnavailable => AppsStorageUnavailable
        AuditUnavailable => AppsAuditUnavailable
        CredentialsUnavailable => AppCredentialsUnavailable
        ConversationsUnavailable => AppConversationsUnavailable
    }
    AppsUpdateError or AppsStorageUnavailable {
        PackageInvalid => AppPackageInvalid
        PackageTooLarge => AppPackageTooLarge
        ReviewStale => AppReviewStale
        Blocked => AppBlocked
        LimitReached => AppsLimitReached
        NotInstalled => AppNotInstalled
        StorageUnavailable => AppsStorageUnavailable
        AuditUnavailable => AppsAuditUnavailable
        CredentialConflict => AppCredentialConflict
        CredentialsUnavailable => AppCredentialsUnavailable
        ConversationsUnavailable => AppConversationsUnavailable
    }
    AppsUninstallError or AppsStorageUnavailable {
        NotInstalled => AppNotInstalled
        StorageUnavailable => AppsStorageUnavailable
        AuditUnavailable => AppsAuditUnavailable
        CredentialConflict => AppCredentialConflict
        CredentialsUnavailable => AppCredentialsUnavailable
        ConversationsUnavailable => AppConversationsUnavailable
    }
    AppsApproveVersionError or AppsStorageUnavailable {
        PackageInvalid => AppPackageInvalid
        PackageTooLarge => AppPackageTooLarge
        ReviewStale => AppReviewStale
        SourceMissing => AppSourceMissing
        TeamRulesFull => AppTeamRulesFull
        StorageUnavailable => AppsStorageUnavailable
        AuditUnavailable => AppsAuditUnavailable
    }
    AppsBlockSourceError or AppsStorageUnavailable {
        RequestConflict => AppRequestConflict
        TeamRulesFull => AppTeamRulesFull
        StorageUnavailable => AppsStorageUnavailable
        AuditUnavailable => AppsAuditUnavailable
        CredentialConflict => AppCredentialConflict
        CredentialsUnavailable => AppCredentialsUnavailable
        ConversationsUnavailable => AppConversationsUnavailable
    }
    AppsSetMountedError or AppsStorageUnavailable {
        NotInstalled => AppNotInstalled
        StorageUnavailable => AppsStorageUnavailable
        AuditUnavailable => AppsAuditUnavailable
    }
    AppsPermissionsError or AppsStorageUnavailable {
        NotInstalled => AppNotInstalled
        StorageUnavailable => AppsStorageUnavailable
    }
    AppsSetPermissionError or AppsStorageUnavailable {
        NotInstalled => AppNotInstalled
        PermissionNotRequested => AppPermissionNotRequested
        StorageUnavailable => AppsStorageUnavailable
        AuditUnavailable => AppsAuditUnavailable
        CredentialConflict => AppCredentialConflict
        CredentialsUnavailable => AppCredentialsUnavailable
        ConversationsUnavailable => AppConversationsUnavailable
    }
    AppsIssueCredentialError or AppsStorageUnavailable {
        NotInstalled => AppNotInstalled
        Blocked => AppBlocked
        ReviewStale => AppReviewStale
        RequestsNothing => AppRequestsNothing
        StorageUnavailable => AppsStorageUnavailable
        AuditUnavailable => AppsAuditUnavailable
        CredentialConflict => AppCredentialConflict
        CredentialsUnavailable => AppCredentialsUnavailable
        ConversationsUnavailable => AppConversationsUnavailable
    }
    AppsRevokeCredentialsError or AppCredentialsUnavailable {
        AuditUnavailable => AppsAuditUnavailable
        CredentialConflict => AppCredentialConflict
        CredentialsUnavailable => AppCredentialsUnavailable
        ConversationsUnavailable => AppConversationsUnavailable
    }
    AppsStopError or AppsStorageUnavailable {
        NotInstalled => AppNotInstalled
        StorageUnavailable => AppsStorageUnavailable
        AuditUnavailable => AppsAuditUnavailable
        CredentialsUnavailable => AppCredentialsUnavailable
        ConversationsUnavailable => AppConversationsUnavailable
    }
}

macro_rules! held {
    ($($error:ident { $($why:ident => $code:ident)* })*) => {$(
        impl FromTransfer for $error {
            fn told(error: TransferError) -> Option<Self> {
                match error {
                    $(TransferError::$why => Some(Self::$code),)*
                    _ => None,
                }
            }
        }
    )*};
}

held! {
    AppsStarterError {
        NotFound => AppTransferNotFound
        Capacity => AppTransferCapacity
        TooLarge => AppPackageTooLarge
    }
    AppsReadError {
        NotFound => AppTransferCapacity
        Capacity => AppTransferCapacity
        TooLarge => AppPackageTooLarge
    }
    AppsCatalogueReadError {
        NotFound => AppTransferCapacity
        Capacity => AppTransferCapacity
        TooLarge => AppPackageTooLarge
    }
    AppsReviewError { NotFound => AppTransferNotFound }
    AppsInstallError { NotFound => AppTransferNotFound }
    AppsUpdateError { NotFound => AppTransferNotFound }
    AppsApproveVersionError { NotFound => AppTransferNotFound }
    AppsTransferBeginError {
        NotFound => AppTransferCapacity
        Capacity => AppTransferCapacity
        TooLarge => AppPackageTooLarge
    }
    AppsTransferWriteError {
        NotFound => AppTransferNotFound
        Mismatch => AppTransferMismatch
    }
    AppsTransferReadError { NotFound => AppTransferNotFound }
}

macro_rules! only_transfers {
    ($($error:ident)*) => {$(
        impl Told for $error {
            const NOT_CONFIGURED: Self = Self::AppsNotConfigured;
        }
    )*};
}

only_transfers! {
    AppsTransferBeginError
    AppsTransferWriteError
    AppsTransferReadError
}
