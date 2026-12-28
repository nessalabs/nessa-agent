use nessa_compute::domain::{ComputeError, Refusal};
use nessa_contract_machines::methods::{
    ComputeAccountsConnectError, ComputeAccountsDisconnectError, ComputeAccountsListError,
    ComputeGroupsGetError, ComputeGroupsListAddressesError, ComputeGroupsListError,
    ComputeGroupsRunScriptError, ComputeGroupsStartError, ComputeGroupsStopError,
    ComputeJobsGetError, ComputeJobsStartError, ComputeJobsStopError, ComputeOffersListError,
};
use nessa_contract_machines::shapes::ComputeErrorCode;
use nessa_contract_machines::shapes::ComputeReasonDetails;
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;

use crate::compute::application::DeskError;

use super::{params::Odd, told::short};

fn reason(error: &DeskError) -> ComputeReasonDetails {
    let said = match error {
        DeskError::Compute(error) => said(error),
        _ => String::new(),
    };
    ComputeReasonDetails {
        reason: short(said),
    }
}

fn perhaps_done(error: &DeskError) -> bool {
    match error {
        DeskError::Compute(error) => perhaps(error),
        _ => false,
    }
}

fn perhaps_sent(error: &DeskError) -> bool {
    match error {
        DeskError::Compute(ComputeError::Refused(refusal)) => !matches!(
            refusal,
            Refusal::ShapeNotOffered
                | Refusal::GroupSize
                | Refusal::Time
                | Refusal::TooLarge
                | Refusal::GroupDiffers
                | Refusal::JobDiffers
        ),
        DeskError::Compute(_) => true,
        _ => false,
    }
}

fn perhaps(error: &ComputeError) -> bool {
    match error {
        ComputeError::Uncertain(_) | ComputeError::LeftRunning { .. } => true,
        ComputeError::AuditFailed { cause, .. } => cause.as_deref().is_none_or(perhaps),
        ComputeError::Unavailable(_) | ComputeError::Refused(_) | ComputeError::NotFound => false,
    }
}

macro_rules! from_desk {
    ($($error:ident by $perhaps:ident {
        $($code:ident)*
    } with_reason { $($told:ident)* } never { $($never:ident)* })*) => {$(
        impl From<DeskError> for Refused<$error> {
            fn from(error: DeskError) -> Self {
                let because = match code(&error) {
                    $(ComputeErrorCode::$code => $error::$code,)*
                    $(ComputeErrorCode::$told => $error::$told(reason(&error)),)*
                    $(ComputeErrorCode::$never)|* => {
                        return Self::UnknownShared(SharedRefusal::Unavailable)
                    }
                };
                if $perhaps(&error) {
                    Self::Unknown(because)
                } else {
                    Self::Because(because)
                }
            }
        }

        impl From<Odd> for Refused<$error> {
            fn from(Odd: Odd) -> Self {
                Self::Shared(SharedRefusal::InvalidRequest)
            }
        }
    )*};
}

