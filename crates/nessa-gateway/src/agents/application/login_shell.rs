use crate::agents::domain::value_objects::SearchPath;
use nessa_types::agents::launch::ShellVariableRole;
use nessa_types::agents::AgentId;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CaptureRequest {
    roles: BTreeMap<String, ShellVariableRole>,
}

impl CaptureRequest {
    pub fn for_agents(agents: impl IntoIterator<Item = AgentId>) -> Self {
        let mut roles = BTreeMap::new();
        for agent in agents {
            for variable in agent.descriptor().launch.shell_environment {
                roles
                    .entry(variable.name.to_owned())
                    .and_modify(|role: &mut ShellVariableRole| *role = (*role).max(variable.role))
                    .or_insert(variable.role);
            }
        }
        Self { roles }
    }

    pub fn role(&self, name: &str) -> Option<ShellVariableRole> {
        self.roles.get(name).copied()
    }

    pub fn valued(&self) -> impl Iterator<Item = &str> {
        self.roles
            .iter()
            .filter(|(_, role)| **role != ShellVariableRole::Credential)
            .map(|(name, _)| name.as_str())
    }

    pub fn credentials(&self) -> impl Iterator<Item = &str> {
        self.roles
            .iter()
            .filter(|(_, role)| **role == ShellVariableRole::Credential)
            .map(|(name, _)| name.as_str())
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct ShellReport {
    pub path: SearchPath,
    pub values: BTreeMap<String, String>,
    pub credential_names: BTreeSet<String>,
}

impl std::fmt::Debug for ShellReport {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ShellReport")
            .field("values", &self.values.keys().collect::<Vec<_>>())
            .field("credential_names", &self.credential_names)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellError {
    TimedOut,
    TooMuchOutput,
    Failed,
    Cancelled,
}

#[derive(Debug, Default)]
pub struct CaptureCancel(AtomicBool);

impl CaptureCancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

pub trait LoginShell: Send + Sync {
    fn capture(
        &self,
        request: &CaptureRequest,
        cancel: &CaptureCancel,
    ) -> Result<ShellReport, ShellError>;
}
