use std::path::PathBuf;

use super::{AccountCommandError, AccountLaunch, AgentAccounts};
use crate::agents::application::account_policy::{AccountCaller, AccountManagement};
use nessa_types::agents::accounts::{AccountPresence, AgentAccountId};
use nessa_types::agents::{AccountKind, AgentId};

/// The most words after the program a sign-in answers, as the wire bounds
/// them; every agent's `terminal_sign_in` fits (checked by a test).
pub const MAX_SIGN_IN_ARGS: usize = 16;

/// The variables a sign-in answers: the agent's home variable only.
pub const SIGN_IN_VARIABLES: usize = 1;

/// The program an agent's sign-in runs, as this gateway would run the agent.
pub trait AgentPrograms: Send + Sync {
    /// The absolute path of `agent`'s own program; `Ok(None)` when this
    /// gateway has none installed.
    ///
    /// # Errors
    /// `ProgramUnknown` when the install record cannot be read.
    fn program(&self, agent: AgentId) -> Result<Option<PathBuf>, ProgramUnknown>;

    fn account_sign_in(&self, account: &AccountLaunch) -> AccountSignIn {
        AccountSignIn {
            provider: SignInProvider::Unknown,
            home: account.home.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignInProvider {
    Own,
    ThirdParty,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountSignIn {
    pub provider: SignInProvider,
    pub home: Option<PathBuf>,
}

/// The install record could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProgramUnknown;

/// No programs: every sign-in is refused as not installed.
pub struct NoAgentPrograms;

impl AgentPrograms for NoAgentPrograms {
    fn program(&self, _: AgentId) -> Result<Option<PathBuf>, ProgramUnknown> {
        Ok(None)
    }
}

/// The command a person runs to sign a folder account in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignInCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
    /// Each variable and its value, in order.
    pub environment: Vec<(String, PathBuf)>,
}

impl AgentAccounts {
    pub fn sign_in_command(
        &self,
        caller: &AccountCaller,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<SignInCommand, AccountCommandError> {
        let row = self.admitted(caller, AccountManagement::SignIn, agent, id)?;
        if row.presence() != AccountPresence::Active {
            return Err(AccountCommandError::NotActive);
        }
        let Some(descriptor) = nessa_types::agents::vendors::compiled(agent) else {
            return Err(AccountCommandError::KindNotOffered);
        };
        let home_variable = descriptor.launch.account_home;
        let home = match row.kind() {
            AccountKind::Default => None,
            AccountKind::Folder if home_variable.is_some() => Some(self.folders.path(agent, id)),
            AccountKind::Folder | AccountKind::ApiKey => {
                return Err(AccountCommandError::KindNotOffered)
            }
        };
        let mut words = descriptor.terminal_sign_in.split_whitespace();
        words.next();
        let args: Vec<String> = words.map(str::to_owned).collect();
        if args.len() > MAX_SIGN_IN_ARGS {
            return Err(AccountCommandError::KindNotOffered);
        }
        let seen = self.programs.account_sign_in(&AccountLaunch {
            agent,
            id: id.clone(),
            kind: row.kind(),
            home: home.clone(),
            key: None,
        });
        if seen.provider == SignInProvider::ThirdParty {
            return Err(AccountCommandError::SignsInWithItsProvider);
        }
        let program = self
            .programs
            .program(agent)
            .map_err(|ProgramUnknown| AccountCommandError::Unavailable)?
            .ok_or(AccountCommandError::NotInstalled)?;
        if seen.provider == SignInProvider::Unknown {
            return Err(AccountCommandError::ProviderUnanswered);
        }
        let account_home = match row.kind() {
            AccountKind::Folder => home,
            AccountKind::Default | AccountKind::ApiKey => seen.home,
        };
        let environment = home_variable
            .zip(account_home)
            .map(|(variable, home)| (variable.to_owned(), home))
            .into_iter()
            .take(SIGN_IN_VARIABLES)
            .collect();
        Ok(SignInCommand {
            program,
            args,
            environment,
        })
    }
}

#[cfg(test)]
mod bounds {
    use super::MAX_SIGN_IN_ARGS;

    #[test]
    fn every_agents_sign_in_words_fit_the_answer() {
        for agent in nessa_types::agents::vendors::ids() {
            let words = nessa_types::agents::vendors::compiled(agent)
                .expect("compiled")
                .terminal_sign_in
                .split_whitespace()
                .count();
            assert!(
                words >= 1 && words - 1 <= MAX_SIGN_IN_ARGS,
                "{}",
                agent.name()
            );
        }
    }
}
