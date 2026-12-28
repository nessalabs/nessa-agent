use async_trait::async_trait;

use nessa_github::domain::{
    CommitSha, ConnectEnd, GithubAccount, GithubRepository, GithubSignIn, PullMerge,
};

use super::connections::GithubReadError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreUnavailable;

#[async_trait]
pub trait GithubTokenStore: Send + Sync {
    async fn discard_plaintext(&self) -> Result<(), StoreUnavailable>;
    async fn load(&self, generation: u64) -> Result<Option<GithubSignIn>, StoreUnavailable>;
    async fn save(&self, generation: u64, sign_in: &GithubSignIn) -> Result<(), StoreUnavailable>;
    async fn delete(&self, generation: u64) -> Result<(), StoreUnavailable>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GithubCaller {
    pub organization_id: String,
    pub principal_id: String,
    pub credential_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GithubAuditRecord {
    pub operation_id: String,
    pub caller: GithubCaller,
    pub event: GithubAuditEvent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndCause {
    GithubAnswered,
    DeadlinePassed,
    GithubUnreachable,
    StoreFailed,
    VaultLocked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GithubChange {
    MergePull {
        repository: GithubRepository,
        merge: PullMerge,
    },
    CreateIssue {
        repository: GithubRepository,
        title: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GithubChanged {
    Merged { commit: CommitSha },
    FoundMerged { commit: CommitSha },
    IssueCreated { number: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GithubNotChanged {
    HeadMoved,
    NotMergeable,
    Refused(GithubReadError),
    Unknown(GithubReadError),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GithubChangeStep {
    Requested { request_id: String },
    Ended(Result<GithubChanged, GithubNotChanged>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GithubAuditEvent {
    ConnectRequested,
    Connected {
        account: GithubAccount,
    },
    ConnectEnded {
        end: ConnectEnd,
        cause: EndCause,
    },
    ConnectCancelled {
        by: GithubCaller,
    },
    DisconnectRequested {
        account: GithubAccount,
    },
    Disconnected,
    DisconnectFailed,
    Change {
        change: GithubChange,
        step: GithubChangeStep,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuditUnavailable;

#[async_trait]
pub trait GithubAudit: Send + Sync {
    async fn record(&self, record: &GithubAuditRecord) -> Result<(), AuditUnavailable>;
    fn record_cleanup(&self, record: &GithubAuditRecord) -> Result<(), AuditUnavailable>;
}

pub trait GithubAccess: Send + Sync {
    fn generation(&self) -> Option<u64>;
}
