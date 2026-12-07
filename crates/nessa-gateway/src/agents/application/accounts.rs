//! The account registry: the one owner of which agent accounts exist, their
//! labels, each person's default, and every account folder on disk
//! (docs/design/agent-accounts.md, state page
//! docs/state/services/gateway/agent-accounts.md).
//!
//! ```text
//! agentAccount.add ──▶ AgentAccounts::add ──▶ folder made ──▶ row committed
//! gateway start   ──▶ AgentAccounts::start ──▶ older runs' processes ended
//!                 ──▶ folders with no row deleted ──▶ serve
//! each process    ──▶ AgentAccounts::admit ──▶ record + lease ──▶ runs ──▶ lease dropped
//! ```
//!
//! A folder is made before its row commits (`FolderFirst`), so an active
//! folder account always has its folder. A crash between the two leaves a
//! folder with no row, which the start sweep deletes before the gateway
//! serves (`SweepAtStart`). A failed add deletes only its own folder: ids are
//! never reused, so nothing else can own that path (`SweepOwnPath`).

use super::account_policy::{
    AccountCaller, AccountManagement, AccountUseDecision, AccountUseFacts,
    AgentAccountManagementPolicyEvaluator,
};
use crate::agents::domain::accounts::{AccountError, AccountLabel, AgentAccount};
use nessa_auth::domain::PrincipalId;
use nessa_types::agents::accounts::AgentAccountId;
use nessa_types::agents::{AccountKind, AgentId};

/// The most accounts one person may add, over every agent. With each
/// agent's `default`, a list stays within the answer's bound.
pub const MAX_OWN_ACCOUNTS: usize = 64;

/// One account as a person sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountView {
    pub account: AgentAccount,
    /// Whether it is the person's own default for its agent.
    pub is_default: bool,
}

/// The store could not answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccountStoreFailed;

/// What an insert found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inserted {
    Committed,
    /// The person already has an account with that label for that agent.
    LabelTaken,
    /// The person already has [`MAX_OWN_ACCOUNTS`] accounts.
    Full,
    /// The request id already made this row.
    RequestUsed(AgentAccount),
}

/// What a rename found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Renamed {
    Committed(AgentAccount),
    NotFound,
    RevisionMoved,
    LabelTaken,
}

/// What setting a default found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DefaultSet {
    Committed,
    NotFound,
    /// The account is being removed.
    NotActive,
}

/// The registry's rows. Only the registry writes them.
pub trait AgentAccountStore: Send + Sync {
    /// `default` for every agent given, made once with `label`.
    fn seed_defaults(
        &self,
        agents: &[AgentId],
        label: &AccountLabel,
    ) -> Result<(), AccountStoreFailed>;
    /// The default rows and `owner`'s own rows, per agent in `agents` order:
    /// default first, then in the order they were added.
    fn visible(
        &self,
        owner: &PrincipalId,
        agents: &[AgentId],
    ) -> Result<Vec<AccountView>, AccountStoreFailed>;
    /// The row `owner`'s add `request_id` made, if any.
    fn added_by(
        &self,
        owner: &PrincipalId,
        request_id: &str,
    ) -> Result<Option<AgentAccount>, AccountStoreFailed>;
    /// The row `owner` could manage: default, or one of their own. An index
    /// for the policy, which decides.
    fn row(
        &self,
        owner: &PrincipalId,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<Option<AgentAccount>, AccountStoreFailed>;
    fn insert(
        &self,
        account: &AgentAccount,
        request_id: &str,
    ) -> Result<Inserted, AccountStoreFailed>;
    /// Rename the account `owner` sees, when its revision is still
    /// `expected_revision`.
    fn rename(
        &self,
        owner: &PrincipalId,
        agent: AgentId,
        id: &AgentAccountId,
        label: &AccountLabel,
        expected_revision: u64,
    ) -> Result<Renamed, AccountStoreFailed>;
    fn set_default(
        &self,
        owner: &PrincipalId,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<DefaultSet, AccountStoreFailed>;
    /// Every added account with a row, active or removing.
    fn added(&self) -> Result<Vec<(AgentId, AgentAccountId)>, AccountStoreFailed>;
}

/// A folder that could not be made, listed or deleted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FolderFailed;

/// One entry under the accounts folder, as the disk names it. Entries that
/// are not an agent and an account id are left alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderEntry {
    pub agent: AgentId,
    pub id: AgentAccountId,
}

/// Account folders on disk: `accounts/<agent>/<id>/`, private to this user.
pub trait AccountFolders: Send + Sync {
    fn make(&self, agent: AgentId, id: &AgentAccountId) -> Result<(), FolderFailed>;
    fn listed(&self) -> Result<Vec<FolderEntry>, FolderFailed>;
    /// Delete the folder and what is in it; a folder already gone is done.
    fn delete(&self, agent: AgentId, id: &AgentAccountId) -> Result<(), FolderFailed>;
}

/// Hands out fresh account ids.
pub trait AccountIds: Send + Sync {
    fn next(&self) -> AgentAccountId;
}

/// Why a command was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountCommandError {
    InvalidLabel,
    KindNotOffered,
    NotFound,
    LabelTaken,
    RevisionMoved,
    /// The request id already made a different account.
    RequestReused,
    /// The account is being removed.
    NotActive,
    /// The policy refused.
    Forbidden,
    /// The person already has [`MAX_OWN_ACCOUNTS`] accounts.
    TooMany,
    Unavailable,
}

