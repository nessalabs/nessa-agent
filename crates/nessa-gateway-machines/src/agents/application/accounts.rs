use super::account_policy::{
    AccountCaller, AccountManagement, AccountUseDecision, AccountUseFacts,
    AgentAccountManagementPolicyEvaluator,
};
use crate::agents::domain::accounts::{AccountError, AccountLabel, AgentAccount};
use nessa_auth_ports::domain::PrincipalId;
use nessa_catalog::application::CatalogReader;
use nessa_types::agents::accounts::AgentAccountId;
use nessa_types::agents::{AccountKind, AgentId};

pub const MAX_OWN_ACCOUNTS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountView {
    pub account: AgentAccount,
    pub is_default: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccountStoreFailed;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangedBy {
    pub principal: PrincipalId,
    pub role: String,
    pub surface: String,
    pub at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountChange {
    Added {
        label: AccountLabel,
        kind: AccountKind,
        request_id: String,
    },
    Renamed {
        before: AccountLabel,
        after: AccountLabel,
        revision: u64,
    },
    DefaultChosen {
        before: Option<AgentAccountId>,
    },
    KeySet {
        request_id: String,
        revision: u64,
        fingerprint: String,
    },
    Removing {
        revision: u64,
    },
    Removed {
        logout: LogoutOutcome,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountEvidence {
    pub by: ChangedBy,
    pub agent: AgentId,
    pub account: AgentAccountId,
    pub change: AccountChange,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddedRequest {
    pub agent: AgentId,
    pub label: AccountLabel,
    pub kind: AccountKind,
    pub account: AgentAccountId,
    pub row: Option<AgentAccount>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inserted {
    Committed,
    LabelTaken,
    Full,
    RequestUsed(AddedRequest),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Renamed {
    Committed(AgentAccount),
    NotFound,
    RevisionMoved(u64),
    LabelTaken,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyRequest {
    pub agent: AgentId,
    pub account: AgentAccountId,
    pub fingerprint: String,
    pub row: Option<AgentAccount>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeySet {
    Committed(AgentAccount),
    NotFound,
    NotActive,
    RevisionMoved(u64),
    NotApiKey,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkedRemoving {
    Committed(AgentAccount),
    AlreadyRemoving(AgentAccount),
    NotFound,
    RevisionMoved(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DefaultSet {
    Committed,
    NotFound,
    NotActive,
}

pub trait AgentAccountStore: Send + Sync {
    fn seed_defaults(
        &self,
        agents: &[AgentId],
        label: &AccountLabel,
    ) -> Result<(), AccountStoreFailed>;
    fn visible(
        &self,
        owner: &PrincipalId,
        agents: &[AgentId],
    ) -> Result<Vec<AccountView>, AccountStoreFailed>;
    fn added_by(
        &self,
        owner: &PrincipalId,
        request_id: &str,
    ) -> Result<Option<AddedRequest>, AccountStoreFailed>;
    fn row(
        &self,
        owner: &PrincipalId,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<Option<AgentAccount>, AccountStoreFailed>;
    fn insert(
        &self,
        account: &AgentAccount,
        evidence: &AccountEvidence,
    ) -> Result<Inserted, AccountStoreFailed>;
    fn rename(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
        label: &AccountLabel,
        expected_revision: u64,
    ) -> Result<Renamed, AccountStoreFailed>;
    fn set_default(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<DefaultSet, AccountStoreFailed>;
    fn key_set_by(
        &self,
        owner: &PrincipalId,
        request_id: &str,
    ) -> Result<Option<KeyRequest>, AccountStoreFailed>;
    fn set_key(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
        expected_revision: u64,
        request_id: &str,
        fingerprint: &str,
    ) -> Result<KeySet, AccountStoreFailed>;
    fn mark_removing(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
        expected_revision: u64,
    ) -> Result<MarkedRemoving, AccountStoreFailed>;
    fn removing(&self) -> Result<Vec<AgentAccount>, AccountStoreFailed>;
    fn delete_removed(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
        logout: LogoutOutcome,
    ) -> Result<(), AccountStoreFailed>;
    fn added(&self) -> Result<Vec<(AgentId, AgentAccountId)>, AccountStoreFailed>;
    fn found(
        &self,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<Option<AgentAccount>, AccountStoreFailed>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FolderFailed;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderEntry {
    pub agent: AgentId,
    pub id: AgentAccountId,
}

pub trait AccountFolders: Send + Sync {
    fn make(&self, agent: AgentId, id: &AgentAccountId) -> Result<(), FolderFailed>;
    fn listed(&self) -> Result<Vec<FolderEntry>, FolderFailed>;
    fn delete(&self, agent: AgentId, id: &AgentAccountId) -> Result<(), FolderFailed>;
    fn path(&self, agent: AgentId, id: &AgentAccountId) -> std::path::PathBuf;
}

pub trait AccountIds: Send + Sync {
    fn next(&self) -> AgentAccountId;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountCommandError {
    InvalidLabel,
    InvalidKey,
    KindNotOffered,
    AgentUnavailable,
    NotFound,
    LabelTaken,
    RevisionMoved(u64),
    RequestReused,
    NotActive,
    Forbidden,
    NotInstalled,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddAccount {
    pub caller: AccountCaller,
    pub agent: AgentId,
    pub label: String,
    pub kind: AccountKind,
    pub request_id: String,
}

pub const DEFAULT_LABEL: &str = "Default";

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
    changing: std::sync::Arc<std::sync::Mutex<()>>,
}

impl AgentAccounts {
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

    #[must_use]
    pub fn with_keys(mut self, keys: std::sync::Arc<dyn AccountKeys>) -> Self {
        self.keys = keys;
        self
    }

    #[must_use]
    pub fn with_programs(mut self, programs: std::sync::Arc<dyn AgentPrograms>) -> Self {
        self.programs = programs;
        self
    }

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
