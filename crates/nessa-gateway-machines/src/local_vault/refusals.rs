use nessa_contract_machines::methods::{
    VaultChangePassphraseError, VaultConfirmRecoveryCodeError, VaultLockError,
    VaultMakeRecoveryCodeError, VaultSetupError, VaultStatusError, VaultUnlockError,
    VaultUnlockWithRecoveryCodeError,
};
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_vault::domain::{ChangePublication, Failure};

use super::moved::Change;
use crate::refusing::already_changed;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct NotDone {
    why: Failure,
    may_have_changed: bool,
}

impl NotDone {
    pub(super) fn nothing(why: Failure) -> Self {
        Self {
            why,
            may_have_changed: false,
        }
    }

    pub(super) fn unknown(why: Failure) -> Self {
        Self {
            why,
            may_have_changed: true,
        }
    }

    pub(super) fn by_the_vault(why: Failure) -> Self {
        match why {
            Failure::AuditUnavailable
            | Failure::Unavailable
            | Failure::InvalidEntry
            | Failure::RecoveryCodeNotConfirmed => Self::unknown(why),
            _ => Self::nothing(why),
        }
    }

    pub(super) fn by_setup(why: Failure) -> Self {
        match why {
            Failure::Locked | Failure::SessionClosed | Failure::SessionOwned => Self::unknown(why),
            _ => Self::by_the_vault(why),
        }
    }
}

macro_rules! from_failure {
    ($($error:ident { $($failure:ident => $code:ident)* } never { $($never:ident)* })*) => {$(
        impl From<NotDone> for Refused<$error> {
            fn from(not_done: NotDone) -> Self {
                let refused = match not_done.why {
                    $(Failure::$failure => Self::Because($error::$code),)*
                    Failure::Unavailable | Failure::InvalidEntry => {
                        Self::Because($error::VaultUnavailable)
                    }
                    $(Failure::$never => {
                        return Self::UnknownShared(SharedRefusal::Unavailable)
                    })*
                };
                if not_done.may_have_changed {
                    already_changed(refused)
                } else {
                    refused
                }
            }
        }
    )*};
}

