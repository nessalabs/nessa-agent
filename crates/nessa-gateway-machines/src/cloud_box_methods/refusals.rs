use nessa_contract_machines::methods::{
    BoxesCreateError, BoxesDeleteError, BoxesEnsureError, BoxesListError, BoxesRemoveError,
    BoxesRenameError, BoxesSleepError, BoxesWakeError,
};
use nessa_contract_machines::shapes::CloudBoxErrorCode;
use nessa_gateway_frame::{refused, Refused};
use nessa_product_values::SharedRefusal;
use workspace_sdk::domain::machines::{MachineError, RefusalCause};

use crate::refusing::already_changed;
use crate::workspaces::domain::CloudBoxError;

macro_rules! from_box_error {
    ($($error:ident { $($code:ident)* } never { $($never:ident)* })*) => {$(
        impl From<CloudBoxError> for Refused<$error> {
            fn from(error: CloudBoxError) -> Self {
                let refused = match code(&error) {
                    $(CloudBoxErrorCode::$code => refused!(Because $error, $code),)*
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
    BoxesListError {
        Unavailable
    } never {
        VaultLocked BoxProviderNotConnected BoxNotFound BoxExists
        BoxNotActive BoxActiveWork BoxInUse BoxStopping
        BoxStillRunning BoxBeingRemoved BoxOnAnotherAccount
        BoxOnThisAccount BoxNotOffered BoxNotRunning BoxHeld
        BoxSignInRefused BoxNoFunds BoxAccountNotReady BoxNoClearAnswer
        BoxSeveralMachines BoxStillBeingSetUp BoxAdmissionRefused
        BoxMachineGone BoxAnotherMachine BoxLostItsLabel BoxImageMissing
        BoxBootstrapFailed BoxNoRelease
    }
    BoxesCreateError {
        VaultLocked BoxProviderNotConnected BoxNotFound BoxExists
        BoxNotActive BoxStopping BoxBeingRemoved BoxOnAnotherAccount
        BoxNotOffered BoxNotRunning BoxHeld BoxSignInRefused
        BoxNoFunds BoxAccountNotReady BoxNoClearAnswer
        BoxSeveralMachines BoxStillBeingSetUp BoxAdmissionRefused
        BoxMachineGone BoxAnotherMachine BoxLostItsLabel BoxImageMissing
        BoxBootstrapFailed Unavailable BoxNoRelease
    } never {
        BoxActiveWork BoxInUse BoxStillRunning BoxOnThisAccount
    }
    BoxesEnsureError {
        VaultLocked BoxProviderNotConnected BoxNotActive BoxStopping
        BoxBeingRemoved BoxOnAnotherAccount BoxNotOffered BoxNotRunning
        BoxHeld BoxSignInRefused BoxNoFunds BoxAccountNotReady
        BoxNoClearAnswer BoxSeveralMachines BoxStillBeingSetUp
        BoxAdmissionRefused BoxMachineGone BoxAnotherMachine
        BoxLostItsLabel BoxImageMissing BoxBootstrapFailed
        Unavailable BoxNoRelease
    } never {
        BoxNotFound BoxExists BoxActiveWork BoxInUse
        BoxStillRunning BoxOnThisAccount
    }
    BoxesWakeError {
        VaultLocked BoxProviderNotConnected BoxNotFound BoxNotActive BoxStopping
        BoxBeingRemoved BoxOnAnotherAccount BoxNotOffered BoxNotRunning
        BoxHeld BoxSignInRefused BoxNoFunds BoxAccountNotReady
        BoxNoClearAnswer BoxSeveralMachines BoxStillBeingSetUp
        BoxAdmissionRefused BoxMachineGone BoxAnotherMachine
        BoxLostItsLabel BoxBootstrapFailed Unavailable
    } never {
        BoxExists BoxActiveWork BoxInUse BoxStillRunning
        BoxOnThisAccount BoxImageMissing BoxNoRelease
    }
    BoxesSleepError {
        VaultLocked BoxProviderNotConnected BoxNotFound BoxNotActive BoxActiveWork
        BoxStopping BoxStillRunning BoxBeingRemoved BoxOnAnotherAccount
        BoxNotOffered BoxNotRunning BoxHeld BoxSignInRefused
        BoxNoFunds BoxAccountNotReady BoxNoClearAnswer
        BoxSeveralMachines BoxMachineGone BoxBootstrapFailed
        Unavailable
    } never {
        BoxExists BoxInUse BoxOnThisAccount BoxStillBeingSetUp
        BoxAdmissionRefused BoxAnotherMachine BoxLostItsLabel
        BoxImageMissing BoxNoRelease
    }
    BoxesRenameError {
        BoxNotFound BoxBeingRemoved Unavailable
    } never {
        VaultLocked BoxProviderNotConnected BoxExists BoxNotActive
        BoxActiveWork BoxInUse BoxStopping BoxStillRunning
        BoxOnAnotherAccount BoxOnThisAccount BoxNotOffered BoxNotRunning
        BoxHeld BoxSignInRefused BoxNoFunds BoxAccountNotReady
        BoxNoClearAnswer BoxSeveralMachines BoxStillBeingSetUp
        BoxAdmissionRefused BoxMachineGone BoxAnotherMachine
        BoxLostItsLabel BoxImageMissing BoxBootstrapFailed BoxNoRelease
    }
    BoxesDeleteError {
        VaultLocked BoxProviderNotConnected BoxNotFound BoxNotActive BoxInUse
        BoxBeingRemoved BoxOnAnotherAccount BoxNotOffered BoxHeld
        BoxSignInRefused BoxNoFunds BoxAccountNotReady BoxNoClearAnswer
        BoxSeveralMachines BoxMachineGone Unavailable
    } never {
        BoxExists BoxActiveWork BoxStopping BoxStillRunning
        BoxOnThisAccount BoxNotRunning BoxStillBeingSetUp
        BoxAdmissionRefused BoxAnotherMachine BoxLostItsLabel
        BoxImageMissing BoxBootstrapFailed BoxNoRelease
    }
    BoxesRemoveError {
        VaultLocked BoxNotFound BoxNotActive BoxInUse BoxOnThisAccount
        BoxNotOffered BoxHeld BoxSignInRefused BoxNoFunds BoxAccountNotReady
        BoxNoClearAnswer Unavailable
    } never {
        BoxProviderNotConnected BoxExists BoxActiveWork BoxStopping
        BoxStillRunning BoxBeingRemoved BoxOnAnotherAccount
        BoxNotRunning BoxSeveralMachines
        BoxStillBeingSetUp BoxAdmissionRefused BoxMachineGone
        BoxAnotherMachine BoxLostItsLabel BoxImageMissing
        BoxBootstrapFailed BoxNoRelease
    }
}

fn code(error: &CloudBoxError) -> CloudBoxErrorCode {
    match error {
        CloudBoxError::InvalidName | CloudBoxError::InvalidId | CloudBoxError::InvalidUrl => {
            CloudBoxErrorCode::InvalidRequest
        }
        CloudBoxError::VaultLocked => CloudBoxErrorCode::VaultLocked,
        CloudBoxError::AccountDisconnected => CloudBoxErrorCode::BoxProviderNotConnected,
        CloudBoxError::OnAnotherAccount => CloudBoxErrorCode::BoxOnAnotherAccount,
        CloudBoxError::OnThisAccount => CloudBoxErrorCode::BoxOnThisAccount,
        CloudBoxError::NotFound => CloudBoxErrorCode::BoxNotFound,
        CloudBoxError::AlreadyExists => CloudBoxErrorCode::BoxExists,
        CloudBoxError::NotActive => CloudBoxErrorCode::BoxNotActive,
        CloudBoxError::BeingRemoved => CloudBoxErrorCode::BoxBeingRemoved,
        CloudBoxError::ActiveWorkInFlight => CloudBoxErrorCode::BoxActiveWork,
        CloudBoxError::InUse => CloudBoxErrorCode::BoxInUse,
        CloudBoxError::StopUnsettled => CloudBoxErrorCode::BoxStopping,
        CloudBoxError::StillRunning => CloudBoxErrorCode::BoxStillRunning,
        CloudBoxError::ImageMissing => CloudBoxErrorCode::BoxImageMissing,
        CloudBoxError::MachineGone => CloudBoxErrorCode::BoxMachineGone,
        CloudBoxError::AnotherMachine => CloudBoxErrorCode::BoxAnotherMachine,
        CloudBoxError::LostItsLabel => CloudBoxErrorCode::BoxLostItsLabel,
        CloudBoxError::Machine(error) => machine_code(error),
        CloudBoxError::NoRelease(_) => CloudBoxErrorCode::BoxNoRelease,
        CloudBoxError::SetupFailed(_) => CloudBoxErrorCode::BoxBootstrapFailed,
        CloudBoxError::RecordUnavailable(_) | CloudBoxError::AuditDeliveryFailed { .. } => {
            CloudBoxErrorCode::Unavailable
        }
    }
}

fn machine_code(error: &MachineError) -> CloudBoxErrorCode {
    match error {
        MachineError::InvalidInput | MachineError::NotOffered(_) => {
            CloudBoxErrorCode::BoxNotOffered
        }
        MachineError::NotRunning => CloudBoxErrorCode::BoxNotRunning,
        MachineError::Held | MachineError::MoveEnded => CloudBoxErrorCode::BoxHeld,
        MachineError::Unauthorized => CloudBoxErrorCode::BoxSignInRefused,
        MachineError::Funds => CloudBoxErrorCode::BoxNoFunds,
        MachineError::EnvironmentUnavailable => CloudBoxErrorCode::BoxAccountNotReady,
        MachineError::Ambiguous => CloudBoxErrorCode::BoxSeveralMachines,
        MachineError::AdmissionRejected(refused) if refused.cause == RefusalCause::Pending => {
            CloudBoxErrorCode::BoxStillBeingSetUp
        }
        MachineError::AdmissionRejected(_) => CloudBoxErrorCode::BoxAdmissionRefused,
        MachineError::Missing => CloudBoxErrorCode::BoxMachineGone,
        MachineError::KeyRetired => CloudBoxErrorCode::BoxBeingRemoved,
        MachineError::Records => CloudBoxErrorCode::Unavailable,
        _ => CloudBoxErrorCode::BoxNoClearAnswer,
    }
}

#[cfg(test)]
#[path = "../../tests/cloud_box_methods/refusals.rs"]
mod tests;
