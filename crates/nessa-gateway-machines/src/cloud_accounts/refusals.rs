use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::methods::{
    Agent37DisconnectError, Agent37SaveError, Agent37StatusError, BoatCancelSignInError,
    BoatDisconnectError, BoatSaveError, BoatSignInError, BoatStatusError, CloudChooseError,
    CloudReadError,
};

use crate::workspaces::domain::Failure;

macro_rules! from_failure {
    ($($error:ident {
        $($failure:ident => $how:ident $code:ident,)*
    } never { $($never:ident)* })*) => {$(
        impl From<Failure> for Refused<$error> {
            fn from(failure: Failure) -> Self {
                match failure {
                    $(Failure::$failure => Self::$how($error::$code),)*
                    $(Failure::$never => Self::UnknownShared(SharedRefusal::Unavailable),)*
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
        Locked NotConfigured WorkerUnavailable EnvironmentUnavailable Missing
    }
    BoatCancelSignInError {
        Storage => Because BoatStorageUnavailable,
        Provider => Because BoatUnreachable,
    } never {
        Locked NotConfigured WorkerUnavailable EnvironmentUnavailable Missing
    }
    BoatSaveError {
        Locked => Unknown VaultLocked,
        WorkerUnavailable => Because BoatWorkerUnavailable,
        EnvironmentUnavailable => Unknown BoatEnvironmentBlocksCredentials,
        Missing => Because BoatResourceMissing,
        Provider => Unknown BoatUnreachable,
        Storage => Unknown BoatStorageUnavailable,
    } never {
        NotConfigured
    }
    BoatSignInError {
        Locked => Because VaultLocked,
        NotConfigured => Because BoatSignInUnavailable,
        Provider => Because BoatUnreachable,
        Storage => Because BoatStorageUnavailable,
    } never {
        WorkerUnavailable EnvironmentUnavailable Missing
    }
    BoatDisconnectError {
        Locked => Because VaultLocked,
        Provider => Unknown BoatUnreachable,
        Storage => Unknown BoatStorageUnavailable,
    } never {
        NotConfigured WorkerUnavailable EnvironmentUnavailable Missing
    }
    Agent37StatusError {
        Storage => Because Agent37StorageUnavailable,
        WorkerUnavailable => Because Agent37Unavailable,
    } never {
        Locked NotConfigured Provider EnvironmentUnavailable Missing
    }
    Agent37SaveError {
        Locked => Unknown VaultLocked,
        NotConfigured => Because Agent37NotConfigured,
        WorkerUnavailable => Because Agent37Unavailable,
        EnvironmentUnavailable => Unknown Agent37Unavailable,
        Missing => Unknown Agent37ResourceMissing,
        Provider => Unknown Agent37Unreachable,
        Storage => Unknown Agent37StorageUnavailable,
    } never {}
    Agent37DisconnectError {
        Locked => Unknown VaultLocked,
        NotConfigured => Because Agent37NotConfigured,
        Storage => Unknown Agent37StorageUnavailable,
    } never {
        Provider WorkerUnavailable EnvironmentUnavailable Missing
    }
    CloudReadError {
        Storage => Because CloudStorageUnavailable,
    } never {
        Locked NotConfigured Provider WorkerUnavailable EnvironmentUnavailable Missing
    }
    CloudChooseError {
        Locked => Because VaultLocked,
        NotConfigured => Because CloudNotConfigured,
        Provider => Because CloudStorageUnavailable,
        Storage => Unknown CloudStorageUnavailable,
    } never {
        WorkerUnavailable EnvironmentUnavailable Missing
    }
}
