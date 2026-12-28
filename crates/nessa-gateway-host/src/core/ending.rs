use std::process::ExitCode;

use super::restart::{self, Restart};
use super::{exit_code, startup_failure, Launch, RunError};

#[derive(Debug, PartialEq, Eq)]
pub struct Ending {
    pub status: u8,
    pub recorded: bool,
}

pub fn report(outcome: Result<(), RunError>, launch: &Launch) -> ExitCode {
    let ending = match &outcome {
        Ok(()) => {
            let ending = stopped(launch);
            tracing::info!(
                exit_code = ending.status,
                starts_again = ending.status != 0,
                "nessa stopped"
            );
            ending
        }
        Err(error) => {
            let ending = failed(error, launch);
            tracing::error!(
                %error,
                exit_code = ending.status,
                reason = exit_code::reason(error),
                restart = ?restart::restart(error),
                recorded = ending.recorded,
                "nessa failed"
            );
            ending
        }
    };
    ExitCode::from(ending.status)
}

fn stopped(launch: &Launch) -> Ending {
    Ending {
        status: match launch.managed() {
            Some(_) => exit_code::code(exit_code::STOPPED_ON_REQUEST),
            None => 0,
        },
        recorded: false,
    }
}

fn failed(error: &RunError, launch: &Launch) -> Ending {
    let retryable = Ending {
        status: exit_code::exit_code(error),
        recorded: false,
    };
    let (Restart::Pointless, Some(managed)) = (restart::restart(error), launch.managed()) else {
        return retryable;
    };
    match startup_failure::record(error, managed) {
        Ok(()) => Ending {
            status: 0,
            recorded: true,
        },
        Err(failure) => {
            tracing::error!(
                %failure,
                "could not record why the gateway stopped for good; leaving it retryable so it can still be recovered"
            );
            retryable
        }
    }
}

#[cfg(test)]
mod tests {
    use super::exit_code::{code, exit_code, STOPPED_ON_REQUEST};
    use super::startup_failure::record;
    use super::{failed, stopped, Ending, Launch, RunError};
    use crate::core::launch::Managed;
    use crate::env::{EnvironmentError, HOST};
    use nessa_auth::{
        application::credential_registry::CredentialRegistryAuditError,
        application::credential_registry::CredentialRegistryFault,
        application::credential_registry::CredentialRegistryStorageRole,
        application::credential_registry::LocalStoreError,
    };
    use std::io::{Error, ErrorKind};
    use std::path::{Path, PathBuf};

    const GENERATION: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const RECORD: &str = "gateway-startup-failure.json";

    fn managed(home: &Path) -> Launch {
        Launch::Managed(Managed::new(GENERATION.into(), home.join("logs")))
    }
    fn configuration() -> RunError {
        RunError::Environment(EnvironmentError::Empty { variable: HOST })
    }
    fn taken_port() -> RunError {
        RunError::Bind {
            addr: "127.0.0.1:7420".into(),
            source: Error::from(ErrorKind::AddrInUse),
        }
    }
    fn obstructed() -> tempfile::TempDir {
        let home = tempfile::tempdir().expect("temporary directory");
        std::fs::write(home.path().join("logs"), b"not a directory").expect("obstruction");
        home
    }

    #[test]
    fn a_managed_gateway_asked_to_stop_is_not_asking_to_stay_stopped() {
        let home = tempfile::tempdir().expect("temporary directory");
        let ending = stopped(&managed(home.path()));
        assert_ne!(ending.status, 0);
        assert_eq!(ending.status, code(STOPPED_ON_REQUEST));
        assert!(!ending.recorded);
        assert!(!home.path().join("logs").join(RECORD).exists());

        assert_eq!(
            stopped(&Launch::Standalone),
            Ending {
                status: 0,
                recorded: false
            }
        );
    }