from_desk! {
    ComputeAccountsListError by perhaps_done {
        VaultLocked ComputeStorageUnavailable
    } with_reason {

    } never {
        ComputeNotConfigured ComputeNotConnected ComputeAlreadyConnected ComputeInUse ComputeKeyRefused ComputeAccountRefused ComputeQuota ComputeNoRoom ComputeShapeNotOffered ComputeOutOfBounds ComputeGroupDiffers ComputeJobDiffers ComputeRejected ComputeNotFound ComputeUnavailable ComputeUncertain ComputeLeftRunning ComputeUnrecorded
    }
    ComputeAccountsConnectError by perhaps_done {
        ComputeNotConfigured VaultLocked ComputeStorageUnavailable ComputeKeyRefused ComputeQuota ComputeNoRoom ComputeNotFound ComputeAlreadyConnected ComputeInUse ComputeUnrecorded
    } with_reason {
        ComputeAccountRefused ComputeRejected ComputeUnavailable ComputeUncertain
    } never {
        ComputeNotConnected ComputeShapeNotOffered ComputeOutOfBounds ComputeGroupDiffers ComputeJobDiffers ComputeLeftRunning
    }
    ComputeAccountsDisconnectError by perhaps_done {
        ComputeNotConfigured VaultLocked ComputeStorageUnavailable ComputeKeyRefused ComputeQuota ComputeNoRoom ComputeNotFound ComputeInUse ComputeUnrecorded
    } with_reason {
        ComputeAccountRefused ComputeRejected ComputeUnavailable ComputeUncertain
    } never {
        ComputeNotConnected ComputeAlreadyConnected ComputeShapeNotOffered ComputeOutOfBounds ComputeGroupDiffers ComputeJobDiffers ComputeLeftRunning
    }
    ComputeOffersListError by perhaps_done {
        ComputeNotConfigured ComputeNotConnected VaultLocked ComputeStorageUnavailable ComputeKeyRefused ComputeQuota ComputeNoRoom ComputeNotFound
    } with_reason {
        ComputeAccountRefused ComputeRejected ComputeUnavailable ComputeUncertain
    } never {
        ComputeAlreadyConnected ComputeInUse ComputeShapeNotOffered ComputeOutOfBounds ComputeGroupDiffers ComputeJobDiffers ComputeLeftRunning ComputeUnrecorded
    }
    ComputeGroupsListError by perhaps_done {
        ComputeNotConfigured ComputeNotConnected VaultLocked ComputeStorageUnavailable ComputeKeyRefused ComputeQuota ComputeNoRoom ComputeNotFound
    } with_reason {
        ComputeAccountRefused ComputeRejected ComputeUnavailable ComputeUncertain
    } never {
        ComputeAlreadyConnected ComputeInUse ComputeShapeNotOffered ComputeOutOfBounds ComputeGroupDiffers ComputeJobDiffers ComputeLeftRunning ComputeUnrecorded
    }
    ComputeGroupsGetError by perhaps_done {
        ComputeNotConfigured ComputeNotConnected VaultLocked ComputeStorageUnavailable ComputeKeyRefused ComputeQuota ComputeNoRoom ComputeNotFound
    } with_reason {
        ComputeAccountRefused ComputeRejected ComputeUnavailable ComputeUncertain
    } never {
        ComputeAlreadyConnected ComputeInUse ComputeShapeNotOffered ComputeOutOfBounds ComputeGroupDiffers ComputeJobDiffers ComputeLeftRunning ComputeUnrecorded
    }
    ComputeGroupsListAddressesError by perhaps_done {
        ComputeNotConfigured ComputeNotConnected VaultLocked ComputeStorageUnavailable ComputeKeyRefused ComputeQuota ComputeNoRoom ComputeNotFound
    } with_reason {
        ComputeAccountRefused ComputeRejected ComputeUnavailable ComputeUncertain
    } never {
        ComputeAlreadyConnected ComputeInUse ComputeShapeNotOffered ComputeOutOfBounds ComputeGroupDiffers ComputeJobDiffers ComputeLeftRunning ComputeUnrecorded
    }
    ComputeGroupsStartError by perhaps_sent {
        ComputeNotConfigured ComputeNotConnected VaultLocked ComputeStorageUnavailable ComputeKeyRefused ComputeQuota ComputeNoRoom ComputeNotFound ComputeShapeNotOffered ComputeOutOfBounds ComputeGroupDiffers ComputeUnrecorded
    } with_reason {
        ComputeAccountRefused ComputeRejected ComputeUnavailable ComputeUncertain ComputeLeftRunning
    } never {
        ComputeAlreadyConnected ComputeInUse ComputeJobDiffers
    }
    ComputeGroupsStopError by perhaps_sent {
        ComputeNotConfigured ComputeNotConnected VaultLocked ComputeStorageUnavailable ComputeKeyRefused ComputeQuota ComputeNoRoom ComputeNotFound ComputeUnrecorded
    } with_reason {
        ComputeAccountRefused ComputeRejected ComputeUnavailable ComputeUncertain
    } never {
        ComputeAlreadyConnected ComputeInUse ComputeShapeNotOffered ComputeOutOfBounds ComputeGroupDiffers ComputeJobDiffers ComputeLeftRunning
    }
    ComputeGroupsRunScriptError by perhaps_sent {
        ComputeNotConfigured ComputeNotConnected VaultLocked ComputeStorageUnavailable ComputeKeyRefused ComputeQuota ComputeNoRoom ComputeNotFound ComputeOutOfBounds ComputeUnrecorded
    } with_reason {
        ComputeAccountRefused ComputeRejected ComputeUnavailable ComputeUncertain
    } never {
        ComputeAlreadyConnected ComputeInUse ComputeShapeNotOffered ComputeGroupDiffers ComputeJobDiffers ComputeLeftRunning
    }
    ComputeJobsStartError by perhaps_sent {
        ComputeNotConfigured ComputeNotConnected VaultLocked ComputeStorageUnavailable ComputeKeyRefused ComputeQuota ComputeNoRoom ComputeNotFound ComputeOutOfBounds ComputeJobDiffers ComputeUnrecorded
    } with_reason {
        ComputeAccountRefused ComputeRejected ComputeUnavailable ComputeUncertain
    } never {
        ComputeAlreadyConnected ComputeInUse ComputeShapeNotOffered ComputeGroupDiffers ComputeLeftRunning
    }
    ComputeJobsGetError by perhaps_done {
        ComputeNotConfigured ComputeNotConnected VaultLocked ComputeStorageUnavailable ComputeKeyRefused ComputeQuota ComputeNoRoom ComputeNotFound ComputeOutOfBounds
    } with_reason {
        ComputeAccountRefused ComputeRejected ComputeUnavailable ComputeUncertain
    } never {
        ComputeAlreadyConnected ComputeInUse ComputeShapeNotOffered ComputeGroupDiffers ComputeJobDiffers ComputeLeftRunning ComputeUnrecorded
    }
    ComputeJobsStopError by perhaps_sent {
        ComputeNotConfigured ComputeNotConnected VaultLocked ComputeStorageUnavailable ComputeKeyRefused ComputeQuota ComputeNoRoom ComputeNotFound ComputeOutOfBounds ComputeUnrecorded
    } with_reason {
        ComputeAccountRefused ComputeRejected ComputeUnavailable ComputeUncertain
    } never {
        ComputeAlreadyConnected ComputeInUse ComputeShapeNotOffered ComputeGroupDiffers ComputeJobDiffers ComputeLeftRunning
    }
}

