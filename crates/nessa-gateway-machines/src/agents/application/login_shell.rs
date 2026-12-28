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
        for descriptor in agents
            .into_iter()
            .filter_map(nessa_types::agents::vendors::compiled)
        {
            let declared = descriptor
                .launch
                .shell_environment
                .iter()
                .map(|variable| (variable.name, variable.role));
            let signs_in = descriptor
                .launch
                .login_variables
                .iter()
                .map(|name| (*name, ShellVariableRole::Credential));
            for (name, declared_role) in declared.chain(signs_in) {
                roles
                    .entry(name.to_owned())
                    .and_modify(|role: &mut ShellVariableRole| *role = (*role).max(declared_role))
                    .or_insert(declared_role);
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
