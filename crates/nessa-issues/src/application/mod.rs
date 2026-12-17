mod briefs;
mod linked_work;
mod mirrors;
mod outbox;
mod ports;
pub mod provider;
mod provider_writes;
mod service;
mod source_ports;
mod sync;

pub use briefs::{BriefRow, BriefState, LeadBriefs};
pub use linked_work::{
    LinkedError, LinkedRead, LinkedWorkNotifier, LinkedWorkReads, LinkedWorkSource, Refresh,
    SignInMark, FRESH_MS, FRESH_WHILE_RUNNING_MS, LINKED_WORK_EVENTS, MAX_FETCHES,
    RATE_LIMIT_PAUSE_MS, REFRESH_FLOOR_MS,
};
pub use mirrors::{
    github_scope, new_mirror, MirrorBinding, MirrorCard, MirrorExtras, MirrorLinkRow, MirrorPage, MirrorRefusal,
    MirrorStore, MirrorWrite, PageEffect, ScopeRow, ScopeSet, Shared, GITHUB_REGISTRATION,
};
pub use outbox::{NoteOutbox, OpenLead, OutboxRow, OutboxState, Reowed};
pub use ports::{
    Appender, BoardFacts, CommitRefusal, Decided, DecisionRecord, GithubReadFacts, GithubReader,
    IssueActivity, IssueCursor, IssueFilter, IssueFuture, IssuePage, IssuePolicyEvaluator,
    IssueStore, NewIssue, NumberPage, Opening, PolicyAnswer, PolicyUnavailable, ProjectCount,
    SharedAction, SharedFacts, StoreError, ThreadAction, ThreadFacts, WallClock,
};
pub use provider_writes::{
    Journaled, ProviderWriteJournal, WriteAct, WriteKey, WriteReceipt, WriteRow, WriteSettled,
};
pub use service::{
    CommentFrom, CreateIssue, GithubReadRefused, IssueError, IssueRead, IssueRef, IssuesService,
    PersonChange, TextField, MAX_ENTRIES, MAX_LIST,
};
pub use source_ports::{
    ChangedPage, ExternalIssues, Fenced, GithubSource, Look, MirrorLink, OutsideIssue,
    OutsideState, RepoIdentity, Scan, Seeing, SourceError, SourceFuture, SourceKind, SourceRow,
    SourceStale, SourceState, SourceStore, SyncOutcome,
};
pub use sync::{
    due, IssueSources, Making, Quiet, RunEnd, RunnerState, SourceNotifier, SourceRefused,
    SourceView, SyncReport, FIRST_WITHIN_MINUTES, MAX_SCAN_ENTRIES, PAGES_PER_RUN,
    SCAN_MARGIN_SECONDS, SWEEP_PAGE, TIMER_MINUTES,
};
