use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;

use nessa_auth::application::credential_registry::LocalStoreError;

use super::{error::NativeFailure, RunError};

const CODES_JSON: &str = include_str!("../../../../protocol/defaults/gateway-exit-codes.json");

pub const STOPPED_ON_REQUEST: &str = "stoppedOnRequest";

#[derive(Debug, Deserialize)]
struct GatewayExitCodes {
    codes: BTreeMap<String, u8>,
}

static CODES: LazyLock<GatewayExitCodes> = LazyLock::new(|| {
    serde_json::from_str(CODES_JSON).expect("protocol/defaults/gateway-exit-codes.json must parse")
});

pub fn reason(error: &RunError) -> &'static str {
    match error {
        RunError::Environment(_) | RunError::RuntimeConfig(_) => "configuration",
        RunError::Registry(failure) if matches!(failure.primary(), LocalStoreError::Locked) => {
            "alreadyRunning"
        }
        RunError::Registry(failure)
            if matches!(
                failure.primary(),
                LocalStoreError::Corrupt
                    | LocalStoreError::InvalidRegistry { .. }
                    | LocalStoreError::Capacity
            ) =>
        {
            "credentialRegistryInvalid"
        }
        RunError::Registry(_) => "credentialRegistry",
        RunError::Dataset(_) => "datasetRefused",
        RunError::ReceiverJournal(_) => "receiverJournalMissing",
        RunError::Usage(_) => "usage",
        RunError::Authentication(_) => "authentication",
        RunError::Bind { source, .. } if source.kind() == std::io::ErrorKind::AddrInUse => {
            "portInUse"
        }
        RunError::Bind { .. } => "bind",
        RunError::Agent(_) => "agent",
        RunError::Runtime(_) => "runtime",
        RunError::Serve(_) => "serve",
        RunError::ServeAndShutdown(_) => "serveAndShutdown",
        RunError::Shutdown(_) => "shutdown",
        RunError::Native(NativeFailure::Listener(_)) => "serve",
        RunError::Native(NativeFailure::Bind { .. }) => "bind",
        RunError::Native(
            NativeFailure::Directory(_)
            | NativeFailure::PrivateState(_)
            | NativeFailure::Identity(_)
            | NativeFailure::Open(_),
        ) => "authentication",
        RunError::Restore(_) => "restoreNotAccepted",
        RunError::NamespaceInUse(_) => "alreadyRunning",
        RunError::ServiceRefused(_) => "serviceRefused",
        RunError::HostRefused(_) => "hostRefused",
    }
}

pub fn exit_code(error: &RunError) -> u8 {
    code(reason(error))
}

pub fn code(reason: &str) -> u8 {
    CODES
        .codes
        .get(reason)
        .copied()
        .filter(|code| *code != 0)
        .unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::ServeAndShutdown;
    use std::io::{Error, ErrorKind};

    #[test]
    fn each_fatal_reason_has_its_own_non_zero_code() {
        let codes: Vec<u8> = CODES.codes.values().copied().collect();
        assert!(codes.iter().all(|code| *code != 0));
        let mut distinct = codes.clone();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(distinct.len(), codes.len());
        for error in [
            RunError::Environment(crate::env::EnvironmentError::Empty {
                variable: crate::env::HOST,
            }),
            RunError::registry(LocalStoreError::Corrupt, None),
            RunError::registry(LocalStoreError::Locked, None),
            RunError::registry(
                LocalStoreError::Io(Error::from(ErrorKind::PermissionDenied)),
                None,
            ),
            RunError::Usage("unknown command".into()),
            RunError::dataset_refused(
                crate::core::Dataset::BrowserSessions,
                std::path::Path::new("browser-sessions.sqlite3"),
                std::io::Error::other("is not a journal record"),
            ),
            RunError::Authentication("setup".into()),
            RunError::RuntimeConfig("unknown field".into()),
            RunError::Agent("provider".into()),
            RunError::Runtime("missing bundled runtime file".into()),
            RunError::Bind {
                addr: "127.0.0.1:7420".into(),
                source: Error::from(ErrorKind::AddrInUse),
            },
            RunError::Bind {
                addr: "127.0.0.1:7420".into(),
                source: Error::from(ErrorKind::PermissionDenied),
            },
            RunError::Serve(Error::from(ErrorKind::BrokenPipe)),
            RunError::ServeAndShutdown(Box::new(ServeAndShutdown::new(
                Error::from(ErrorKind::BrokenPipe),
                None,
            ))),
            RunError::Shutdown(None),
            RunError::Native(NativeFailure::Directory(Error::from(
                ErrorKind::PermissionDenied,
            ))),
            RunError::Native(NativeFailure::Bind {
                address: "127.0.0.1:47650".parse().unwrap(),
                source: Error::from(ErrorKind::AddrInUse),
            }),
            RunError::Native(NativeFailure::Listener(ErrorKind::InvalidInput)),
            RunError::ReceiverJournal(super::super::MissingReceiverJournal::new(
                std::path::PathBuf::from("receiver-access/receiver-access.sqlite3"),
            )),
            RunError::Restore(
                "this backup is still quarantined and has not been accepted as the authority"
                    .into(),
            ),
            RunError::NamespaceInUse(std::path::PathBuf::from("/data/gateway.lock")),
            RunError::ServiceRefused("locked".into()),
            RunError::HostRefused("sshFailed".into()),
        ] {
            assert!(CODES.codes.contains_key(reason(&error)), "{error}");
            assert_eq!(exit_code(&error), CODES.codes[reason(&error)]);
        }
        assert!(CODES.codes.contains_key(STOPPED_ON_REQUEST));
        assert_eq!(code(STOPPED_ON_REQUEST), CODES.codes[STOPPED_ON_REQUEST]);
        assert_ne!(code(STOPPED_ON_REQUEST), 0);
        assert_eq!(code("somethingTheTableDoesNotName"), 1);
        let missing = RunError::ReceiverJournal(crate::core::MissingReceiverJournal::new(
            std::path::PathBuf::from("receiver-access/receiver-access.sqlite3"),
        ));
        assert_eq!(reason(&missing), "receiverJournalMissing");
        assert_eq!(exit_code(&missing), 35);
        assert_ne!(reason(&missing), "datasetRefused");
    }

    #[test]
    fn the_reasons_the_desktop_names_are_told_apart() {
        let registry = exit_code(&RunError::registry(LocalStoreError::Corrupt, None));
        let locked = exit_code(&RunError::registry(LocalStoreError::Locked, None));
        let taken = exit_code(&RunError::Bind {
            addr: "127.0.0.1:7420".into(),
            source: Error::from(ErrorKind::AddrInUse),
        });
        let refused = exit_code(&RunError::Bind {
            addr: "127.0.0.1:7420".into(),
            source: Error::from(ErrorKind::PermissionDenied),
        });
        let authentication = exit_code(&RunError::Authentication("setup".into()));
        for pair in [
            (registry, taken),
            (registry, authentication),
            (registry, locked),
            (taken, refused),
        ] {
            assert_ne!(pair.0, pair.1);
        }
        for code in [registry, locked, taken, refused, authentication] {
            assert_ne!(code, 1);
        }
    }
}