impl From<AccountError> for AccountCommandError {
    fn from(error: AccountError) -> Self {
        match error {
            AccountError::InvalidLabel => Self::InvalidLabel,
            AccountError::KindNotOffered | AccountError::DefaultIsBuiltIn => Self::KindNotOffered,
        }
    }
}

impl From<AccountStoreFailed> for AccountCommandError {
    fn from(_: AccountStoreFailed) -> Self {
        Self::Unavailable
    }
}

impl From<FolderFailed> for AccountCommandError {
    fn from(_: FolderFailed) -> Self {
        Self::Unavailable
    }
}

/// An add as the caller asked for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddAccount {
    pub owner: PrincipalId,
    /// The owner's role and standing, for the policy.
    pub role: String,
    pub active: bool,
    pub agent: AgentId,
    pub label: String,
    pub kind: AccountKind,
    pub request_id: String,
}

/// The label every agent's `default` starts with.
pub const DEFAULT_LABEL: &str = "Default";

/// The account registry.
pub struct AgentAccounts {
    store: Box<dyn AgentAccountStore>,
    policy: Box<dyn AgentAccountManagementPolicyEvaluator>,
    folders: Box<dyn AccountFolders>,
    ids: Box<dyn AccountIds>,
    agents: Vec<AgentId>,
    admission: AdmissionParts,
    leases: Leases,
}

impl AgentAccounts {
    /// The registry for `agents`. Call [`Self::start`] before serving.
    pub fn new(
        store: Box<dyn AgentAccountStore>,
        policy: Box<dyn AgentAccountManagementPolicyEvaluator>,
        folders: Box<dyn AccountFolders>,
        ids: Box<dyn AccountIds>,
        agents: Vec<AgentId>,
        admission: AdmissionParts,
    ) -> Self {
        Self {
            store,
            policy,
            folders,
            ids,
            agents,
            admission,
            leases: Leases::default(),
        }
    }

    /// Seed each agent's `default`, end every process an older gateway run
    /// left running on an account, then delete every account folder that
    /// has no row. Runs once, before the gateway serves, so no add and no
    /// opening is in flight.
    pub fn start(&self) -> Result<(), AccountCommandError> {
        let label = AccountLabel::parse(DEFAULT_LABEL)?;
        self.store.seed_defaults(&self.agents, &label)?;
        self.end_older_processes()?;
        let rows = self.store.added()?;
        for entry in self.folders.listed()? {
            if !rows.contains(&(entry.agent, entry.id.clone())) {
                self.folders.delete(entry.agent, &entry.id)?;
            }
        }
        Ok(())
    }

    /// The accounts `owner` may run chats on.
    pub fn list(&self, caller: &AccountCaller) -> Result<Vec<AccountView>, AccountCommandError> {
        Ok(self
            .store
            .visible(&caller.principal, &self.agents)?
            .into_iter()
            .filter(|view| self.allows(caller, AccountManagement::See, &view.account))
            .collect())
    }

    fn allows(&self, caller: &AccountCaller, what: AccountManagement, row: &AgentAccount) -> bool {
        let facts = AccountUseFacts {
            account: row.id().clone(),
            agent: row.agent(),
            kind: row.kind(),
            account_owner: row.owner().cloned(),
        };
        self.policy.may_manage(caller, what, &facts) == AccountUseDecision::Allow
    }

