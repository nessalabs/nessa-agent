use super::IssueFuture;
use crate::domain::{AssignmentId, CommentBody, EntryId, IssueId, IssueNumber, ThreadId};
use nessa_auth_ports::domain::{Owner, PrincipalId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutboxState {
    Owed,
    Left,
    Recall,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutboxRow {
    pub entry: EntryId,
    pub owner: Owner,
    pub issue: IssueId,
    pub number: IssueNumber,
    pub assignment: AssignmentId,
    pub thread: ThreadId,
    pub actor_principal: PrincipalId,
    pub actor_surface: String,
    pub body: CommentBody,
    pub state: OutboxState,
    pub attempts: u32,
    pub tried: bool,
    pub next_attempt_at: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reowed {
    Owed {
        assignment: AssignmentId,
        thread: ThreadId,
    },
    Dropped,
    Unchanged,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenLead {
    pub owner: Owner,
    pub issue: IssueId,
    pub assignment: AssignmentId,
    pub thread: ThreadId,
}

pub trait NoteOutbox: Send + Sync {
    fn due(&self, now: i64, limit: usize) -> IssueFuture<'_, Vec<OutboxRow>>;

    fn left_before(&self, before: i64, limit: usize) -> IssueFuture<'_, Vec<OutboxRow>>;

    fn mark_tried(&self, entry: EntryId, assignment: AssignmentId) -> IssueFuture<'_, bool>;

    fn mark_left(
        &self,
        entry: EntryId,
        assignment: AssignmentId,
        now: i64,
    ) -> IssueFuture<'_, bool>;

    fn mark_dead(
        &self,
        entry: EntryId,
        assignment: AssignmentId,
        now: i64,
    ) -> IssueFuture<'_, bool>;

    fn reopen(&self, entry: EntryId, assignment: AssignmentId, now: i64) -> IssueFuture<'_, bool>;

    fn reowe(&self, entry: EntryId, now: i64) -> IssueFuture<'_, Reowed>;

    fn settle(
        &self,
        entry: EntryId,
        assignment: AssignmentId,
        from: OutboxState,
    ) -> IssueFuture<'_, bool>;

    fn defer(&self, entry: EntryId, at: i64, now: i64) -> IssueFuture<'_, ()>;

    fn lead_open(&self, assignment: AssignmentId, thread: ThreadId) -> IssueFuture<'_, bool>;

    fn open_leads(&self, after: AssignmentId, limit: usize) -> IssueFuture<'_, Vec<OpenLead>>;
}
