//! What an issue is and how it may change, with no storage or transport.
//!
//! ```text
//! values ◀── ids ◀── external
//!   ▲          ▲         ▲
//!   └── issue ─┴─────────┘ ◀── entry
//! ```
//! Arrows point at what a module uses.
mod entry;
mod external;
mod ids;
mod issue;
mod mirror;
mod values;

pub use entry::{DecisionRef, Entry, EntryKind};
pub use external::{ExternalIssue, ExternalProject, ExternalSource, GithubIssueRef, GithubRepo};
pub use ids::{Actor, EntryId, IssueId, IssueNumber, Owner, ProjectId, ThreadId};
pub use issue::{
    AgentMove, Assignment, AssignmentId, AssignmentRecord, Change, EndReason, Issue, IssueEdit,
    IssueEvent, IssueRefusal, OpenedValues, PersonMove, Role, Tally,
};
pub use mirror::{text_hash, tracker_text, tracker_title, LinkRole, Seen, TrackerText};
pub use values::{
    CommentBody, Description, Intent, Label, Labels, Priority, Status, Title, ValueError,
};
