//! What a launch on an account is handed (docs/design/agent-accounts.md,
//! "Launch").
//!
//! ```text
//! AgentAccounts::launch(agent, id) ──▶ AccountLaunch { kind, home }
//! account_environment(launch, process, credentials)
//!   default ──▶ unchanged
//!   folder  ──▶ every login variable removed ──▶ home variable = the account's folder
//!   apiKey  ──▶ every login variable removed ──▶ home variable = the account's folder
//!                                              ──▶ its key, read at each start
//! ```
//!
//! The agent ranks a login variable above the login in its home, so a launch
//! on an account hands it none: a kept key or a variable of the gateway's own
//! environment would otherwise run a Work chat on the default sign-in.

use std::{collections::BTreeMap, ffi::OsString, path::PathBuf};

use super::{AccountCommandError, AccountKey, AgentAccounts};
use nessa_types::agents::accounts::{AccountPresence, AgentAccountId};
use nessa_types::agents::{AccountKind, AgentId};

/// One account as a launch runs on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountLaunch {
    pub agent: AgentId,
    pub id: AgentAccountId,
    pub kind: AccountKind,
    /// The account's folder; none for `default`, which runs on the agent's
    /// own home.
    pub home: Option<PathBuf>,
    /// An `apiKey` account's key, the one credential the launch is handed.
    pub key: Option<AccountKey>,
}

impl AgentAccounts {
    /// How `agent` launches on its account `id` now.
    ///
    /// # Errors
    /// `NotFound` for an account with no row or of another agent,
    /// `NotActive` for one being removed, and `Unavailable` when the store
    /// cannot answer. Whether a chat may run on it is decided before this is
    /// asked; whether a process may start on it is admission's answer.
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

/// Where a launch learns how to run on an account: the registry.
pub trait AccountLaunches: Send + Sync {
    /// As [`AgentAccounts::launch`].
    ///
    /// # Errors
    /// As [`AgentAccounts::launch`].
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

/// No registry: every account other than `default` is unknown.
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

/// `process` and `credentials`, the environment and kept sign-in a launch of
/// `launch.agent` would start with on `default`, made into those of a launch
/// on `launch`'s account.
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
