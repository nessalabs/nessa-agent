//! The account registry: the one owner of which agent accounts exist, their
//! labels, each person's default, and every account folder on disk
//! (docs/design/agent-accounts.md, state page
//! docs/state/services/gateway/agent-accounts.md).
//!
//! ```text
//! agentAccounts.add ──▶ AgentAccounts::add ──▶ folder made ──▶ row committed
//! gateway start   ──▶ AgentAccounts::start ──▶ older runs' processes ended
//!                 ──▶ folders with no row deleted ──▶ serve
//! each process    ──▶ AgentAccounts::admit ──▶ record + lease ──▶ runs ──▶ lease dropped
//! ```
//!
//! An added account's folder is made before its row commits (`FolderFirst`),
//! so an active account always has its folder: a folder account keeps its
//! login there, and an API key account runs with it as an empty home. A crash between the two leaves a
//! folder with no row, which the start sweep deletes before the gateway
//! serves (`SweepAtStart`). A failed add deletes only its own folder: ids are
//! never reused, so nothing else can own that path (`SweepOwnPath`).
//!
//! Every add, rename and default chosen writes one [`AccountEvidence`] in the
//! same store transaction as the change: who asked, on which surface, what it
//! was before and after. A record that cannot be written rolls the change
//! back, so no change answers success without its record. An add's record is
//! also what a retry is checked against: it keeps the request as it was asked,
//! whatever has happened to the account since.

use super::account_policy::{
    AccountCaller, AccountManagement, AccountUseDecision, AccountUseFacts,
    AgentAccountManagementPolicyEvaluator,
};
use crate::agents::domain::accounts::{AccountError, AccountLabel, AgentAccount};
use nessa_auth::domain::PrincipalId;
use nessa_catalog::application::CatalogReader;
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

/// Who made a change, and when the registry committed it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangedBy {
    pub principal: PrincipalId,
    /// `admin` or `member`, as the policy read it.
    pub role: String,
    /// The credential the caller came on.
    pub surface: String,
    pub at_ms: i64,
}

/// What one committed change did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountChange {
    /// An account was added, as the request asked for it.
    Added {
        label: AccountLabel,
        kind: AccountKind,
        request_id: String,
    },
    /// A label changed; `revision` is the account's after the change.
    Renamed {
        before: AccountLabel,
        after: AccountLabel,
        revision: u64,
    },
    /// The person's default for the agent; `before` is `None` when they had
    /// none of their own.
    DefaultChosen { before: Option<AgentAccountId> },
    /// An `apiKey` account's key was written; `revision` is the account's
    /// after the change and `fingerprint` names the key without holding it.
    KeySet {
        request_id: String,
        revision: u64,
        fingerprint: String,
    },
    /// The account was marked for removal; `revision` is the account's
    /// after the mark.
    Removing { revision: u64 },
    /// The account's row was deleted at the end of its removal, after its
    /// logout ended as `logout`.
    Removed { logout: LogoutOutcome },
}

/// The record of one change, written with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountEvidence {
    pub by: ChangedBy,
    pub agent: AgentId,
    pub account: AgentAccountId,
    pub change: AccountChange,
}

/// The add a request id made, as it was asked, and its account now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddedRequest {
    pub agent: AgentId,
    pub label: AccountLabel,
    pub kind: AccountKind,
    pub account: AgentAccountId,
    /// The account's row now; `None` once it is gone.
    pub row: Option<AgentAccount>,
}

/// What an insert found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inserted {
    Committed,
    /// The person already has an account with that label for that agent.
    LabelTaken,
    /// The person already has [`MAX_OWN_ACCOUNTS`] accounts.
    Full,
    /// The request id already made an account.
    RequestUsed(AddedRequest),
}

/// What a rename found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Renamed {
    Committed(AgentAccount),
    NotFound,
    RevisionMoved(u64),
    LabelTaken,
}

/// The key change a request id made, as it was asked, and its account now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyRequest {
    pub agent: AgentId,
    pub account: AgentAccountId,
    pub fingerprint: String,
    /// The account's row now; `None` once it is gone.
    pub row: Option<AgentAccount>,
}

