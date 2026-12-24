use nessa_contract_machines::methods::{
    CloudBoxesCreateError, CloudBoxesDeleteError, CloudBoxesEnsureError, CloudBoxesListError,
    CloudBoxesRemoveError, CloudBoxesRenameError, CloudBoxesSleepError, CloudBoxesWakeError,
};
use nessa_contract_machines::shapes::CloudBoxErrorCode;
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use workspace_sdk::domain::machines::{MachineError, RefusalCause};

use crate::refusing::already_changed;
use crate::workspaces::domain::CloudBoxError;

macro_rules! from_box_error {
    ($($error:ident { $($code:ident)* } never { $($never:ident)* })*) => {$(
        impl From<CloudBoxError> for Refused<$error> {
            fn from(error: CloudBoxError) -> Self {
                let refused = match code(&error) {
                    $(CloudBoxErrorCode::$code => Self::Because($error::$code),)*
                    $(CloudBoxErrorCode::$never => {
                        return Self::UnknownShared(SharedRefusal::Unavailable)
                    })*
                    CloudBoxErrorCode::InvalidRequest => Self::Shared(SharedRefusal::InvalidRequest),
                };
                if error.changed_nothing() {
                    refused
                } else {
                    already_changed(refused)
                }
            }
        }
    )*};
}

