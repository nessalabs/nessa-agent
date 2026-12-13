use std::{
    collections::BTreeMap,
    error::Error,
    fmt,
    path::{Component, Path, PathBuf},
};

use nessa_agent_credentials::{CredentialNamespace, CredentialNamespaceError};

/// Validated durable inputs for one packaged gateway service definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceConfiguration {
    namespace: CredentialNamespace,
    data_root: PathBuf,
    port: u16,
    agent_directories: AgentDirectories,
}

/// The directories the service definition hands its agents, by the variable
/// an agent descriptor inherits them under.
pub type AgentDirectories = BTreeMap<&'static str, PathBuf>;

/// The descriptor variable spelled `name`, when an agent inherits one.
pub fn agent_directory_variable(name: &str) -> Option<&'static str> {
    nessa_types::agents::vendors::descriptors()
        .flat_map(|agent| agent.launch.inherited_environment)
        .copied()
        .find(|variable| *variable == name)
}

impl ServiceConfiguration {
    pub fn new(
        stage: String,
        data_root: PathBuf,
        instance: Option<String>,
        port: u16,
        agent_directories: AgentDirectories,
    ) -> Result<Self, ServiceConfigurationError> {
        let namespace = CredentialNamespace::new(stage, instance)
            .map_err(ServiceConfigurationError::Namespace)?;
        if !normalized_absolute(&data_root) {
            return Err(ServiceConfigurationError::DataRoot);
        }
        if port == 0 {
            return Err(ServiceConfigurationError::Port);
        }
        if let Some((variable, _)) = agent_directories.iter().find(|(variable, directory)| {
            agent_directory_variable(variable).is_none() || !normalized_absolute(directory)
        }) {
            return Err(ServiceConfigurationError::AgentDirectory(variable));
        }
        Ok(Self {
            namespace,
            data_root,
            port,
            agent_directories,
        })
    }

    /// A new configuration with only the agent directories replaced, checked
    /// as [`Self::new`] checks them.
    #[cfg(any(target_os = "linux", all(test, target_os = "macos")))]
    pub fn with_agent_directories(
        self,
        agent_directories: AgentDirectories,
    ) -> Result<Self, ServiceConfigurationError> {
        let stage = self.stage().to_owned();
        let instance = self.instance().map(str::to_owned);
        Self::new(
            stage,
            self.data_root,
            instance,
            self.port,
            agent_directories,
        )
    }

    pub fn stage(&self) -> &str {
        self.namespace.stage()
    }

    pub fn instance(&self) -> Option<&str> {
        self.namespace.instance()
    }

    pub fn credential_namespace(&self) -> &CredentialNamespace {
        &self.namespace
    }

    pub fn data_root(&self) -> &Path {
        &self.data_root
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    pub fn agent_directories(&self) -> &AgentDirectories {
        &self.agent_directories
    }
}

fn normalized_absolute(path: &Path) -> bool {
    path.is_absolute()
        && path
            .components()
            .all(|component| !matches!(component, Component::CurDir | Component::ParentDir))
}

#[derive(Debug)]
pub enum ServiceConfigurationError {
    Namespace(CredentialNamespaceError),
    DataRoot,
    Port,
    AgentDirectory(&'static str),
}

impl fmt::Display for ServiceConfigurationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Namespace(_) => {
                formatter.write_str("gateway namespace must contain safe nonempty components")
            }
            Self::DataRoot => {
                formatter.write_str("gateway data root must be absolute and normalized")
            }
            Self::Port => formatter.write_str("gateway port must be nonzero"),
            Self::AgentDirectory(variable) => write!(
                formatter,
                "{variable} must be an agent directory that is absolute and normalized"
            ),
        }
    }
}

impl Error for ServiceConfigurationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Namespace(source) => Some(source),
            Self::DataRoot | Self::Port | Self::AgentDirectory(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn absolute(name: &str) -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(format!(r"C:\{name}"))
        } else {
            PathBuf::from(format!("/{name}"))
        }
    }

    #[test]
    fn rejects_non_durable_service_inputs() {
        let none = AgentDirectories::new;
        assert!(
            ServiceConfiguration::new("../prod".into(), absolute("nessa"), None, 7420, none())
                .is_err()
        );
        assert!(
            ServiceConfiguration::new("prod".into(), "relative".into(), None, 7420, none())
                .is_err()
        );
        assert!(ServiceConfiguration::new(
            "prod".into(),
            absolute("nessa"),
            None,
            7420,
            AgentDirectories::from([("CLAUDE_CONFIG_DIR", "relative".into())]),
        )
        .is_err());
        assert!(ServiceConfiguration::new(
            "prod".into(),
            absolute("nessa"),
            None,
            7420,
            AgentDirectories::from([("HOME", absolute("elsewhere"))]),
        )
        .is_err());
    }

    #[test]
    fn every_inherited_variable_of_every_agent_is_an_agent_directory() {
        for agent in nessa_types::agents::vendors::descriptors() {
            for variable in agent.launch.inherited_environment {
                assert_eq!(agent_directory_variable(variable), Some(*variable));
                assert!(ServiceConfiguration::new(
                    "prod".into(),
                    absolute("nessa"),
                    None,
                    7420,
                    AgentDirectories::from([(*variable, absolute("agent"))]),
                )
                .is_ok());
            }
        }
        assert_eq!(agent_directory_variable("PATH"), None);
    }
}