/// What recording a key change found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeySet {
    Committed(AgentAccount),
    NotFound,
    /// The account is being removed.
    NotActive,
    RevisionMoved(u64),
    /// The account does not keep a key.
    NotApiKey,
}

/// What marking an account for removal found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkedRemoving {
    Committed(AgentAccount),
    /// It was already being removed: a retry, answered with the row.
    AlreadyRemoving(AgentAccount),
    NotFound,
    RevisionMoved(u64),
}

/// What setting a default found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DefaultSet {
    Committed,
    NotFound,
    /// The account is being removed.
    NotActive,
}

/// The registry's rows and the record of every change to them. Only the
/// registry writes them. Each change and its [`AccountEvidence`] commit in
/// one transaction, or neither does.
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
    /// The add `owner`'s `request_id` made, from its record, if any.
    fn added_by(
        &self,
        owner: &PrincipalId,
        request_id: &str,
    ) -> Result<Option<AddedRequest>, AccountStoreFailed>;
    /// The row `owner` could manage: default, or one of their own. An index
    /// for the policy, which decides.
    fn row(
        &self,
        owner: &PrincipalId,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<Option<AgentAccount>, AccountStoreFailed>;
    /// Insert `account` with `evidence`, whose change is its
    /// [`AccountChange::Added`].
    fn insert(
        &self,
        account: &AgentAccount,
        evidence: &AccountEvidence,
    ) -> Result<Inserted, AccountStoreFailed>;
    /// Rename the account `by.principal` sees, when its revision is still
    /// `expected_revision`, recording the label it had.
    fn rename(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
        label: &AccountLabel,
        expected_revision: u64,
    ) -> Result<Renamed, AccountStoreFailed>;
    /// Make the account `by.principal`'s default for `agent`, recording the
    /// default they had.
    fn set_default(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<DefaultSet, AccountStoreFailed>;
    /// The key change `owner`'s `request_id` made, from its record, if any.
    fn key_set_by(
        &self,
        owner: &PrincipalId,
        request_id: &str,
    ) -> Result<Option<KeyRequest>, AccountStoreFailed>;
    /// Record that the active `apiKey` account `by.principal` sees has its
    /// key, when its revision is still `expected_revision`.
    fn set_key(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
        expected_revision: u64,
        request_id: &str,
        fingerprint: &str,
    ) -> Result<KeySet, AccountStoreFailed>;
    /// Mark the account `by.principal` owns for removal, when its revision
    /// is still `expected_revision`. Its label stays taken and every
    /// person's default on it is cleared in the same transaction.
    fn mark_removing(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
        expected_revision: u64,
    ) -> Result<MarkedRemoving, AccountStoreFailed>;
    /// Every account being removed.
    fn removing(&self) -> Result<Vec<AgentAccount>, AccountStoreFailed>;
    /// Delete a removing account's row, recording how its logout ended. A
    /// row already gone is done.
    fn delete_removed(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
        logout: LogoutOutcome,
    ) -> Result<(), AccountStoreFailed>;
    /// Every added account with a row, active or removing.
    fn added(&self) -> Result<Vec<(AgentId, AgentAccountId)>, AccountStoreFailed>;
    /// The row of `agent`'s account `id`, whoever owns it.
    fn found(
        &self,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<Option<AgentAccount>, AccountStoreFailed>;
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
    /// Where the folder is, spelled as the agent is handed it.
    fn path(&self, agent: AgentId, id: &AgentAccountId) -> std::path::PathBuf;
}

/// Hands out fresh account ids.
pub trait AccountIds: Send + Sync {
    fn next(&self) -> AgentAccountId;
}

/// Why a command was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountCommandError {
    InvalidLabel,
    /// The key is empty, too long, or not printable ASCII.
    InvalidKey,
    KindNotOffered,
    AgentUnavailable,
    NotFound,
    LabelTaken,
    RevisionMoved(u64),
    /// The request id already made a different account.
    RequestReused,
    /// The account is being removed.
    NotActive,
    /// The policy refused.
    Forbidden,
    /// This gateway has no program for the agent.
    NotInstalled,
    /// The person already has [`MAX_OWN_ACCOUNTS`] accounts.
    TooMany,
    SignsInWithItsProvider,
    ProviderUnanswered,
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

/// An add as the caller asked for it. The caller owns the account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddAccount {
    pub caller: AccountCaller,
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
    catalog: std::sync::Arc<dyn CatalogReader>,
    admission: AdmissionParts,
    leases: Leases,
    keys: std::sync::Arc<dyn AccountKeys>,
    programs: std::sync::Arc<dyn AgentPrograms>,
    removal: RemovalParts,
    /// Held by every change of an account's key and by a removal's steps,
    /// so a key is never written beside a removal of its account
    /// (docs/state/services/gateway/agent-account-keys.md, `Locking`), and
    /// by every launch's read of a key (`ReadLocked`).
    changing: std::sync::Arc<std::sync::Mutex<()>>,
}

impl AgentAccounts {
    /// The registry for `agents`. Call [`Self::start`] before serving.
    pub fn new(
        store: Box<dyn AgentAccountStore>,
        policy: Box<dyn AgentAccountManagementPolicyEvaluator>,
        folders: Box<dyn AccountFolders>,
        ids: Box<dyn AccountIds>,
        catalog: std::sync::Arc<dyn CatalogReader>,
        admission: AdmissionParts,
    ) -> Self {
        Self {
            store,
            policy,
            folders,
            ids,
            catalog,
            admission,
            leases: Leases::default(),
            keys: std::sync::Arc::new(NoAccountKeys),
            programs: std::sync::Arc::new(NoAgentPrograms),
            removal: RemovalParts::default(),
            changing: std::sync::Arc::default(),
        }
    }

    /// The registry keeping `apiKey` accounts' keys in `keys`. Without it
    /// no key can be set or read.
    #[must_use]
    pub fn with_keys(mut self, keys: std::sync::Arc<dyn AccountKeys>) -> Self {
        self.keys = keys;
        self
    }

    /// The registry finding each agent's own program in `programs`, for
    /// the command that signs a folder account in. Without it every sign-in
    /// is refused as not installed.
    #[must_use]
    pub fn with_programs(mut self, programs: std::sync::Arc<dyn AgentPrograms>) -> Self {
        self.programs = programs;
        self
    }

    /// Seed each agent's `default`, end every process an older gateway run
    /// left running on an account, then delete every account folder that
    /// has no row. Runs once, before the gateway serves, so no add and no
    /// opening is in flight.
    pub fn start(&self) -> Result<(), AccountCommandError> {
        self.seed_defaults(&self.listed())?;
        self.end_older_processes()?;
        let rows = self.store.added()?;
        for entry in self.folders.listed()? {
            if !rows.contains(&(entry.agent, entry.id.clone())) {
                self.folders.delete(entry.agent, &entry.id)?;
            }
        }
        Ok(())
    }

    fn listed(&self) -> Vec<AgentId> {
        self.catalog.current().agents().ids().collect()
    }

    fn seed_defaults(&self, agents: &[AgentId]) -> Result<(), AccountCommandError> {
        let label = AccountLabel::parse(DEFAULT_LABEL)?;
        self.store.seed_defaults(agents, &label)?;
        Ok(())
    }

    /// The accounts `owner` may run chats on.
    pub fn list(&self, caller: &AccountCaller) -> Result<Vec<AccountView>, AccountCommandError> {
        let listed = self.listed();
        if let Err(error) = self.seed_defaults(&listed) {
            tracing::warn!(?error, "the default accounts of newly listed agents could not be written; the listing shows the rows that exist");
        }
        Ok(self
            .store
            .visible(&caller.principal, &listed)?
            .into_iter()
            .filter(|view| self.allows(caller, AccountManagement::See, &view.account))
            .collect())
    }

    /// `account` as `caller` sees it now, with whether it is their default.
    /// Every answer that carries an account is built here, so the flag is
    /// read the one way [`Self::list`] reads it.
    pub fn view(
        &self,
        caller: &AccountCaller,
        account: AgentAccount,
    ) -> Result<AccountView, AccountCommandError> {
        let is_default = self
            .store
            .visible(&caller.principal, &[account.agent()])?
            .iter()
            .any(|view| view.is_default && view.account.id() == account.id());
        Ok(AccountView {
            account,
            is_default,
        })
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
        if matches!(what, AccountManagement::SignIn)
            && self.catalog.current().agents().get(agent).is_none()
        {
            return Err(AccountCommandError::AgentUnavailable);
        }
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

    fn changed_by(&self, caller: &AccountCaller) -> ChangedBy {
        ChangedBy {
            principal: caller.principal.clone(),
            role: caller.role.clone(),
            surface: caller.surface.clone(),
            at_ms: (self.admission.now_ms)(),
        }
    }

    /// Add an account. A retry with the same request id answers the account
    /// the first attempt made, checked against what that attempt asked for.
    pub fn add(&self, add: AddAccount) -> Result<AgentAccount, AccountCommandError> {
        let admission = self.catalog.admission();
        let label = AccountLabel::parse(&add.label)?;
        let caller = &add.caller;
        let answer_retry = |made: AddedRequest| {
            if made.agent != add.agent || made.kind != add.kind || made.label != label {
                return Err(AccountCommandError::RequestReused);
            }
            let row = made.row.ok_or(AccountCommandError::NotFound)?;
            if self.allows(caller, AccountManagement::Add, &row) {
                Ok(row)
            } else {
                Err(AccountCommandError::Forbidden)
            }
        };
        if let Some(made) = self.store.added_by(&caller.principal, &add.request_id)? {
            return answer_retry(made);
        }
        if admission.snapshot().agents().get(add.agent).is_none() {
            return Err(AccountCommandError::AgentUnavailable);
        }
        let account = AgentAccount::added(
            self.ids.next(),
            add.agent,
            caller.principal.clone(),
            label.clone(),
            add.kind,
        )?;
        if !self.allows(caller, AccountManagement::Add, &account) {
            return Err(AccountCommandError::Forbidden);
        }
        let evidence = AccountEvidence {
            by: self.changed_by(caller),
            agent: account.agent(),
            account: account.id().clone(),
            change: AccountChange::Added {
                label: label.clone(),
                kind: add.kind,
                request_id: add.request_id.clone(),
            },
        };
        self.folders.make(account.agent(), account.id())?;
        let inserted = self.store.insert(&account, &evidence);
        let undo = || {
            let _ = self.folders.delete(account.agent(), account.id());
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
                answer_retry(made)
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
        match self.store.rename(
            &self.changed_by(caller),
            agent,
            id,
            &label,
            expected_revision,
        )? {
            Renamed::Committed(account) => Ok(account),
            Renamed::NotFound => Err(AccountCommandError::NotFound),
            Renamed::RevisionMoved(now) => Err(AccountCommandError::RevisionMoved(now)),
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
        match self
            .store
            .set_default(&self.changed_by(caller), agent, id)?
        {
            DefaultSet::Committed => Ok(()),
            DefaultSet::NotFound => Err(AccountCommandError::NotFound),
            DefaultSet::NotActive => Err(AccountCommandError::NotActive),
        }
    }
}

mod admission;
mod keys;
mod launch;
mod removal;
mod sign_in;
use admission::Leases;
pub use admission::{
    gateway_run, purpose_name, AccountGate, AccountLease, AccountProcessRecords, AdmissionParts,
    GroupEnd, NewProcessRecord, ProcessGroups, ProcessRecord, ACCOUNT_STORE_UNAVAILABLE,
    ACCOUNT_UNAVAILABLE,
};
pub use keys::{AccountKey, AccountKeys, KeyFailed, NoAccountKeys, SetKey, MAX_KEY_BYTES};
pub use launch::{account_environment, AccountLaunch, AccountLaunches, NoAccountLaunches};
use removal::RemovalParts;
pub use removal::{
    AccountSignOut, IdleHarnesses, LogoutOutcome, NoAccountSignOut, NoIdleHarnesses,
    SignOutCommand, SignOutFailed, REMOVAL_RECHECK,
};
pub use sign_in::{
    AccountSignIn, AgentPrograms, NoAgentPrograms, ProgramUnknown, SignInCommand, SignInProvider,
};

#[cfg(test)]
mod tests;