from_box_error! {
    CloudBoxesListError {
        CloudBoxStorageUnavailable
    } never {
        VaultLocked CloudNotConfigured CloudBoxNotFound CloudBoxAlreadyExists
        CloudBoxNotActive CloudBoxActiveWork CloudBoxInUse CloudBoxStopping
        CloudBoxStillRunning CloudBoxBeingRemoved CloudBoxOnAnotherAccount
        CloudBoxOnThisAccount CloudBoxNotOffered CloudBoxNotRunning CloudBoxHeld
        CloudBoxSignInRefused CloudBoxNoFunds CloudBoxAccountNotReady CloudBoxNoClearAnswer
        CloudBoxSeveralMachines CloudBoxStillBeingSetUp CloudBoxAdmissionRefused
        CloudBoxMachineGone CloudBoxAnotherMachine CloudBoxLostItsLabel CloudBoxImageMissing
        CloudBoxBootstrapFailed
    }
    CloudBoxesCreateError {
        VaultLocked CloudNotConfigured CloudBoxNotFound CloudBoxAlreadyExists
        CloudBoxNotActive CloudBoxStopping CloudBoxBeingRemoved CloudBoxOnAnotherAccount
        CloudBoxNotOffered CloudBoxNotRunning CloudBoxHeld CloudBoxSignInRefused
        CloudBoxNoFunds CloudBoxAccountNotReady CloudBoxNoClearAnswer
        CloudBoxSeveralMachines CloudBoxStillBeingSetUp CloudBoxAdmissionRefused
        CloudBoxMachineGone CloudBoxAnotherMachine CloudBoxLostItsLabel CloudBoxImageMissing
        CloudBoxBootstrapFailed CloudBoxStorageUnavailable
    } never {
        CloudBoxActiveWork CloudBoxInUse CloudBoxStillRunning CloudBoxOnThisAccount
    }
    CloudBoxesEnsureError {
        VaultLocked CloudNotConfigured CloudBoxNotActive CloudBoxStopping
        CloudBoxBeingRemoved CloudBoxOnAnotherAccount CloudBoxNotOffered CloudBoxNotRunning
        CloudBoxHeld CloudBoxSignInRefused CloudBoxNoFunds CloudBoxAccountNotReady
        CloudBoxNoClearAnswer CloudBoxSeveralMachines CloudBoxStillBeingSetUp
        CloudBoxAdmissionRefused CloudBoxMachineGone CloudBoxAnotherMachine
        CloudBoxLostItsLabel CloudBoxImageMissing CloudBoxBootstrapFailed
        CloudBoxStorageUnavailable
    } never {
        CloudBoxNotFound CloudBoxAlreadyExists CloudBoxActiveWork CloudBoxInUse
        CloudBoxStillRunning CloudBoxOnThisAccount
    }
    CloudBoxesWakeError {
        VaultLocked CloudNotConfigured CloudBoxNotFound CloudBoxNotActive CloudBoxStopping
        CloudBoxBeingRemoved CloudBoxOnAnotherAccount CloudBoxNotOffered CloudBoxNotRunning
        CloudBoxHeld CloudBoxSignInRefused CloudBoxNoFunds CloudBoxAccountNotReady
        CloudBoxNoClearAnswer CloudBoxSeveralMachines CloudBoxStillBeingSetUp
        CloudBoxAdmissionRefused CloudBoxMachineGone CloudBoxAnotherMachine
        CloudBoxLostItsLabel CloudBoxBootstrapFailed CloudBoxStorageUnavailable
    } never {
        CloudBoxAlreadyExists CloudBoxActiveWork CloudBoxInUse CloudBoxStillRunning
        CloudBoxOnThisAccount CloudBoxImageMissing
    }
    CloudBoxesSleepError {
        VaultLocked CloudNotConfigured CloudBoxNotFound CloudBoxNotActive CloudBoxActiveWork
        CloudBoxStopping CloudBoxStillRunning CloudBoxBeingRemoved CloudBoxOnAnotherAccount
        CloudBoxNotOffered CloudBoxNotRunning CloudBoxHeld CloudBoxSignInRefused
        CloudBoxNoFunds CloudBoxAccountNotReady CloudBoxNoClearAnswer
        CloudBoxSeveralMachines CloudBoxMachineGone CloudBoxBootstrapFailed
        CloudBoxStorageUnavailable
    } never {
        CloudBoxAlreadyExists CloudBoxInUse CloudBoxOnThisAccount CloudBoxStillBeingSetUp
        CloudBoxAdmissionRefused CloudBoxAnotherMachine CloudBoxLostItsLabel
        CloudBoxImageMissing
    }
    CloudBoxesRenameError {
        CloudBoxNotFound CloudBoxBeingRemoved CloudBoxStorageUnavailable
    } never {
        VaultLocked CloudNotConfigured CloudBoxAlreadyExists CloudBoxNotActive
        CloudBoxActiveWork CloudBoxInUse CloudBoxStopping CloudBoxStillRunning
        CloudBoxOnAnotherAccount CloudBoxOnThisAccount CloudBoxNotOffered CloudBoxNotRunning
        CloudBoxHeld CloudBoxSignInRefused CloudBoxNoFunds CloudBoxAccountNotReady
        CloudBoxNoClearAnswer CloudBoxSeveralMachines CloudBoxStillBeingSetUp
        CloudBoxAdmissionRefused CloudBoxMachineGone CloudBoxAnotherMachine
        CloudBoxLostItsLabel CloudBoxImageMissing CloudBoxBootstrapFailed
    }
    CloudBoxesDeleteError {
        VaultLocked CloudNotConfigured CloudBoxNotFound CloudBoxNotActive CloudBoxInUse
        CloudBoxBeingRemoved CloudBoxOnAnotherAccount CloudBoxNotOffered CloudBoxHeld
        CloudBoxSignInRefused CloudBoxNoFunds CloudBoxAccountNotReady CloudBoxNoClearAnswer
        CloudBoxSeveralMachines CloudBoxMachineGone CloudBoxStorageUnavailable
    } never {
        CloudBoxAlreadyExists CloudBoxActiveWork CloudBoxStopping CloudBoxStillRunning
        CloudBoxOnThisAccount CloudBoxNotRunning CloudBoxStillBeingSetUp
        CloudBoxAdmissionRefused CloudBoxAnotherMachine CloudBoxLostItsLabel
        CloudBoxImageMissing CloudBoxBootstrapFailed
    }
    CloudBoxesRemoveError {
        VaultLocked CloudBoxNotFound CloudBoxNotActive CloudBoxInUse CloudBoxOnThisAccount
        CloudBoxNotOffered CloudBoxHeld CloudBoxSignInRefused CloudBoxNoFunds CloudBoxAccountNotReady
        CloudBoxNoClearAnswer CloudBoxStorageUnavailable
    } never {
        CloudNotConfigured CloudBoxAlreadyExists CloudBoxActiveWork CloudBoxStopping
        CloudBoxStillRunning CloudBoxBeingRemoved CloudBoxOnAnotherAccount
        CloudBoxNotRunning CloudBoxSeveralMachines
        CloudBoxStillBeingSetUp CloudBoxAdmissionRefused CloudBoxMachineGone
        CloudBoxAnotherMachine CloudBoxLostItsLabel CloudBoxImageMissing
        CloudBoxBootstrapFailed
    }
}

