use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::generated::{
    AgentExecutableInvalidDetails, AgentRuntimeRateLimitedDetails,
};
use nessa_protocol::product::methods::{
    AgentsApplyLaunchSourcesError, AgentsListError, AgentsRecheckRuntimesError,
    AgentsSetEnabledError, AgentsSetExecutablePathError, AgentsSetLaunchSourceError,
    AgentsSetNativeHooksError,
};

use super::shown::NotListed;
use super::told;
use crate::agents::application::{
    EnablementRefusal, NativeHooksError, PinRefusal, PinStoreFailure, RecheckRefusal,
};
use crate::agents::infrastructure::LaunchSourceError;

impl From<NotListed> for Refused<AgentsListError> {
    fn from(refused: NotListed) -> Self {
        match refused {
            NotListed::NoneConfigured => Self::Because(AgentsListError::ConversationsNotConfigured),
            NotListed::NotNow => Self::Shared(SharedRefusal::Unavailable),
        }
    }
}

impl From<NotListed> for Refused<AgentsApplyLaunchSourcesError> {
    fn from(refused: NotListed) -> Self {
        match refused {
            NotListed::NoneConfigured => {
                Self::Because(AgentsApplyLaunchSourcesError::ConversationsNotConfigured)
            }
            NotListed::NotNow => Self::Shared(SharedRefusal::Unavailable),
        }
    }
}

impl From<RecheckRefusal> for Refused<AgentsRecheckRuntimesError> {
    fn from(refused: RecheckRefusal) -> Self {
        match refused {
            RecheckRefusal::Managed => {
                Self::Because(AgentsRecheckRuntimesError::AgentRuntimeManaged)
            }
            RecheckRefusal::RateLimited(wait) => Self::Because(
                AgentsRecheckRuntimesError::RateLimited(AgentRuntimeRateLimitedDetails {
                    retry_after_ms: told::whole_milliseconds(wait),
                }),
            ),
            RecheckRefusal::RequestReused => Self::Shared(SharedRefusal::RequestReused),
            RecheckRefusal::Unavailable => Self::UnknownShared(SharedRefusal::Unavailable),
        }
    }
}

impl From<PinRefusal> for Refused<AgentsSetExecutablePathError> {
    fn from(refused: PinRefusal) -> Self {
        use AgentsSetExecutablePathError as Error;
        match refused {
            PinRefusal::Invalid(reason) => Self::Because(Error::AgentExecutableInvalid(
                AgentExecutableInvalidDetails {
                    reason: told::reason(reason),
                },
            )),
            PinRefusal::Managed => Self::Because(Error::AgentRuntimeManaged),
            PinRefusal::Unavailable => Self::Shared(SharedRefusal::Unavailable),
            PinRefusal::Stored(PinStoreFailure::RequestReused) => {
                Self::Shared(SharedRefusal::RequestReused)
            }
            PinRefusal::Stored(PinStoreFailure::Storage) => {
                Self::Unknown(Error::AgentRuntimeStorageFailed)
            }
            PinRefusal::Stored(PinStoreFailure::Audit) => {
                Self::Unknown(Error::AgentRuntimeAuditFailed)
            }
        }
    }
}

impl From<EnablementRefusal> for Refused<AgentsSetEnabledError> {
    fn from(refused: EnablementRefusal) -> Self {
        use AgentsSetEnabledError as Error;
        match refused {
            EnablementRefusal::NotCatalogAgent => Self::Because(Error::NotACatalogAgent),
            EnablementRefusal::LaunchChanged => Self::Because(Error::LaunchChanged),
            EnablementRefusal::RequestReused => Self::Shared(SharedRefusal::RequestReused),
            EnablementRefusal::Storage => Self::Unknown(Error::AgentRuntimeStorageFailed),
            EnablementRefusal::Audit => Self::Unknown(Error::AgentRuntimeAuditFailed),
            EnablementRefusal::Unavailable => Self::UnknownShared(SharedRefusal::Unavailable),
        }
    }
}

impl From<NativeHooksError> for Refused<AgentsSetNativeHooksError> {
    fn from(refused: NativeHooksError) -> Self {
        use AgentsSetNativeHooksError as Error;
        match refused {
            NativeHooksError::Audit => Self::Unknown(Error::AgentRuntimeAuditFailed),
            NativeHooksError::Storage => Self::Unknown(Error::AgentRuntimeStorageFailed),
            NativeHooksError::Interrupted => Self::UnknownShared(SharedRefusal::Unavailable),
        }
    }
}

impl From<LaunchSourceError> for Refused<AgentsSetLaunchSourceError> {
    fn from(refused: LaunchSourceError) -> Self {
        use AgentsSetLaunchSourceError as Error;
        match refused {
            LaunchSourceError::NotOffered => Self::Shared(SharedRefusal::InvalidRequest),
            LaunchSourceError::RequestReused => Self::Shared(SharedRefusal::RequestReused),
            LaunchSourceError::Storage => Self::Unknown(Error::AgentRuntimeStorageFailed),
            LaunchSourceError::Audit => Self::Unknown(Error::AgentRuntimeAuditFailed),
        }
    }
}
