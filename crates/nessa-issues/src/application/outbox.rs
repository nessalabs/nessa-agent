//! The debt of a person's comment to the issue's lead thread
//! (nessa-agent#1540): one row per comment, owed to the lead **assignment**
//! open when the comment was written. The comment's own transaction writes
//! the row, and every transaction that ends that assignment recalls it; the
//! relay in the server's composition carries rows to the lead's conversation
//! and ends them with what that conversation answers.
//!
//! ```text
//! owed ──note left in the lead's conversation──▶ left
//!  │                                              │
//!  ├──lead's conversation is gone──▶ dead          │
//!  │                                │              │
//!  └──assignment ended (hand-off, lead removed, close, dead lead)──▶ recall
//! recall ──note taken or expired──▶ row deleted
//!        ──conversation gone after a note may have been left──▶ row deleted
//!        ──note withdrawn or absent, or gone before any leave──▶ owed to the open lead, or deleted
//! ```
//!
//! The row never says "delivered": the conversation's records own whether a
//! turn took the note. The statechart is
//! `docs/state/services/gateway/issue-agent-delivery.md`.
use super::IssueFuture;
use crate::domain::{AssignmentId, CommentBody, EntryId, IssueId, IssueNumber, Owner, ThreadId};
use nessa_auth::domain::PrincipalId;

/// Where a comment's debt stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutboxState {
    /// Owed to the row's assignment, not yet left in its conversation.
    Owed,
    /// Left in the assignment's conversation as a marked note.
    Left,
    /// The assignment ended: the note, if any, must be asked back.
    Recall,
    /// The assignment's conversation refused the note as gone; the lead is
    /// to be ended.
    Dead,
}

impl OutboxState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owed => "owed",
            Self::Left => "left",
            Self::Recall => "recall",
            Self::Dead => "dead",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "owed" => Self::Owed,
            "left" => Self::Left,
            "recall" => Self::Recall,
            "dead" => Self::Dead,
            _ => return None,
        })
    }
}

/// One comment's debt, with the values its note is built from. Every value
/// but the state is fixed when the row is owed, so leaving the note again is
/// the same request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutboxRow {
    pub entry: EntryId,
    pub owner: Owner,
    pub issue: IssueId,
    pub number: IssueNumber,
    pub assignment: AssignmentId,
    pub thread: ThreadId,
    /// The person who commented, and the surface they wrote from.
    pub actor_principal: PrincipalId,
    pub actor_surface: String,
    pub body: CommentBody,
    pub state: OutboxState,
    pub attempts: u32,
    /// Whether the relay may have left the note in the assignment's
    /// conversation. Set before each leave, so a crash between the leave
    /// and its mark still counts.
    pub tried: bool,
    pub next_attempt_at: i64,
    pub updated_at: i64,
}

/// What became of a recalled row moved on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reowed {
    /// Owed now to the issue's open lead.
    Owed {
        assignment: AssignmentId,
        thread: ThreadId,
    },
    /// No lead is open: the row is gone, and the comment is in the timeline.
    Dropped,
    /// The row was not recalled (or is gone): nothing changed.
    Unchanged,
}

/// An open lead assignment, as the startup sweep reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenLead {
    pub owner: Owner,
    pub issue: IssueId,
    pub assignment: AssignmentId,
    pub thread: ThreadId,
}

/// The relay's side of the outbox. Each call is one transaction, and each
/// write is guarded by the row's state and assignment, so a hand-off that
/// lands between the relay's read and its write always stands.
pub trait NoteOutbox: Send + Sync {
    /// Rows the relay acts on now: `owed`, `recall` and `dead` rows whose
    /// next attempt is due at `now`, oldest first, at most `limit`.
    fn due(&self, now: i64, limit: usize) -> IssueFuture<'_, Vec<OutboxRow>>;

    /// `left` rows not changed since `before`, oldest first, at most
    /// `limit`: the sweep asks their conversations where the note stands.
    fn left_before(&self, before: i64, limit: usize) -> IssueFuture<'_, Vec<OutboxRow>>;

    /// Record, before a leave, that the note may be in `assignment`'s
    /// conversation from now on; only while the row is owed to it. `false`
    /// when the row moved on, and then nothing is to be left.
    fn mark_tried(&self, entry: EntryId, assignment: AssignmentId) -> IssueFuture<'_, bool>;

    /// `owed -> left`, only while the row is owed to `assignment`.
    fn mark_left(
        &self,
        entry: EntryId,
        assignment: AssignmentId,
        now: i64,
    ) -> IssueFuture<'_, bool>;

    /// `owed|left -> dead`, only while the row is owed or left to
    /// `assignment`.
    fn mark_dead(
        &self,
        entry: EntryId,
        assignment: AssignmentId,
        now: i64,
    ) -> IssueFuture<'_, bool>;

    /// `left -> owed` to the same assignment, only while it is left to it:
    /// the note was not found where it was left, so it is left again.
    fn reopen(&self, entry: EntryId, assignment: AssignmentId, now: i64) -> IssueFuture<'_, bool>;

    /// A `recall` row moved to the issue's open lead, if one is open and is
    /// not the assignment it was recalled from; otherwise deleted.
    fn reowe(&self, entry: EntryId, now: i64) -> IssueFuture<'_, Reowed>;

    /// The row ended: deleted, only while it is in state `from` for
    /// `assignment`, so a hand-off that moved it on stands. `false` when
    /// it had moved on.
    fn settle(
        &self,
        entry: EntryId,
        assignment: AssignmentId,
        from: OutboxState,
    ) -> IssueFuture<'_, bool>;

    /// The row's next attempt put off to `at`, its state unchanged.
    fn defer(&self, entry: EntryId, at: i64, now: i64) -> IssueFuture<'_, ()>;

    /// Whether `assignment` is the open lead of an issue, held by `thread`:
    /// the note gate's question for a turn's admission.
    fn lead_open(&self, assignment: AssignmentId, thread: ThreadId) -> IssueFuture<'_, bool>;

    /// Open lead assignments after `after` (an assignment id), at most
    /// `limit`, in id order: the startup sweep of leads whose conversation
    /// is gone.
    fn open_leads(&self, after: AssignmentId, limit: usize) -> IssueFuture<'_, Vec<OpenLead>>;
}
