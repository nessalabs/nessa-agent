use std::{collections::BTreeMap, ffi::OsString, path::PathBuf};

use super::{AccountCommandError, AccountKey, AgentAccounts};
use nessa_types::agents::accounts::{AccountPresence, AgentAccountId};
use nessa_types::agents::{AccountKind, AgentId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountLaunch {
    pub agent: AgentId,
    pub id: AgentAccountId,
    pub kind: AccountKind,
    pub home: Option<PathBuf>,
    pub key: Option<AccountKey>,
}

impl AgentAccounts {
    pub fn launch(
        &self,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<AccountLaunch, AccountCommandError> {
        let row = self
            .store
            .found(agent, id)?
            .ok_or(AccountCommandError::NotFound)?;
        if row.presence() != AccountPresence::Active {
            return Err(AccountCommandError::NotActive);
        }
        let home = (row.kind() != AccountKind::Default).then(|| self.folders.path(agent, id));
        let key = (row.kind() == AccountKind::ApiKey).then(|| self.key_of(agent, id));
        Ok(AccountLaunch {
            agent,
            id: id.clone(),
            kind: row.kind(),
            home,
            key,
        })
    }
}

pub trait AccountLaunches: Send + Sync {
    fn launch(
        &self,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<AccountLaunch, AccountCommandError>;
}

impl AccountLaunches for AgentAccounts {
    fn launch(
        &self,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<AccountLaunch, AccountCommandError> {
        AgentAccounts::launch(self, agent, id)
    }
}

pub struct NoAccountLaunches;

impl AccountLaunches for NoAccountLaunches {
    fn launch(
        &self,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<AccountLaunch, AccountCommandError> {
        if id.is_default() {
            return Ok(AccountLaunch {
                agent,
                id: id.clone(),
                kind: AccountKind::Default,
                home: None,
                key: None,
            });
        }
        Err(AccountCommandError::NotFound)
    }
}

pub fn account_environment(
    launch: &AccountLaunch,
    process: &mut BTreeMap<OsString, OsString>,
    credentials: &mut BTreeMap<OsString, OsString>,
) {
    let Some(home) = &launch.home else {
        return;
    };
    let Some(descriptor) = nessa_types::agents::vendors::compiled(launch.agent) else {
        return;
    };
    let facts = &descriptor.launch;
    let selectors = facts
        .shell_environment
        .iter()
        .filter(|variable| {
            variable.role != nessa_types::agents::launch::ShellVariableRole::Plumbing
        })
        .map(|variable| variable.name);
    for variable in facts.login_variables.iter().copied().chain(selectors) {
        process.remove(std::ffi::OsStr::new(variable));
        credentials.remove(std::ffi::OsStr::new(variable));
    }
    if let Some(variable) = facts.account_home {
        process.insert(variable.into(), home.clone().into_os_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_kind_of(agent: AgentId) -> impl Iterator<Item = AccountKind> {
        nessa_types::agents::vendors::compiled(agent)
            .expect("compiled")
            .account_kinds
            .iter()
            .copied()
    }

    fn launch_of(agent: AgentId, kind: AccountKind) -> AccountLaunch {
        let id = if kind == AccountKind::Default {
            AgentAccountId::default_account()
        } else {
            AgentAccountId::parse("acct_abcdefghij").expect("id")
        };
        AccountLaunch {
            agent,
            home: (kind != AccountKind::Default).then(|| PathBuf::from("/accounts/a b/acct")),
            id,
            kind,
            key: None,
        }
    }

    fn everything(agent: AgentId) -> BTreeMap<OsString, OsString> {
        let facts = &nessa_types::agents::vendors::compiled(agent)
            .expect("compiled")
            .launch;
        facts
            .login_variables
            .iter()
            .chain(facts.inherited_environment)
            .chain(
                facts
                    .shell_environment
                    .iter()
                    .map(|variable| &variable.name),
            )
            .chain(&["HOME", "PATH"])
            .map(|variable| (OsString::from(variable), OsString::from("gateway's")))
            .collect()
    }

    #[test]
    fn spec_launch_on_default_is_the_launch_as_it_was() {
        for agent in nessa_types::agents::vendors::ids() {
            let mut process = everything(agent);
            let mut credentials = everything(agent);
            account_environment(
                &launch_of(agent, AccountKind::Default),
                &mut process,
                &mut credentials,
            );
            assert_eq!(process, everything(agent), "{}", agent.name());
            assert_eq!(credentials, everything(agent), "{}", agent.name());
        }
    }

    #[test]
    fn spec_launch_on_an_account_hands_no_login_or_provider_variable_and_points_home_at_its_folder()
    {
        for agent in nessa_types::agents::vendors::ids() {
            for kind in every_kind_of(agent).filter(|kind| *kind != AccountKind::Default) {
                let mut process = everything(agent);
                let mut credentials = everything(agent);
                account_environment(&launch_of(agent, kind), &mut process, &mut credentials);
                let facts = &nessa_types::agents::vendors::compiled(agent)
                    .expect("compiled")
                    .launch;
                for variable in facts.login_variables {
                    assert!(!process.contains_key(std::ffi::OsStr::new(variable)));
                    assert!(!credentials.contains_key(std::ffi::OsStr::new(variable)));
                }
                let home = facts.account_home.expect("an account's home variable");
                assert_eq!(
                    process.get(std::ffi::OsStr::new(home)),
                    Some(&OsString::from("/accounts/a b/acct")),
                    "{} {kind:?}",
                    agent.name()
                );
                for (variable, value) in everything(agent) {
                    let login = facts.login_variables.iter().any(|login| variable == *login);
                    let provider = facts.shell_environment.iter().any(|shell| {
                        variable == shell.name
                            && shell.role
                                != nessa_types::agents::launch::ShellVariableRole::Plumbing
                    });
                    if variable == "AWS_CONFIG_FILE" || variable == "AWS_SHARED_CREDENTIALS_FILE" {
                        assert!(provider, "{variable:?} is the person's provider file");
                    }
                    if provider {
                        assert!(
                            !process.contains_key(&variable),
                            "{variable:?} left the gateway's provider on an account"
                        );
                        assert!(!credentials.contains_key(&variable));
                    } else if !login && variable != home {
                        assert_eq!(process.get(&variable), Some(&value), "kept {variable:?}");
                    }
                }
            }
        }
    }
}