fn said(error: &ComputeError) -> String {
    match error {
        ComputeError::Unavailable(detail)
        | ComputeError::Uncertain(detail)
        | ComputeError::Refused(Refusal::Account(detail) | Refusal::Rejected(detail)) => {
            detail.clone()
        }
        ComputeError::AuditFailed {
            cause: Some(cause), ..
        } => said(cause),
        error => error.to_string(),
    }
}

fn code(error: &DeskError) -> ComputeErrorCode {
    match error {
        DeskError::NotConfigured => ComputeErrorCode::ComputeNotConfigured,
        DeskError::NotConnected => ComputeErrorCode::ComputeNotConnected,
        DeskError::AlreadyConnected => ComputeErrorCode::ComputeAlreadyConnected,
        DeskError::InUse => ComputeErrorCode::ComputeInUse,
        DeskError::VaultLocked => ComputeErrorCode::VaultLocked,
        DeskError::StorageUnavailable => ComputeErrorCode::ComputeStorageUnavailable,
        DeskError::Compute(error) => compute_code(error),
    }
}

fn compute_code(error: &ComputeError) -> ComputeErrorCode {
    match error {
        ComputeError::Unavailable(_) => ComputeErrorCode::ComputeUnavailable,
        ComputeError::Uncertain(_) => ComputeErrorCode::ComputeUncertain,
        ComputeError::NotFound => ComputeErrorCode::ComputeNotFound,
        ComputeError::LeftRunning { .. } => ComputeErrorCode::ComputeLeftRunning,
        ComputeError::AuditFailed { cause, .. } => cause
            .as_deref()
            .map_or(ComputeErrorCode::ComputeUnrecorded, compute_code),
        ComputeError::Refused(refusal) => match refusal {
            Refusal::KeyRefused => ComputeErrorCode::ComputeKeyRefused,
            Refusal::Account(_) => ComputeErrorCode::ComputeAccountRefused,
            Refusal::Quota => ComputeErrorCode::ComputeQuota,
            Refusal::NoRoom => ComputeErrorCode::ComputeNoRoom,
            Refusal::ShapeNotOffered => ComputeErrorCode::ComputeShapeNotOffered,
            Refusal::GroupSize | Refusal::Time | Refusal::TooLarge => {
                ComputeErrorCode::ComputeOutOfBounds
            }
            Refusal::GroupDiffers => ComputeErrorCode::ComputeGroupDiffers,
            Refusal::JobDiffers => ComputeErrorCode::ComputeJobDiffers,
            Refusal::Rejected(_) => ComputeErrorCode::ComputeRejected,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_compute_020_an_unrecorded_end_keeps_what_a_retry_may_assume() {
        let unrecorded = |cause: Option<ComputeError>| {
            let error = ComputeError::AuditFailed {
                cause: cause.map(Box::new),
                audit: "full".to_owned(),
            };
            code(&error.into()).as_str()
        };
        let ran = ComputeError::Uncertain("the command ran and ended".to_owned());
        let left = ComputeError::LeftRunning {
            cause: Box::new(ran.clone()),
            cleanup: Box::new(ran.clone()),
        };
        assert_eq!(unrecorded(None), "compute_unrecorded");
        assert_eq!(unrecorded(Some(ran)), "compute_uncertain");
        assert_eq!(unrecorded(Some(left)), "compute_left_running");
        assert_eq!(
            unrecorded(Some(Refusal::KeyRefused.into())),
            "compute_key_refused"
        );
    }

    #[test]
    fn a_refusal_carries_the_providers_words_alone() {
        let detail = || "no billing address".to_owned();
        for error in [
            ComputeError::Unavailable(detail()),
            ComputeError::Uncertain(detail()),
            Refusal::Account(detail()).into(),
            Refusal::Rejected(detail()).into(),
        ] {
            assert_eq!(said(&error), detail());
            let unrecorded = ComputeError::AuditFailed {
                cause: Some(Box::new(error)),
                audit: "full".to_owned(),
            };
            assert_eq!(said(&unrecorded), detail());
        }
    }
}
