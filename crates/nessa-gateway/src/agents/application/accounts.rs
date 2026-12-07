//! The account registry: the one owner of which agent accounts exist, their
//! labels, each person's default, and every account folder on disk
//! (docs/design/agent-accounts.md, state page
//! docs/state/services/gateway/agent-accounts.md).
//!
//! ```text
//! agentAccount.add ──▶ AgentAccounts::add ──▶ folder made ──▶ row committed
//! gateway start   ──▶ AgentAccounts::start ──▶ folders with no row deleted ──▶ serve
//! ```
//!
//! A folder is made before its row commits (`FolderFirst`), so an active
//! folder account always has its folder. A crash between the two leaves a
//! folder with no row, which the start sweep deletes before the gateway
//! serves (`SweepAtStart`). A failed add deletes only its own folder: ids are
//! never reused, so nothing else can own that path (`SweepOwnPath`).

use crate::agents::domain::accounts::{AccountError, AccountLabel, AgentAccount};
use nessa_auth::domain::PrincipalId;
use nessa_types::agents::accounts::AgentAccountId;
use nessa_types::agents::{AccountKind, AgentId};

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
    fn seed_defaults(&self, agents: &[AgentId], label: &AccountLabel)
        -> Result<(), AccountStoreFailed>;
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
    fn insert(&self, account: &AgentAccount, request_id: &str)
        -> Result<Inserted, AccountStoreFailed>;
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
    folders: Box<dyn AccountFolders>,
    ids: Box<dyn AccountIds>,
    agents: Vec<AgentId>,
}

impl AgentAccounts {
    /// The registry for `agents`. Call [`Self::start`] before serving.
    pub fn new(
        store: Box<dyn AgentAccountStore>,
        folders: Box<dyn AccountFolders>,
        ids: Box<dyn AccountIds>,
        agents: Vec<AgentId>,
    ) -> Self {
        Self {
            store,
            folders,
            ids,
            agents,
        }
    }

    /// Seed each agent's `default`, then delete every account folder that
    /// has no row. Runs once, before the gateway serves, so no add is in
    /// flight.
    pub fn start(&self) -> Result<(), AccountCommandError> {
        let label = AccountLabel::parse(DEFAULT_LABEL)?;
        self.store.seed_defaults(&self.agents, &label)?;
        let rows = self.store.added()?;
        for entry in self.folders.listed()? {
            if !rows.contains(&(entry.agent, entry.id.clone())) {
                self.folders.delete(entry.agent, &entry.id)?;
            }
        }
        Ok(())
    }

    /// The accounts `owner` may run chats on.
    pub fn list(&self, owner: &PrincipalId) -> Result<Vec<AccountView>, AccountCommandError> {
        Ok(self.store.visible(owner, &self.agents)?)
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
        if let Some(made) = self.store.added_by(&add.owner, &add.request_id)? {
            return if same(&made) {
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
        owner: &PrincipalId,
        agent: AgentId,
        id: &AgentAccountId,
        label: &str,
        expected_revision: u64,
    ) -> Result<AgentAccount, AccountCommandError> {
        let label = AccountLabel::parse(label)?;
        match self
            .store
            .rename(owner, agent, id, &label, expected_revision)?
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
        owner: &PrincipalId,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<(), AccountCommandError> {
        match self.store.set_default(owner, agent, id)? {
            DefaultSet::Committed => Ok(()),
            DefaultSet::NotFound => Err(AccountCommandError::NotFound),
            DefaultSet::NotActive => Err(AccountCommandError::NotActive),
        }
    }
}

#[cfg(test)]
mod tests;
