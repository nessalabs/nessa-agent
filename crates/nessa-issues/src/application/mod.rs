//! How issues are read and changed: the service and the ports it needs.
mod outbox;
mod ports;
mod service;

pub use outbox::{NoteOutbox, OpenLead, OutboxRow, OutboxState, Reowed};
pub use ports::{
    Appender, CommitRefusal, Decided, DecisionRecord, ExternalIssues, IssueCursor, IssueFilter,
    IssueFuture, IssuePage, IssuePolicyEvaluator, IssueStore, NewIssue, NumberPage, OpenIssues,
    Opening, OutsideIssue, PolicyAnswer, PolicyUnavailable, ProjectSource, SourceError,
    SourceFuture, StoreError, ThreadAction, ThreadFacts, WallClock,
};
pub use service::{
    CreateIssue, IssueError, IssueRead, IssueRef, IssuesService, PersonChange, SyncReport,
    TextField, MAX_ENTRIES, MAX_LIST,
};
