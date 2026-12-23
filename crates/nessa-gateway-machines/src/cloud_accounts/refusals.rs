use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::methods::{
    Agent37DisconnectError, Agent37SaveError, Agent37StatusError, BoatCancelSignInError,
    BoatDisconnectError, BoatSaveError, BoatSignInError, BoatStatusError, CloudChooseError,
    CloudReadError,
};

use crate::workspaces::domain::Failure;

pub(super) fn already_changed<E>(refused: Refused<E>) -> Refused<E> {
    match refused {
        Refused::Because(code) => Refused::Unknown(code),
        Refused::Shared(code) => Refused::UnknownShared(code),
        unknown => unknown,
    }
}

macro_rules! from_failure {
    ($($error:ident {
        $($failure:ident => $how:ident $code:ident,)*
    } never { $($never:ident)* })*) => {$(
        impl From<Failure> for Refused<$error> {
            fn from(failure: Failure) -> Self {
                match failure {
                    Failure::OpeningUnrecorded(failure) => Self::from(*failure),
                    $(Failure::$failure { .. } => Self::$how($error::$code),)*
                    $(Failure::$never { .. })|* => {
                        Self::UnknownShared(SharedRefusal::Unavailable)
                    }
                    Failure::InvalidInput => Self::Shared(SharedRefusal::InvalidRequest),
                }
            }
        }
    )*};
}

from_failure! {
    BoatStatusError {
        Storage => Because BoatStorageUnavailable,
        Provider => Because BoatUnreachable,
    } never {
        Locked NotConfigured WorkerUnavailable EnvironmentUnavailable Missing AdmissionRejected
        RefusedWorkspace UnverifiedWorkspace AdmissionRecovery ProvisioningUncertain
        CleanupUncertain ReceiptRecovery
    }
    BoatCancelSignInError {
        Storage => Because BoatStorageUnavailable,
        Provider => Because BoatUnreachable,
    } never {
        Locked NotConfigured WorkerUnavailable EnvironmentUnavailable Missing AdmissionRejected
        RefusedWorkspace UnverifiedWorkspace AdmissionRecovery ProvisioningUncertain
        CleanupUncertain ReceiptRecovery
    }
    BoatSaveError {
        Locked => Unknown VaultLocked,
        WorkerUnavailable => Because BoatWorkerUnavailable,
        EnvironmentUnavailable => Unknown BoatEnvironmentBlocksCredentials,
        Missing => Because BoatResourceMissing,
        Provider => Unknown BoatUnreachable,
        Storage => Unknown BoatStorageUnavailable,
    } never {
        NotConfigured AdmissionRejected RefusedWorkspace UnverifiedWorkspace AdmissionRecovery
        ProvisioningUncertain CleanupUncertain ReceiptRecovery
    }
    BoatSignInError {
        Locked => Because VaultLocked,
        NotConfigured => Because BoatSignInUnavailable,
        Provider => Because BoatUnreachable,
        Storage => Because BoatStorageUnavailable,
    } never {
        WorkerUnavailable EnvironmentUnavailable Missing AdmissionRejected RefusedWorkspace
        UnverifiedWorkspace AdmissionRecovery ProvisioningUncertain CleanupUncertain
        ReceiptRecovery
    }
    BoatDisconnectError {
        Locked => Because VaultLocked,
        Provider => Unknown BoatUnreachable,
        Storage => Unknown BoatStorageUnavailable,
    } never {
        NotConfigured WorkerUnavailable EnvironmentUnavailable Missing AdmissionRejected
        RefusedWorkspace UnverifiedWorkspace AdmissionRecovery ProvisioningUncertain
        CleanupUncertain ReceiptRecovery
    }
    Agent37StatusError {
        Storage => Because Agent37StorageUnavailable,
        WorkerUnavailable => Because Agent37Unavailable,
    } never {
        Locked NotConfigured Provider EnvironmentUnavailable Missing
        AdmissionRejected RefusedWorkspace UnverifiedWorkspace AdmissionRecovery
        ProvisioningUncertain CleanupUncertain ReceiptRecovery
    }
    Agent37SaveError {
        Locked => Unknown VaultLocked,
        NotConfigured => Because Agent37NotConfigured,
        WorkerUnavailable => Because Agent37Unavailable,
        EnvironmentUnavailable => Unknown Agent37Unavailable,
        Missing => Unknown Agent37ResourceMissing,
        Provider => Unknown Agent37Unreachable,
        Storage => Unknown Agent37StorageUnavailable,
    } never {
        AdmissionRejected RefusedWorkspace UnverifiedWorkspace AdmissionRecovery
        ProvisioningUncertain CleanupUncertain ReceiptRecovery
    }
    Agent37DisconnectError {
        Locked => Unknown VaultLocked,
        NotConfigured => Because Agent37NotConfigured,
        Storage => Unknown Agent37StorageUnavailable,
    } never {
        Provider WorkerUnavailable EnvironmentUnavailable Missing AdmissionRejected
        RefusedWorkspace UnverifiedWorkspace AdmissionRecovery ProvisioningUncertain
        CleanupUncertain ReceiptRecovery
    }
    CloudReadError {
        Storage => Because CloudStorageUnavailable,
    } never {
        Locked NotConfigured Provider WorkerUnavailable EnvironmentUnavailable Missing
        AdmissionRejected RefusedWorkspace UnverifiedWorkspace AdmissionRecovery
        ProvisioningUncertain CleanupUncertain ReceiptRecovery
    }
    CloudChooseError {
        Locked => Because VaultLocked,
        NotConfigured => Because CloudNotConfigured,
        Provider => Because CloudStorageUnavailable,
        Storage => Unknown CloudStorageUnavailable,
    } never {
        WorkerUnavailable EnvironmentUnavailable Missing AdmissionRejected RefusedWorkspace
        UnverifiedWorkspace AdmissionRecovery ProvisioningUncertain CleanupUncertain
        ReceiptRecovery
    }
}
