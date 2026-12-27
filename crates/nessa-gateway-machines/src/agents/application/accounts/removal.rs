use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use super::{
    AccountCommandError, AccountLease, AgentAccounts, ChangedBy, MarkedRemoving, ProgramUnknown,
};
use crate::agents::application::account_policy::{AccountCaller, AccountManagement};
use crate::agents::domain::accounts::{AccountState, AgentAccount};
use nessa_types::agents::accounts::AgentAccountId;
use nessa_types::agents::launch::{OpeningLease, OpeningPurpose};
use nessa_types::agents::{AccountKind, AgentId};

pub const REMOVAL_RECHECK: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogoutOutcome {
    Done,
    Failed,
    Skipped,
}

pub trait IdleHarnesses: Send + Sync {
    fn suspend_idle(&self, agent: AgentId, id: &AgentAccountId);
}

pub struct NoIdleHarnesses;

impl IdleHarnesses for NoIdleHarnesses {
    fn suspend_idle(&self, _: AgentId, _: &AgentAccountId) {}
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignOutCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub home: (String, PathBuf),
    pub removed: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignOutFailed;

pub trait AccountSignOut: Send + Sync {
    fn sign_out(
        &self,
        command: &SignOutCommand,
        lease: &mut dyn OpeningLease,
    ) -> Result<(), SignOutFailed>;
}

pub struct NoAccountSignOut;

impl AccountSignOut for NoAccountSignOut {
    fn sign_out(&self, _: &SignOutCommand, _: &mut dyn OpeningLease) -> Result<(), SignOutFailed> {
        Err(SignOutFailed)
    }
}

pub(super) struct RemovalParts {
    pub(super) idle: Arc<dyn IdleHarnesses>,
    pub(super) sign_out: Arc<dyn AccountSignOut>,
    running: Mutex<std::collections::BTreeSet<(AgentId, AgentAccountId)>>,
}

impl Default for RemovalParts {
    fn default() -> Self {
        Self {
            idle: Arc::new(NoIdleHarnesses),
            sign_out: Arc::new(NoAccountSignOut),
            running: Mutex::default(),
        }
    }
}

struct Running<'a> {
    parts: &'a RemovalParts,
    key: (AgentId, AgentAccountId),
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.parts
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.key);
    }
}

impl AgentAccounts {
    #[must_use]
    pub fn with_removal(
        mut self,
        idle: Arc<dyn IdleHarnesses>,
        sign_out: Arc<dyn AccountSignOut>,
    ) -> Self {
        self.removal.idle = idle;
        self.removal.sign_out = sign_out;
        self
    }

    pub fn remove(
        &self,
        caller: &AccountCaller,
        agent: AgentId,
        id: &AgentAccountId,
        expected_revision: u64,
    ) -> Result<AgentAccount, AccountCommandError> {
        let row = self.admitted(caller, AccountManagement::Remove, agent, id)?;
        if row.kind() == AccountKind::Default {
            return Err(AccountCommandError::Forbidden);
        }
        let _changing = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let _leases = self.leases.lock();
        match self
            .store
            .mark_removing(&self.changed_by(caller), agent, id, expected_revision)?
        {
            MarkedRemoving::Committed(account) | MarkedRemoving::AlreadyRemoving(account) => {
                Ok(account)
            }
            MarkedRemoving::NotFound => Err(AccountCommandError::NotFound),
            MarkedRemoving::RevisionMoved(now) => Err(AccountCommandError::RevisionMoved(now)),
        }
    }

    pub fn removals_left(&self) -> Result<Vec<(AgentId, AgentAccountId)>, AccountCommandError> {
        Ok(self
            .store
            .removing()?
            .into_iter()
            .map(|row| (row.agent(), row.id().clone()))
            .collect())
    }