    /// The row `caller` may do `what` to; the policy decides.
    fn admitted(
        &self,
        caller: &AccountCaller,
        what: AccountManagement,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<AgentAccount, AccountCommandError> {
        let row = self
            .store
            .row(&caller.principal, agent, id)?
            .ok_or(AccountCommandError::NotFound)?;
        if self.allows(caller, what, &row) {
            Ok(row)
        } else {
            Err(AccountCommandError::Forbidden)
        }
    }

    /// Add an account. A retry with the same request id answers the account
    /// the first attempt made.
    pub fn add(&self, add: AddAccount) -> Result<AgentAccount, AccountCommandError> {
        if !self.agents.contains(&add.agent) {
            return Err(AccountCommandError::KindNotOffered);
        }
        let label = AccountLabel::parse(&add.label)?;
        let same = |made: &AgentAccount| {
            made.agent() == add.agent && made.kind() == add.kind && made.label() == &label
        };
        let caller = AccountCaller {
            principal: add.owner.clone(),
            role: add.role.clone(),
            active: add.active,
        };
        if let Some(made) = self.store.added_by(&add.owner, &add.request_id)? {
            return if !self.allows(&caller, AccountManagement::Add, &made) {
                Err(AccountCommandError::Forbidden)
            } else if same(&made) {
                Ok(made)
            } else {
                Err(AccountCommandError::RequestReused)
            };
        }
        let account = AgentAccount::added(
            self.ids.next(),
            add.agent,
            add.owner.clone(),
            label.clone(),
            add.kind,
        )?;
        if !self.allows(&caller, AccountManagement::Add, &account) {
            return Err(AccountCommandError::Forbidden);
        }
        let folder = account.kind() == AccountKind::Folder;
        if folder {
            self.folders.make(account.agent(), account.id())?;
        }
        let inserted = self.store.insert(&account, &add.request_id);
        let undo = || {
            if folder {
                let _ = self.folders.delete(account.agent(), account.id());
            }
        };
        match inserted {
            Ok(Inserted::Committed) => Ok(account),
            Ok(Inserted::LabelTaken) => {
                undo();
                Err(AccountCommandError::LabelTaken)
            }
            Ok(Inserted::Full) => {
                undo();
                Err(AccountCommandError::TooMany)
            }
            Ok(Inserted::RequestUsed(made)) => {
                undo();
                if same(&made) {
                    Ok(made)
                } else {
                    Err(AccountCommandError::RequestReused)
                }
            }
            Err(failed) => {
                undo();
                Err(failed.into())
            }
        }
    }

    /// Rename an account at the revision the person saw.
    pub fn rename(
        &self,
        caller: &AccountCaller,
        agent: AgentId,
        id: &AgentAccountId,
        label: &str,
        expected_revision: u64,
    ) -> Result<AgentAccount, AccountCommandError> {
        let label = AccountLabel::parse(label)?;
        self.admitted(caller, AccountManagement::Rename, agent, id)?;
        match self
            .store
            .rename(&caller.principal, agent, id, &label, expected_revision)?
        {
            Renamed::Committed(account) => Ok(account),
            Renamed::NotFound => Err(AccountCommandError::NotFound),
            Renamed::RevisionMoved => Err(AccountCommandError::RevisionMoved),
            Renamed::LabelTaken => Err(AccountCommandError::LabelTaken),
        }
    }

    /// Make an active account `owner`'s default for its agent.
    pub fn set_default(
        &self,
        caller: &AccountCaller,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<(), AccountCommandError> {
        self.admitted(caller, AccountManagement::Choose, agent, id)?;
        match self.store.set_default(&caller.principal, agent, id)? {
            DefaultSet::Committed => Ok(()),
            DefaultSet::NotFound => Err(AccountCommandError::NotFound),
            DefaultSet::NotActive => Err(AccountCommandError::NotActive),
        }
    }
}

mod admission;
use admission::Leases;
pub use admission::{
    gateway_run, purpose_name, AccountGate, AccountLease, AccountProcessRecords, AdmissionParts,
    NewProcessRecord, ProcessGroups, ProcessRecord, ACCOUNT_STORE_UNAVAILABLE, ACCOUNT_UNAVAILABLE,
};

#[cfg(test)]
mod tests;
