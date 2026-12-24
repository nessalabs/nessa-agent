use nessa_contract_work::methods::{
    PluginsBeginTransferError, PluginsCreateStarterError, PluginsGetCatalogPackageError,
    PluginsGetPackageError, PluginsGetPermissionsError, PluginsInstallError,
    PluginsIssueCredentialError, PluginsListCatalogError, PluginsListError,
    PluginsReadTransferError, PluginsReviewError, PluginsRevokeCredentialsError,
    PluginsSetPermissionError, PluginsSetPinnedError, PluginsSetSourceBlockedError,
    PluginsSetVersionApprovedError, PluginsStopSessionsError, PluginsUninstallError,
    PluginsUpdateError, PluginsWriteTransferError,
};
use nessa_gateway_frame::{reason, Reason, Refused};
use nessa_installed_apps::application::{reason as why, AppsError};
use nessa_installed_apps::transfer::TransferError;
use nessa_product_values::ErrorCode;

use super::malformed;

pub(super) trait FromApps: ErrorCode + Sized {
    const UNAVAILABLE: Reason<Self>;

    fn told(error: AppsError) -> Option<Reason<Self>>;
}

pub(super) trait FromTransfer: ErrorCode + Sized {
    fn told(error: TransferError) -> Option<Reason<Self>>;
}

fn said<E: FromApps>(error: AppsError) -> Reason<E> {
    E::told(error).unwrap_or_else(|| {
        tracing::warn!(
            reason = why(error),
            "an apps method was refused for a reason it does not list"
        );
        E::UNAVAILABLE
    })
}

pub(super) fn unread<E: FromApps>(error: AppsError) -> Refused<E> {
    Refused::nothing_done(said(error))
}

pub(super) fn half_done<E: FromApps>(error: AppsError) -> Refused<E> {
    Refused::maybe_done(said(error))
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
    E::told(error).map_or_else(malformed, Refused::nothing_done)
}

macro_rules! told {
    ($($error:ident or $unavailable:ident { $($why:ident => $code:ident)* })*) => {$(
        impl FromApps for $error {
            const UNAVAILABLE: Reason<Self> = reason!(Self, $unavailable);

            fn told(error: AppsError) -> Option<Reason<Self>> {
                match error {
                    $(AppsError::$why => Some(reason!(Self, $code)),)*
                    _ => None,
                }
            }
        }
    )*};
}