fn code(error: &CloudBoxError) -> CloudBoxErrorCode {
    match error {
        CloudBoxError::InvalidName | CloudBoxError::InvalidId | CloudBoxError::InvalidUrl => {
            CloudBoxErrorCode::InvalidRequest
        }
        CloudBoxError::VaultLocked => CloudBoxErrorCode::VaultLocked,
        CloudBoxError::AccountDisconnected => CloudBoxErrorCode::CloudNotConfigured,
        CloudBoxError::OnAnotherAccount => CloudBoxErrorCode::CloudBoxOnAnotherAccount,
        CloudBoxError::OnThisAccount => CloudBoxErrorCode::CloudBoxOnThisAccount,
        CloudBoxError::NotFound => CloudBoxErrorCode::CloudBoxNotFound,
        CloudBoxError::AlreadyExists => CloudBoxErrorCode::CloudBoxAlreadyExists,
        CloudBoxError::NotActive => CloudBoxErrorCode::CloudBoxNotActive,
        CloudBoxError::BeingRemoved => CloudBoxErrorCode::CloudBoxBeingRemoved,
        CloudBoxError::ActiveWorkInFlight => CloudBoxErrorCode::CloudBoxActiveWork,
        CloudBoxError::InUse => CloudBoxErrorCode::CloudBoxInUse,
        CloudBoxError::StopUnsettled => CloudBoxErrorCode::CloudBoxStopping,
        CloudBoxError::StillRunning => CloudBoxErrorCode::CloudBoxStillRunning,
        CloudBoxError::ImageMissing => CloudBoxErrorCode::CloudBoxImageMissing,
        CloudBoxError::MachineGone => CloudBoxErrorCode::CloudBoxMachineGone,
        CloudBoxError::AnotherMachine => CloudBoxErrorCode::CloudBoxAnotherMachine,
        CloudBoxError::LostItsLabel => CloudBoxErrorCode::CloudBoxLostItsLabel,
        CloudBoxError::Machine(error) => machine_code(error),
        CloudBoxError::SetupFailed(_) => CloudBoxErrorCode::CloudBoxBootstrapFailed,
        CloudBoxError::RecordUnavailable(_) | CloudBoxError::AuditDeliveryFailed { .. } => {
            CloudBoxErrorCode::CloudBoxStorageUnavailable
        }
    }
}

fn machine_code(error: &MachineError) -> CloudBoxErrorCode {
    match error {
        MachineError::InvalidInput | MachineError::NotOffered(_) => {
            CloudBoxErrorCode::CloudBoxNotOffered
        }
        MachineError::NotRunning => CloudBoxErrorCode::CloudBoxNotRunning,
        MachineError::Held | MachineError::MoveEnded => CloudBoxErrorCode::CloudBoxHeld,
        MachineError::Unauthorized => CloudBoxErrorCode::CloudBoxSignInRefused,
        MachineError::Funds => CloudBoxErrorCode::CloudBoxNoFunds,
        MachineError::EnvironmentUnavailable => CloudBoxErrorCode::CloudBoxAccountNotReady,
        MachineError::Ambiguous => CloudBoxErrorCode::CloudBoxSeveralMachines,
        MachineError::AdmissionRejected(refused) if refused.cause == RefusalCause::Pending => {
            CloudBoxErrorCode::CloudBoxStillBeingSetUp
        }
        MachineError::AdmissionRejected(_) => CloudBoxErrorCode::CloudBoxAdmissionRefused,
        MachineError::Missing => CloudBoxErrorCode::CloudBoxMachineGone,
        MachineError::KeyRetired => CloudBoxErrorCode::CloudBoxBeingRemoved,
        MachineError::Records => CloudBoxErrorCode::CloudBoxStorageUnavailable,
        _ => CloudBoxErrorCode::CloudBoxNoClearAnswer,
    }
}

#[cfg(test)]
#[path = "../../tests/cloud_box_methods/refusals.rs"]
mod tests;
