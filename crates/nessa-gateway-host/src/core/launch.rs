use std::path::{Path, PathBuf};

use crate::cli::entrypoint::Command;
use crate::env::Environment;

#[derive(Debug, PartialEq, Eq)]
pub enum Launch {
    Managed(Managed),
    Standalone,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Managed {
    generation: String,
    logs: PathBuf,
}

impl Launch {
    pub fn from_system(command: &Command) -> Self {
        Self::resolve(
            command,
            Environment::service_generation_from_system(),
            Environment::log_directory_from_system().ok().flatten(),
        )
    }

    fn resolve(command: &Command, generation: Option<String>, logs: Option<PathBuf>) -> Self {
        match (command, generation, logs) {
            (Command::Desktop(_), Some(generation), Some(logs)) => {
                Self::Managed(Managed { generation, logs })
            }
            _ => Self::Standalone,
        }
    }

    pub fn forget_startup_failure(&self) {
        if let Self::Managed(managed) = self {
            super::startup_failure::forget(managed);
        }
    }

    pub fn managed(&self) -> Option<&Managed> {
        match self {
            Self::Managed(managed) => Some(managed),
            Self::Standalone => None,
        }
    }
}

impl Managed {
    pub fn generation(&self) -> &str {
        &self.generation
    }
    pub fn logs(&self) -> &Path {
        &self.logs
    }

    #[cfg(test)]
    pub fn new(generation: String, logs: PathBuf) -> Self {
        Self { generation, logs }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use crate::cli::entrypoint::parse;
    use crate::cli::entrypoint::{LocalProvisioning, ServerOptions};

    const GENERATION: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const RUNTIME: &str = "/Users/someone/Library/Application Support/Nessa/gateway-runtimes/x";

    #[cfg(unix)]
    fn registered_arguments() -> Vec<String> {
        ["server", "--desktop-runtime", RUNTIME]
            .into_iter()
            .map(String::from)
            .collect()
    }

    #[cfg(unix)]
    #[test]
    fn what_launchd_is_configured_to_run_resolves_to_a_managed_launch() {
        let command = parse(&registered_arguments()).expect("the plist's own arguments");
        assert_eq!(command, Command::Desktop(RUNTIME.into()));

        let logs = PathBuf::from("/Users/someone/.nessa/logs");
        let launch = Launch::resolve(&command, Some(GENERATION.into()), Some(logs.clone()));
        assert_eq!(
            launch,
            Launch::Managed(Managed::new(GENERATION.into(), logs.clone()))
        );
        let managed = launch.managed().expect("managed");
        assert_eq!(managed.generation(), GENERATION);
        assert_eq!(managed.logs(), logs);
    }

    #[test]
    fn a_registration_this_process_cannot_name_is_not_one_it_answers_for() {
        let command = Command::Desktop(RUNTIME.into());
        let logs = PathBuf::from("/Users/someone/.nessa/logs");
        for (generation, logs) in [
            (None, Some(logs.clone())),
            (Some(GENERATION.to_owned()), None),
            (None, None),
        ] {
            assert_eq!(
                Launch::resolve(&command, generation.clone(), logs.clone()),
                Launch::Standalone,
                "{generation:?} {logs:?}"
            );
        }
    }

    #[test]
    fn a_command_nobody_registered_is_never_a_managed_launch() {
        let logs = PathBuf::from("/Users/someone/.nessa/logs");
        for command in [
            Command::Server(ServerOptions::new(LocalProvisioning::Manual)),
            Command::Server(ServerOptions::new(LocalProvisioning::Automatic)),
            Command::Help,
            Command::Offline(vec!["auth".into(), "init".into()]),
            Command::Doctor {
                credential_file: None,
            },
        ] {
            assert_eq!(
                Launch::resolve(&command, Some(GENERATION.into()), Some(logs.clone())),
                Launch::Standalone,
                "{command:?}"
            );
            assert_eq!(
                Launch::from_system(&command),
                Launch::Standalone,
                "{command:?}"
            );
        }
    }

    #[test]
    fn a_standalone_launch_has_no_registration_to_act_for() {
        assert_eq!(Launch::Standalone.managed(), None);
    }
}
