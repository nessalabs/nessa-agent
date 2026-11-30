use super::{Actor, CommentBody, EntryId, Intent, IssueEvent, IssueId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionRef {
    pub thread: super::ThreadId,
    pub decision: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryKind {
    Comment {
        body: CommentBody,
        intent: Intent,
        decision: Option<DecisionRef>,
    },
    Event(IssueEvent),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: EntryId,
    pub issue: IssueId,
    pub at: i64,
    pub author: Actor,
    pub kind: EntryKind,
}
