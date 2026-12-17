use super::{IssueFuture, MirrorBinding, MirrorLinkRow};
use crate::domain::IssueId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteAct {
    Comment {
        body: String,
    },
    React {
        target: Option<String>,
        reaction: String,
        on: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteReceipt {
    pub intent: String,
    pub run: String,
    pub scope: String,
    pub handle: String,
    pub version: String,
    pub writer: String,
    pub act: WriteAct,
    pub permitted: bool,
    pub decided_by: Vec<String>,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteKey {
    pub intent: String,
    pub run: String,
    pub sent_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteSettled {
    Applied { comment: Option<String> },
    Failed { code: String },
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Journaled {
    Send,
    Denied,
    Busy,
    Replayed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteRow {
    pub intent: String,
    pub state: String,
    pub outcome: Option<String>,
}

pub trait ProviderWriteJournal: Send + Sync {
    fn mirror_link(
        &self,
        binding: MirrorBinding,
        issue: IssueId,
    ) -> IssueFuture<'_, Option<MirrorLinkRow>>;

    fn journal_write(
        &self,
        binding: MirrorBinding,
        receipt: WriteReceipt,
    ) -> IssueFuture<'_, Journaled>;

    fn settle_write(
        &self,
        binding: MirrorBinding,
        key: WriteKey,
        settled: WriteSettled,
        at: i64,
    ) -> IssueFuture<'_, bool>;

    fn read_write(
        &self,
        binding: MirrorBinding,
        intent: String,
        run: String,
    ) -> IssueFuture<'_, Option<WriteRow>>;
}
