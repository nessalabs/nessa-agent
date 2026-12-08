//! The command that signs a folder account in (docs/design/agent-accounts.md,
//! "Signing in").
//!
//! ```text
//! agentAccount.signInCommand ──▶ AgentAccounts::sign_in_command
//!   ──▶ the caller may sign it in? (policy `signIn`)
//!   ──▶ a folder account, active?
//!   ──▶ the agent's own program, as this gateway runs it
//!   ──▶ program + its sign-in words + home variable = the account's folder
//! ```
//!
//! Nessa never sees the login: the person runs the agent's own sign-in in a
//! terminal, and the agent writes its login into the account's folder. The
//! folder is spelled exactly as a launch on the account spells it, so the
//! agent finds the login the next chat starts with.

use std::path::PathBuf;

use super::{AccountCommandError, AgentAccounts};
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
    /// The command that signs `caller`'s folder account `id` in.
    ///
    /// # Errors
    /// `NotFound` for no row, `Forbidden` when the policy refuses,
    /// `KindNotOffered` for an account that is not a folder account (or an
    /// agent with no home variable), `NotActive` for one being removed,
    /// `NotInstalled` when this gateway has no program for the agent, and
    /// `Unavailable` when the store or the install record cannot answer.
    pub fn sign_in_command(
        &self,
        caller: &AccountCaller,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<SignInCommand, AccountCommandError> {
        let row = self.admitted(caller, AccountManagement::SignIn, agent, id)?;
        if row.kind() != AccountKind::Folder {
            return Err(AccountCommandError::KindNotOffered);
        }
        if row.presence() != AccountPresence::Active {
            return Err(AccountCommandError::NotActive);
        }
        let descriptor = agent.descriptor();
        let variable = descriptor
            .launch
            .account_home
            .ok_or(AccountCommandError::KindNotOffered)?;
        let mut words = descriptor.terminal_sign_in.split_whitespace();
        words.next();
        let args: Vec<String> = words.map(str::to_owned).collect();
        if args.len() > MAX_SIGN_IN_ARGS {
            return Err(AccountCommandError::KindNotOffered);
        }
        let program = self
            .programs
            .program(agent)
            .map_err(|ProgramUnknown| AccountCommandError::Unavailable)?
            .ok_or(AccountCommandError::NotInstalled)?;
        let environment: [(String, PathBuf); SIGN_IN_VARIABLES] =
            [(variable.to_owned(), self.folders.path(agent, id))];
        Ok(SignInCommand {
            program,
            args,
            environment: environment.into(),
        })
    }
}

#[cfg(test)]
mod bounds {
    use super::MAX_SIGN_IN_ARGS;
    use nessa_types::agents::AgentId;

    #[test]
    fn every_agents_sign_in_words_fit_the_answer() {
        for agent in AgentId::ALL {
            let words = agent
                .descriptor()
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
