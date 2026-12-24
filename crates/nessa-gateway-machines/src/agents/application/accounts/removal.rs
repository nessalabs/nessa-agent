//! Removing an account (docs/design/agent-accounts.md, "Remove"; state page
//! docs/state/services/gateway/agent-accounts.md: `MarkRemoving`, `Suspend`,
//! `Logout`, `Delete`, `SweepAfter`).
//!
//! ```text
//! agentAccounts.delete ──▶ AgentAccounts::remove ─[change lock, lease lock]─▶ row removing
//!   (admission now refuses every opening on it but its logout)
//! AgentAccounts::finish_removal (in the background, and again after a restart)
//!   ──▶ idle harnesses on it suspended
//!   ──▶ logout admitted once no other lease or older group holds it (wait, look again)
//!   ──▶ folder account: the agent's own sign-out on its folder ──▶ done | failed | skipped
//!   ─[change lock]─▶ folder deleted, key deleted, row deleted with how the logout ended
//!   ──▶ its own folder path swept again
//! ```
//!
//! The mark takes the lease lock admission checks presence under
//! (`AtomicLease`), and the change lock a key change takes (`Locking`), so no
//! opening is granted and no key is written after it. Only the removed
//! account's own path is swept afterwards: another folder with no row may be
//! an add still in flight.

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

/// How long a waiting removal leaves the account before it looks again for
/// leases and older process groups.
pub const REMOVAL_RECHECK: Duration = Duration::from_millis(250);

/// How a removal's logout ended, as its record keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogoutOutcome {
    /// The agent's own sign-out ran and exited successfully.
    Done,
    /// It could not run or did not succeed: the vendor's stored login named
    /// for the folder may remain.
    Failed,
    /// Nothing to sign out: an API key account, or no installed program.
    Skipped,
}

/// The conversation service, asked to end the idle harnesses that hold an
/// account being removed. A harness in a turn keeps its lease until the
/// turn ends; the removal waits for it.
pub trait IdleHarnesses: Send + Sync {
    fn suspend_idle(&self, agent: AgentId, id: &AgentAccountId);
}

/// No chat runs on an added account yet, so there is none to suspend.
pub struct NoIdleHarnesses;

impl IdleHarnesses for NoIdleHarnesses {
    fn suspend_idle(&self, _: AgentId, _: &AgentAccountId) {}
}

/// The agent's own sign-out for one folder account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignOutCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
    /// The home variable and the account's folder.
    pub home: (String, PathBuf),
    /// Every variable the agent would take a sign-in from, removed so the
    /// sign-out acts on the folder's login only.
    pub removed: Vec<String>,
}

/// The sign-out could not run, did not exit successfully, or ran too long.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignOutFailed;

/// Runs a sign-out as an admitted opening: it reports its process group to
/// `lease` before the program runs, and returns once it has exited.
pub trait AccountSignOut: Send + Sync {
    fn sign_out(
        &self,
        command: &SignOutCommand,
        lease: &mut dyn OpeningLease,
    ) -> Result<(), SignOutFailed>;
}

/// No sign-out runner: every sign-out fails.
pub struct NoAccountSignOut;

impl AccountSignOut for NoAccountSignOut {
    fn sign_out(&self, _: &SignOutCommand, _: &mut dyn OpeningLease) -> Result<(), SignOutFailed> {
        Err(SignOutFailed)
    }
}

/// What a removal needs besides the rows, and the removals running now.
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

/// Takes an account off the running set when its removal returns.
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
    /// The registry asking `idle` to suspend idle harnesses and running
    /// sign-outs with `sign_out`.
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

    /// Mark `caller`'s account for removal at the revision they read, and
    /// answer it, `removing`. A retry on an account already being removed
    /// answers it as it is. Run [`Self::finish_removal`] after.
    ///
    /// # Errors
    /// `NotFound`, `Forbidden` (the policy; never `default`),
    /// `RevisionMoved`, and `Unavailable` when the store cannot answer.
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

    /// Every account a removal is still owed for: those marked before a
    /// restart. Run [`Self::finish_removal`] for each once serving.
    ///
    /// # Errors
    /// `Unavailable` when the store cannot answer.
    pub fn removals_left(&self) -> Result<Vec<(AgentId, AgentAccountId)>, AccountCommandError> {
        Ok(self
            .store
            .removing()?
            .into_iter()
            .map(|row| (row.agent(), row.id().clone()))
            .collect())
    }

    /// Carry a marked removal to its end; blocks until it is done. A second
    /// call while one runs for the same account returns at once with `None`.
    /// An account already gone answers its own path swept.
    ///
    /// # Errors
    /// `NotActive` for an account not marked for removal, `Unavailable`
    /// when the store, the folder or the key store fails: the row stays
    /// `removing` and the next start carries on.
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

    /// A logout lease once nothing else holds the account: every chat and
    /// every process group still recorded on it has ended. `None` once the
    /// row is gone. Asked again after the sign-out, so a sign-out whose
    /// group may outlive it (its record kept) holds the folder until that
    /// group is confirmed gone.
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

    /// The agent's own sign-out for a folder account; none for an API key
    /// account, an agent with no sign-out, or no installed program.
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

/// Who a removal's last step is recorded as: the registry, on the owner's
/// behalf, since a removal carried on after a restart has no caller.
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
