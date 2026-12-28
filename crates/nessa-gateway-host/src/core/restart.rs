use nessa_auth::application::credential_registry::LocalStoreError;
use nessa_auth_pairing::{
    application::pairing::PairingStoreError, application::pairing::PrivateStateError,
};
use nessa_device_pairing::infrastructure::{GatewayIdentityError, PairingRuntimeError};

use super::{error::NativeFailure, RunError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restart {
    Worthwhile,
    Pointless,
}

pub fn restart(error: &RunError) -> Restart {
    match error {
        RunError::Environment(_) => Restart::Pointless,
        RunError::RuntimeConfig(_) => Restart::Pointless,
        RunError::Registry(failure)
            if matches!(
                failure.primary(),
                LocalStoreError::Corrupt
                    | LocalStoreError::InvalidRegistry { .. }
                    | LocalStoreError::Capacity
            ) =>
        {
            Restart::Pointless
        }
        RunError::Registry(failure) if matches!(failure.primary(), LocalStoreError::Locked) => {
            Restart::Worthwhile
        }
        RunError::Runtime(_) => Restart::Pointless,
        RunError::Dataset(_) => Restart::Pointless,
        RunError::ReceiverJournal(_) => Restart::Pointless,
        RunError::Usage(_) => Restart::Pointless,
        RunError::Native(
            NativeFailure::PrivateState(PrivateStateError::Corrupt | PrivateStateError::Conflict)
            | NativeFailure::Identity(
                GatewayIdentityError::PrivateState(
                    PrivateStateError::Corrupt | PrivateStateError::Conflict,
                )
                | GatewayIdentityError::Registry(
                    PairingStoreError::GatewayKeyHistoryExists
                    | PairingStoreError::PrivateState(
                        PrivateStateError::Corrupt | PrivateStateError::Conflict,
                    ),
                ),
            ),
        ) => Restart::Pointless,
        RunError::Native(NativeFailure::Open(PairingRuntimeError::Cleanup(error)))
            if error.recurs() =>
        {
            Restart::Pointless
        }
        RunError::Registry(_)
        | RunError::Authentication(_)
        | RunError::Agent(_)
        | RunError::Bind { .. }
        | RunError::Serve(_)
        | RunError::ServeAndShutdown(_)
        | RunError::Shutdown(_)
        | RunError::Native(_)
        | RunError::NamespaceInUse(_) => Restart::Worthwhile,
        RunError::Restore(_) => Restart::Pointless,
        RunError::ServiceRefused(_) | RunError::HostRefused(_) => Restart::Pointless,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::ServeAndShutdown;
    use crate::env::{EnvironmentError, HOST};
    use nessa_auth_pairing::domain::pairing::PairingError;
    use nessa_device_pairing::application::{CleanupError, ReceiverError};
    use std::io::{Error, ErrorKind};

    #[test]
    fn a_registry_this_build_cannot_read_is_not_worth_starting_for_again() {
        for error in [
            RunError::registry(LocalStoreError::Corrupt, None),
            RunError::registry(LocalStoreError::Capacity, None),
            RunError::Environment(EnvironmentError::Empty { variable: HOST }),
            RunError::RuntimeConfig("unknown field native.tls".into()),
            RunError::Runtime("missing bundled runtime file".into()),
            RunError::Usage("unknown command".into()),
            RunError::dataset_refused(
                crate::core::Dataset::BrowserSessions,
                std::path::Path::new("browser-sessions.sqlite3"),
                std::io::Error::other("is not a journal record"),
            ),
            RunError::Native(NativeFailure::Identity(GatewayIdentityError::Registry(
                PairingStoreError::GatewayKeyHistoryExists,
            ))),
            RunError::Native(NativeFailure::Identity(GatewayIdentityError::PrivateState(
                PrivateStateError::Corrupt,
            ))),
            RunError::Native(NativeFailure::Identity(GatewayIdentityError::PrivateState(
                PrivateStateError::Conflict,
            ))),
            RunError::Native(NativeFailure::PrivateState(PrivateStateError::Corrupt)),
            RunError::Native(NativeFailure::Open(PairingRuntimeError::Cleanup(
                CleanupError::Receiver(ReceiverError::Missing),
            ))),
            RunError::Native(NativeFailure::Open(PairingRuntimeError::Cleanup(
                CleanupError::Receiver(ReceiverError::Conflict),
            ))),
            RunError::Native(NativeFailure::Open(PairingRuntimeError::Cleanup(
                CleanupError::Enrollment(PairingStoreError::Domain(PairingError::Conflict)),
            ))),
            RunError::Native(NativeFailure::PrivateState(PrivateStateError::Conflict)),
            RunError::Native(NativeFailure::Identity(GatewayIdentityError::Registry(
                PairingStoreError::PrivateState(PrivateStateError::Corrupt),
            ))),
            RunError::Native(NativeFailure::Identity(GatewayIdentityError::Registry(
                PairingStoreError::PrivateState(PrivateStateError::Conflict),
            ))),
            RunError::ReceiverJournal(crate::core::MissingReceiverJournal::new(
                std::path::PathBuf::from("receiver-access/receiver-access.sqlite3"),
            )),
            RunError::Restore(
                "this backup is still quarantined and has not been accepted as the authority"
                    .into(),
            ),
        ] {
            assert_eq!(restart(&error), Restart::Pointless, "{error}");
        }
    }

    #[test]
    fn a_failure_that_can_clear_on_its_own_is_still_retried() {
        for error in [
            RunError::registry(LocalStoreError::Locked, None),
            RunError::registry(
                LocalStoreError::Io(Error::from(ErrorKind::PermissionDenied)),
                None,
            ),
            RunError::Bind {
                addr: "127.0.0.1:7420".into(),
                source: Error::from(ErrorKind::AddrInUse),
            },
            RunError::Serve(Error::from(ErrorKind::BrokenPipe)),
            RunError::ServeAndShutdown(Box::new(ServeAndShutdown::new(
                Error::from(ErrorKind::BrokenPipe),
                None,
            ))),
            RunError::Shutdown(None),
            RunError::Authentication("setup".into()),
            RunError::Agent("provider".into()),
            RunError::Native(NativeFailure::Listener(ErrorKind::InvalidInput)),
            RunError::Native(NativeFailure::Bind {
                address: "127.0.0.1:47650".parse().unwrap(),
                source: Error::from(ErrorKind::AddrInUse),
            }),
            RunError::Native(NativeFailure::PrivateState(PrivateStateError::Locked)),
            RunError::Native(NativeFailure::Open(PairingRuntimeError::Cleanup(
                CleanupError::Receiver(ReceiverError::Unavailable),
            ))),
            RunError::Native(NativeFailure::Open(PairingRuntimeError::Cleanup(
                CleanupError::Enrollment(PairingStoreError::StageOccupied),
            ))),
            RunError::Native(NativeFailure::Identity(GatewayIdentityError::PrivateState(
                PrivateStateError::Unavailable,
            ))),
            RunError::Native(NativeFailure::Identity(GatewayIdentityError::Registry(
                PairingStoreError::Unavailable,
            ))),
            RunError::Native(NativeFailure::Identity(GatewayIdentityError::Registry(
                PairingStoreError::PrivateState(PrivateStateError::Locked),
            ))),
            RunError::Native(NativeFailure::Directory(Error::from(
                ErrorKind::PermissionDenied,
            ))),
        ] {
            assert_eq!(restart(&error), Restart::Worthwhile, "{error}");
        }
    }

    #[test]
    fn one_classifier_decides_retry_and_relaunch() {
        use nessa_auth_pairing::application::pairing::PairingWorkerFault;
        use nessa_device_pairing::application::ActivationError;
        let stores = [
            PairingStoreError::StageOccupied,
            PairingStoreError::GatewayKeyHistoryExists,
            PairingStoreError::PrivateState(PrivateStateError::Corrupt),
            PairingStoreError::PrivateState(PrivateStateError::Conflict),
            PairingStoreError::PrivateState(PrivateStateError::Locked),
            PairingStoreError::PrivateState(PrivateStateError::Unavailable),
            PairingStoreError::PrivateState(PrivateStateError::Uncertain),
            PairingStoreError::WorkerFault(PairingWorkerFault::Panic),
            PairingStoreError::WorkerFault(PairingWorkerFault::Cancelled),
            PairingStoreError::StaleRevision,
            PairingStoreError::NotFound,
            PairingStoreError::Unavailable,
        ]
        .into_iter()
        .chain(
            [
                PairingError::Invalid,
                PairingError::Conflict,
                PairingError::Ineligible,
                PairingError::WrongActor,
                PairingError::Expired,
                PairingError::Capacity,
                PairingError::AttemptsExhausted,
                PairingError::AvailableSlotOccupied,
                PairingError::StaleGeneration,
            ]
            .map(PairingStoreError::Domain),
        )
        .map(CleanupError::Enrollment);
        let receivers = [
            ReceiverError::Unavailable,
            ReceiverError::Conflict,
            ReceiverError::Missing,
            ReceiverError::Exhausted,
            ReceiverError::NotPaired,
        ]
        .map(CleanupError::Receiver);
        for error in stores.chain(receivers) {
            let relaunch = restart(&RunError::Native(NativeFailure::Open(
                PairingRuntimeError::Cleanup(error),
            )));
            let retry = ActivationError::Cleanup(error).retryable();
            assert_eq!(relaunch == Restart::Worthwhile, retry, "{error:?}");
            assert_eq!(retry, !error.recurs(), "{error:?}");
        }
        for (error, recurs) in [
            (PairingError::Invalid, false),
            (PairingError::Capacity, true),
            (PairingError::AvailableSlotOccupied, true),
            (PairingError::Conflict, true),
            (PairingError::Ineligible, true),
            (PairingError::StaleGeneration, true),
        ] {
            let cleanup = CleanupError::Enrollment(PairingStoreError::Domain(error));
            assert_eq!(cleanup.recurs(), recurs, "{error:?}");
        }
        use nessa_auth::application::ports::AccessError;
        use nessa_device_pairing::application::OwnerError;
        for (error, retryable) in [
            (AccessError::CredentialExpired, true),
            (AccessError::InactiveMembership, true),
            (AccessError::Unavailable, true),
            (AccessError::Denied, false),
            (AccessError::CredentialRevoked, false),
        ] {
            assert_eq!(
                ActivationError::Owner(OwnerError::Authorization(error)).retryable(),
                retryable,
                "{error:?}"
            );
        }
    }
}