    #[test]
    fn a_failure_that_retrying_cannot_fix_stops_the_service_and_says_why_elsewhere() {
        let home = tempfile::tempdir().expect("temporary directory");
        let launch = managed(home.path());
        assert_eq!(
            failed(&RunError::registry(LocalStoreError::Corrupt, None), &launch),
            Ending {
                status: 0,
                recorded: true
            }
        );
        assert_eq!(
            failed(&taken_port(), &launch),
            Ending {
                status: exit_code(&taken_port()),
                recorded: false
            }
        );
        assert_ne!(
            failed(
                &RunError::Serve(Error::from(ErrorKind::BrokenPipe)),
                &launch
            )
            .status,
            0
        );
    }

    #[test]
    fn invalid_runtime_configuration_stops_the_service_and_says_why() {
        let home = tempfile::tempdir().expect("temporary directory");
        let error = RunError::RuntimeConfig("unknown field `tls`".into());
        assert_eq!(
            failed(&error, &managed(home.path())),
            Ending {
                status: 0,
                recorded: true
            }
        );
        let written: serde_json::Value = serde_json::from_slice(
            &std::fs::read(home.path().join("logs").join(RECORD)).expect("record"),
        )
        .expect("record is JSON");
        assert_eq!(written["reason"], "configuration");
    }

    #[test]
    fn a_command_nobody_supervises_never_reports_a_failure_as_success() {
        let standalone = failed(&configuration(), &Launch::Standalone);
        assert_eq!(
            standalone,
            Ending {
                status: exit_code(&configuration()),
                recorded: false
            }
        );
        assert_ne!(standalone.status, 0);

        let home = tempfile::tempdir().expect("temporary directory");
        assert_eq!(
            failed(&configuration(), &managed(home.path())),
            Ending {
                status: 0,
                recorded: true
            }
        );
    }

    #[test]
    fn a_failure_that_could_not_be_recorded_stays_retryable() {
        let home = obstructed();
        let corrupt = || RunError::registry(LocalStoreError::Corrupt, None);
        let ending = failed(&corrupt(), &managed(home.path()));
        assert!(!ending.recorded);
        assert_eq!(ending.status, exit_code(&corrupt()));
        assert_ne!(ending.status, 0);
    }

    #[test]
    fn refusal_audit_delivery_never_substitutes_for_managed_recovery_evidence() {
        let home = tempfile::tempdir().expect("temporary directory");
        let launch = managed(home.path());
        let invalid = || LocalStoreError::InvalidRegistry {
            path: home.path().join("auth/credentials.v1.json"),
            fault: CredentialRegistryFault::UnsafeStorage(CredentialRegistryStorageRole::Registry),
        };

        for refusal_audit in [
            None,
            Some(CredentialRegistryAuditError::unavailable(
                "injected refusal audit failure",
            )),
        ] {
            let ending = failed(&RunError::registry(invalid(), refusal_audit), &launch);
            assert_eq!(
                ending,
                Ending {
                    status: 0,
                    recorded: true,
                }
            );
        }
        assert!(home.path().join("logs").join(RECORD).is_file());

        let obstructed = obstructed();
        let ending = failed(
            &RunError::registry(
                LocalStoreError::InvalidRegistry {
                    path: obstructed.path().join("auth/credentials.v1.json"),
                    fault: CredentialRegistryFault::UnsafeStorage(
                        CredentialRegistryStorageRole::Registry,
                    ),
                },
                None,
            ),
            &managed(obstructed.path()),
        );
        assert!(!ending.recorded);
        assert_eq!(ending.status, 28);
    }

    #[test]
    fn a_standalone_run_leaves_a_registration_s_recovery_record_alone() {
        let home = tempfile::tempdir().expect("temporary directory");
        let registered = managed(home.path());
        record(
            &RunError::registry(LocalStoreError::Corrupt, None),
            registered.managed().expect("managed"),
        )
        .expect("record published");
        let path: PathBuf = home.path().join("logs").join(RECORD);
        let published = std::fs::read(&path).expect("record");

        Launch::Standalone.forget_startup_failure();
        let ending = failed(&configuration(), &Launch::Standalone);

        assert_eq!(std::fs::read(&path).expect("record"), published);
        assert!(!ending.recorded);
        assert_ne!(ending.status, 0);
        assert!(String::from_utf8_lossy(&published).contains(GENERATION));
    }
}
