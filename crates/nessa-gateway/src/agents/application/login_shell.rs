use nessa_login_shell::ShellQuestion;
pub use nessa_login_shell::{CaptureCancel, ShellError, ShellReport};
use nessa_types::agents::launch::ShellVariableRole;
use nessa_types::agents::AgentId;
use std::collections::BTreeMap;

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

    pub fn question(&self) -> ShellQuestion {
        ShellQuestion {
            valued: self.valued().map(str::to_owned).collect(),
            credentials: self.credentials().map(str::to_owned).collect(),
        }
    }
}

pub trait LoginShell: Send + Sync {
    fn capture(
        &self,
        request: &CaptureRequest,
        cancel: &CaptureCancel,
    ) -> Result<ShellReport, ShellError>;
}