    pub fn finish_removal(
        self: &Arc<Self>,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<Option<LogoutOutcome>, AccountCommandError> {
        let key = (agent, id.clone());
        if !self
            .removal
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key.clone())
        {
            return Ok(None);
        }
        let _running = Running {
            parts: &self.removal,
            key,
        };
        let Some(row) = self.store.found(agent, id)? else {
            self.folders.delete(agent, id)?;
            return Ok(Some(LogoutOutcome::Skipped));
        };
        if row.state() != AccountState::Removing {
            return Err(AccountCommandError::NotActive);
        }
        self.removal.idle.suspend_idle(agent, id);
        let Some(mut lease) = self.sole_lease(agent, id)? else {
            self.folders.delete(agent, id)?;
            return Ok(Some(LogoutOutcome::Skipped));
        };
        let logout = match self.sign_out_command(&row)? {
            Some(command) => match self.removal.sign_out.sign_out(&command, &mut lease) {
                Ok(()) => LogoutOutcome::Done,
                Err(SignOutFailed) => {
                    tracing::warn!(
                        agent = agent.name(),
                        "an account's sign-out failed; the vendor's login named for its \
                         folder may remain"
                    );
                    LogoutOutcome::Failed
                }
            },
            None => LogoutOutcome::Skipped,
        };
        drop(lease);
        let Some(settled) = self.sole_lease(agent, id)? else {
            self.folders.delete(agent, id)?;
            return Ok(Some(logout));
        };
        drop(settled);
        {
            let _changing = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
            self.folders.delete(agent, id)?;
            if row.kind() == AccountKind::ApiKey {
                self.keys
                    .delete(agent, id)
                    .map_err(|_| AccountCommandError::Unavailable)?;
            }
            self.store
                .delete_removed(&removed_by(&row, self)?, agent, id, logout)?;
        }
        self.folders.delete(agent, id)?;
        Ok(Some(logout))
    }

    fn sole_lease(
        self: &Arc<Self>,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<Option<AccountLease>, AccountCommandError> {
        loop {
            match self.admit(agent, id, OpeningPurpose::Logout) {
                Ok(lease) => return Ok(Some(lease)),
                Err(refusal) if refusal.code == super::ACCOUNT_UNAVAILABLE => {
                    if self.store.found(agent, id)?.is_none() {
                        return Ok(None);
                    }
                    nessa_timer::clock::os::sleep(REMOVAL_RECHECK);
                }
                Err(_) => return Err(AccountCommandError::Unavailable),
            }
        }
    }

    fn sign_out_command(
        &self,
        row: &AgentAccount,
    ) -> Result<Option<SignOutCommand>, AccountCommandError> {
        let Some(descriptor) = nessa_types::agents::vendors::compiled(row.agent()) else {
            return Ok(None);
        };
        let launch = &descriptor.launch;
        let (AccountKind::Folder, Some(variable), Some(sign_out)) =
            (row.kind(), launch.account_home, launch.terminal_sign_out)
        else {
            return Ok(None);
        };
        let Some(program) = self
            .programs
            .program(row.agent())
            .map_err(|ProgramUnknown| AccountCommandError::Unavailable)?
        else {
            return Ok(None);
        };
        Ok(Some(SignOutCommand {
            program,
            args: sign_out
                .split_whitespace()
                .skip(1)
                .map(str::to_owned)
                .collect(),
            home: (
                variable.to_owned(),
                self.folders.path(row.agent(), row.id()),
            ),
            removed: launch
                .login_variables
                .iter()
                .map(|name| (*name).to_owned())
                .collect(),
        }))
    }
}

fn removed_by(
    row: &AgentAccount,
    accounts: &AgentAccounts,
) -> Result<ChangedBy, AccountCommandError> {
    Ok(ChangedBy {
        principal: row.owner().cloned().ok_or(AccountCommandError::Forbidden)?,
        role: "registry".to_owned(),
        surface: "removal".to_owned(),
        at_ms: (accounts.admission.now_ms)(),
    })
}
