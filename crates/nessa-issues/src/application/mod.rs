//! How issues are read and changed: the service and the ports it needs.
mod ports;
mod service;

pub use ports::{
    CommitRefusal, DecisionRecord, ExternalIssues, IssueFilter, IssueFuture, IssuePolicyEvaluator,
    IssueStore, NewIssue, OpenIssues, Opening, OutsideIssue, PolicyAnswer, PolicyUnavailable,
    ProjectSource, SourceError, SourceFuture, StoreError, ThreadAction, ThreadFacts, WallClock,
};
pub use service::{
    CreateIssue, IssueError, IssueRead, IssueRef, IssuesService, PersonChange, SyncReport,
    MAX_ENTRIES, MAX_LIST,
};
