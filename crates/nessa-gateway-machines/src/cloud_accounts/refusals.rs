use nessa_contract_machines::methods::{
    Agent37ConnectError, Agent37DisconnectError, Agent37GetStatusError, BoatCancelSignInError,
    BoatConnectError, BoatDisconnectError, BoatGetStatusError, BoatSignInError,
    BoxesGetProviderError, BoxesSetProviderError,
};
use nessa_gateway_frame::{refused, Refused};
use nessa_product_values::SharedRefusal;

use crate::workspaces::domain::Failure;

macro_rules! from_failure {
    ($($error:ident {
        $($failure:ident => $how:ident $code:ident,)*
    } never { $($never:ident)* })*) => {$(
        impl From<Failure> for Refused<$error> {
            fn from(failure: Failure) -> Self {
                match failure {
                    $(Failure::$failure => refused!($how $error, $code),)*
                    $(Failure::$never => Self::UnknownShared(SharedRefusal::Unavailable),)*
                    Failure::InvalidInput => Self::Shared(SharedRefusal::InvalidRequest),
                }
            }
        }
    )*};
}

from_failure! {
    BoatGetStatusError {
        Storage => Because Unavailable,
        Provider => Because BoatUnreachable,
    } never {
        Locked NotConfigured WorkerUnavailable EnvironmentUnavailable Missing
    }
    BoatCancelSignInError {
        Storage => Because Unavailable,
        Provider => Because BoatUnreachable,
    } never {
        Locked NotConfigured WorkerUnavailable EnvironmentUnavailable Missing
    }
    BoatConnectError {
        Locked => Unknown VaultLocked,
        WorkerUnavailable => Because Unavailable,
        EnvironmentUnavailable => Unknown BoatEnvironmentBlocksCredentials,
        Missing => Because BoatResourceMissing,
        Provider => Unknown BoatUnreachable,
        Storage => Unknown Unavailable,
    } never {
        NotConfigured
    }
    BoatSignInError {
        Locked => Because VaultLocked,
        NotConfigured => Because BoatSignInUnavailable,
        Provider => Because BoatUnreachable,
        Storage => Because Unavailable,
    } never {
        WorkerUnavailable EnvironmentUnavailable Missing
    }
    BoatDisconnectError {
        Locked => Because VaultLocked,
        Provider => Unknown BoatUnreachable,
        Storage => Unknown Unavailable,
    } never {
        NotConfigured WorkerUnavailable EnvironmentUnavailable Missing
    }
    Agent37GetStatusError {
        Storage => Because Unavailable,
        WorkerUnavailable => Because Agent37Unavailable,
    } never {
        Locked NotConfigured Provider EnvironmentUnavailable Missing
    }
    Agent37ConnectError {
        Locked => Unknown VaultLocked,
        NotConfigured => Because Agent37NotConnected,
        WorkerUnavailable => Because Agent37Unavailable,
        EnvironmentUnavailable => Unknown Agent37Unavailable,
        Missing => Unknown Agent37ResourceMissing,
        Provider => Unknown Agent37Unreachable,
        Storage => Unknown Unavailable,
    } never {}
    Agent37DisconnectError {
        Locked => Unknown VaultLocked,
        NotConfigured => Because Agent37NotConnected,
        Storage => Unknown Unavailable,
    } never {
        Provider WorkerUnavailable EnvironmentUnavailable Missing
    }
    BoxesGetProviderError {
        Storage => Because Unavailable,
    } never {
        Locked NotConfigured Provider WorkerUnavailable EnvironmentUnavailable Missing
    }
    BoxesSetProviderError {
        Locked => Because VaultLocked,
        NotConfigured => Because BoxProviderNotConnected,
        Provider => Because Unavailable,
        Storage => Unknown Unavailable,
    } never {
        WorkerUnavailable EnvironmentUnavailable Missing
    }
}
