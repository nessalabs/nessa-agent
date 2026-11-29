//! An issue's timeline: comments and events, appended and never edited.
use super::{Actor, CommentBody, EntryId, Intent, IssueEvent, IssueId};

/// A Decision an agent asked on the issue. The Decision record owns the
/// question, its choices and the answer; the entry only points at it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionRef {
    pub thread: super::ThreadId,
    pub decision: String,
}

/// What an entry holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryKind {
    Comment {
        body: CommentBody,
        intent: Intent,
        decision: Option<DecisionRef>,
    },
    Event(IssueEvent),
}

/// One timeline entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: EntryId,
    pub issue: IssueId,
    pub at: i64,
    pub author: Actor,
    pub kind: EntryKind,
}