told! {
    PluginsCreateStarterError or Unavailable {
        PackageInvalid => PluginPackageInvalid
        PackageTooLarge => PluginPackageTooLarge
        StorageUnavailable => Unavailable
    }
    PluginsReviewError or Unavailable {
        PackageInvalid => PluginPackageInvalid
        PackageTooLarge => PluginPackageTooLarge
        StorageUnavailable => Unavailable
    }
    PluginsGetPackageError or Unavailable {
        PackageInvalid => PluginPackageInvalid
        PackageTooLarge => PluginPackageTooLarge
        NotInstalled => PluginNotInstalled
        StorageUnavailable => Unavailable
    }
    PluginsListCatalogError or Unavailable {
        StorageUnavailable => Unavailable
    }
    PluginsGetCatalogPackageError or Unavailable {
        PackageInvalid => PluginPackageInvalid
        PackageTooLarge => PluginPackageTooLarge
        NotInstalled => PluginNotInstalled
        StorageUnavailable => Unavailable
    }
    PluginsListError or Unavailable {
        StorageUnavailable => Unavailable
    }
    PluginsInstallError or Unavailable {
        PackageInvalid => PluginPackageInvalid
        PackageTooLarge => PluginPackageTooLarge
        ReviewStale => PluginReviewStale
        Blocked => PluginBlocked
        AlreadyInstalled => PluginExists
        LimitReached => PluginLimitReached
        NotInstalled => PluginNotInstalled
        StorageUnavailable => Unavailable
        AuditUnavailable => AuditUnavailable
        CredentialsUnavailable => Unavailable
        ConversationsUnavailable => Unavailable
    }
    PluginsUpdateError or Unavailable {
        PackageInvalid => PluginPackageInvalid
        PackageTooLarge => PluginPackageTooLarge
        ReviewStale => PluginReviewStale
        Blocked => PluginBlocked
        LimitReached => PluginLimitReached
        NotInstalled => PluginNotInstalled
        StorageUnavailable => Unavailable
        AuditUnavailable => AuditUnavailable
        CredentialConflict => PluginCredentialConflict
        CredentialsUnavailable => Unavailable
        ConversationsUnavailable => Unavailable
    }
    PluginsUninstallError or Unavailable {
        NotInstalled => PluginNotInstalled
        StorageUnavailable => Unavailable
        AuditUnavailable => AuditUnavailable
        CredentialConflict => PluginCredentialConflict
        CredentialsUnavailable => Unavailable
        ConversationsUnavailable => Unavailable
    }
    PluginsSetVersionApprovedError or Unavailable {
        PackageInvalid => PluginPackageInvalid
        PackageTooLarge => PluginPackageTooLarge
        ReviewStale => PluginReviewStale
        SourceMissing => PluginSourceMissing
        TeamRulesFull => PluginRuleLimitReached
        StorageUnavailable => Unavailable
        AuditUnavailable => AuditUnavailable
    }
    PluginsSetSourceBlockedError or Unavailable {
        RequestConflict => RequestReused
        TeamRulesFull => PluginRuleLimitReached
        StorageUnavailable => Unavailable
        AuditUnavailable => AuditUnavailable
        CredentialConflict => PluginCredentialConflict
        CredentialsUnavailable => Unavailable
        ConversationsUnavailable => Unavailable
    }
    PluginsSetPinnedError or Unavailable {
        NotInstalled => PluginNotInstalled
        StorageUnavailable => Unavailable
        AuditUnavailable => AuditUnavailable
    }
    PluginsGetPermissionsError or Unavailable {
        NotInstalled => PluginNotInstalled
        StorageUnavailable => Unavailable
    }
    PluginsSetPermissionError or Unavailable {
        NotInstalled => PluginNotInstalled
        PermissionNotRequested => PluginPermissionNotRequested
        StorageUnavailable => Unavailable
        AuditUnavailable => AuditUnavailable
        CredentialConflict => PluginCredentialConflict
        CredentialsUnavailable => Unavailable
        ConversationsUnavailable => Unavailable
    }
    PluginsIssueCredentialError or Unavailable {
        NotInstalled => PluginNotInstalled
        Blocked => PluginBlocked
        ReviewStale => PluginReviewStale
        RequestsNothing => PluginRequestsNothing
        StorageUnavailable => Unavailable
        AuditUnavailable => AuditUnavailable
        CredentialConflict => PluginCredentialConflict
        CredentialsUnavailable => Unavailable
        ConversationsUnavailable => Unavailable
    }
    PluginsRevokeCredentialsError or Unavailable {
        AuditUnavailable => AuditUnavailable
        CredentialConflict => PluginCredentialConflict
        CredentialsUnavailable => Unavailable
        ConversationsUnavailable => Unavailable
    }
    PluginsStopSessionsError or Unavailable {
        NotInstalled => PluginNotInstalled
        StorageUnavailable => Unavailable
        AuditUnavailable => AuditUnavailable
        CredentialsUnavailable => Unavailable
        ConversationsUnavailable => Unavailable
    }
}

macro_rules! held {
    ($($error:ident { $($why:ident => $code:ident)* })*) => {$(
        impl FromTransfer for $error {
            fn told(error: TransferError) -> Option<Reason<Self>> {
                match error {
                    $(TransferError::$why => Some(reason!(Self, $code)),)*
                    _ => None,
                }
            }
        }
    )*};
}

held! {
    PluginsCreateStarterError {
        NotFound => PluginTransferNotFound
        Capacity => PluginTransferLimitReached
        TooLarge => PluginPackageTooLarge
    }
    PluginsGetPackageError {
        NotFound => PluginTransferLimitReached
        Capacity => PluginTransferLimitReached
        TooLarge => PluginPackageTooLarge
    }
    PluginsGetCatalogPackageError {
        NotFound => PluginTransferLimitReached
        Capacity => PluginTransferLimitReached
        TooLarge => PluginPackageTooLarge
    }
    PluginsReviewError { NotFound => PluginTransferNotFound }
    PluginsInstallError { NotFound => PluginTransferNotFound }
    PluginsUpdateError { NotFound => PluginTransferNotFound }
    PluginsSetVersionApprovedError { NotFound => PluginTransferNotFound }
    PluginsBeginTransferError {
        NotFound => PluginTransferLimitReached
        Capacity => PluginTransferLimitReached
        TooLarge => PluginPackageTooLarge
    }
    PluginsWriteTransferError {
        NotFound => PluginTransferNotFound
        Mismatch => PluginTransferMismatch
    }
    PluginsReadTransferError { NotFound => PluginTransferNotFound }
}