from_failure! {
    VaultStatusError {} never {
        Locked PassphrasePolicy WrongPassphrase Busy Cooldown SessionClosed SessionOwned
        AlreadyConfigured Capacity AuditUnavailable MigrationUnavailable DeviceKeyMissing
        DeviceKeyUnavailable RecoveryCodeNeeded RecoveryCodeMistyped WrongRecoveryCode
        RecoveryCodeNotConfirmed PasswordChangeNeeded
    }
    VaultSetupError {
        Locked => VaultLocked
        PassphrasePolicy => VaultPassphrasePolicy
        Busy => VaultBusy
        SessionClosed => VaultSessionClosed
        SessionOwned => VaultSessionOwned
        AlreadyConfigured => VaultAlreadyConfigured
        Capacity => VaultCapacity
        AuditUnavailable => VaultAuditUnavailable
        MigrationUnavailable => VaultMigrationUnavailable
        DeviceKeyUnavailable => VaultDeviceKeyUnavailable
        RecoveryCodeNeeded => VaultRecoveryCodeNeeded
    } never {
        WrongPassphrase Cooldown DeviceKeyMissing RecoveryCodeMistyped WrongRecoveryCode
        RecoveryCodeNotConfirmed PasswordChangeNeeded
    }
    VaultUnlockError {
        Locked => VaultLocked
        PassphrasePolicy => VaultPassphrasePolicy
        WrongPassphrase => VaultWrongPassphrase
        Busy => VaultBusy
        Cooldown => VaultCooldown
        SessionClosed => VaultSessionClosed
        SessionOwned => VaultSessionOwned
        AuditUnavailable => VaultAuditUnavailable
        MigrationUnavailable => VaultMigrationUnavailable
        DeviceKeyMissing => VaultDeviceKeyMissing
        DeviceKeyUnavailable => VaultDeviceKeyUnavailable
    } never {
        AlreadyConfigured Capacity RecoveryCodeNeeded RecoveryCodeMistyped WrongRecoveryCode
        RecoveryCodeNotConfirmed PasswordChangeNeeded
    }
    VaultUnlockWithRecoveryCodeError {
        Locked => VaultLocked
        Busy => VaultBusy
        SessionClosed => VaultSessionClosed
        SessionOwned => VaultSessionOwned
        AuditUnavailable => VaultAuditUnavailable
        RecoveryCodeMistyped => VaultRecoveryCodeInvalid
        WrongRecoveryCode => VaultWrongRecoveryCode
    } never {
        PassphrasePolicy WrongPassphrase Cooldown AlreadyConfigured Capacity
        MigrationUnavailable DeviceKeyMissing DeviceKeyUnavailable RecoveryCodeNeeded
        RecoveryCodeNotConfirmed PasswordChangeNeeded
    }
    VaultMakeRecoveryCodeError {
        Locked => VaultLocked
        SessionClosed => VaultSessionClosed
        SessionOwned => VaultSessionOwned
        AuditUnavailable => VaultAuditUnavailable
        PasswordChangeNeeded => VaultPasswordChangeNeeded
    } never {
        PassphrasePolicy WrongPassphrase Busy Cooldown AlreadyConfigured Capacity
        MigrationUnavailable DeviceKeyMissing DeviceKeyUnavailable RecoveryCodeNeeded
        RecoveryCodeMistyped WrongRecoveryCode RecoveryCodeNotConfirmed
    }
    VaultConfirmRecoveryCodeError {
        Locked => VaultLocked
        Busy => VaultBusy
        SessionClosed => VaultSessionClosed
        SessionOwned => VaultSessionOwned
        Capacity => VaultCapacity
        AuditUnavailable => VaultAuditUnavailable
        RecoveryCodeNeeded => VaultRecoveryCodeNeeded
        RecoveryCodeMistyped => VaultRecoveryCodeInvalid
        WrongRecoveryCode => VaultWrongRecoveryCode
        RecoveryCodeNotConfirmed => VaultRecoveryCodeNotConfirmed
        PasswordChangeNeeded => VaultPasswordChangeNeeded
    } never {
        PassphrasePolicy WrongPassphrase Cooldown AlreadyConfigured MigrationUnavailable
        DeviceKeyMissing DeviceKeyUnavailable
    }
    VaultChangePassphraseError {
        Locked => VaultLocked
        PassphrasePolicy => VaultPassphrasePolicy
        Busy => VaultBusy
        SessionClosed => VaultSessionClosed
        SessionOwned => VaultSessionOwned
        AuditUnavailable => VaultAuditUnavailable
        DeviceKeyUnavailable => VaultDeviceKeyUnavailable
        RecoveryCodeNeeded => VaultRecoveryCodeNeeded
    } never {
        WrongPassphrase Cooldown AlreadyConfigured Capacity MigrationUnavailable
        DeviceKeyMissing RecoveryCodeMistyped WrongRecoveryCode RecoveryCodeNotConfirmed
        PasswordChangeNeeded
    }
    VaultLockError {
        SessionClosed => VaultSessionClosed
        SessionOwned => VaultSessionOwned
        AuditUnavailable => VaultAuditUnavailable
    } never {
        Locked PassphrasePolicy WrongPassphrase Busy Cooldown AlreadyConfigured Capacity
        MigrationUnavailable DeviceKeyMissing DeviceKeyUnavailable RecoveryCodeNeeded
        RecoveryCodeMistyped WrongRecoveryCode RecoveryCodeNotConfirmed PasswordChangeNeeded
    }
}

pub(super) fn change_refused(
    change: Change,
    cleanup_failed: bool,
) -> Option<Refused<VaultChangePassphraseError>> {
    use VaultChangePassphraseError as Error;
    let (publication, unrecorded) = match change {
        Change::Refused(why) => return Some(NotDone::nothing(why).into()),
        Change::Broke => (
            ChangePublication::Uncertain(Failure::Unavailable),
            cleanup_failed,
        ),
        Change::Admitted(receipt) => (
            receipt.publication(),
            receipt.audit_failed() || cleanup_failed,
        ),
    };
    let refused = match (publication, unrecorded) {
        (ChangePublication::Committed, false) => return None,
        (ChangePublication::Committed, true) => Error::VaultChangedAuditUnavailable,
        (ChangePublication::Unchanged(_), false) => Error::VaultChangeUnchanged,
        (ChangePublication::Unchanged(_), true) => Error::VaultChangeUnchangedAuditUnavailable,
        (ChangePublication::Uncertain(_), false) => Error::VaultChangeNotConfirmed,
        (ChangePublication::Uncertain(_), true) => Error::VaultChangeNotConfirmedAuditUnavailable,
    };
    Some(match publication {
        ChangePublication::Unchanged(_) => Refused::Because(refused),
        _ => Refused::Unknown(refused),
    })
}
