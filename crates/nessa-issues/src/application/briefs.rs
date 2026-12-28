use super::IssueFuture;
use crate::domain::{AssignmentId, Description, IssueId, IssueNumber, ThreadId, Title};
use nessa_auth_ports::domain::Owner;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BriefState {
    Owed,
    Sent,
    Dropped,
}

impl BriefState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owed => "owed",
            Self::Sent => "sent",
            Self::Dropped => "dropped",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "owed" => Self::Owed,
            "sent" => Self::Sent,
            "dropped" => Self::Dropped,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BriefRow {
    pub assignment: AssignmentId,
    pub owner: Owner,
    pub issue: IssueId,
    pub number: IssueNumber,
    pub thread: ThreadId,
    pub title: Title,
    pub description: Description,
    pub attempts: u32,
    pub generation: u32,
}

pub trait LeadBriefs: Send + Sync {
    fn due_briefs(&self, now: i64, limit: usize) -> IssueFuture<'_, Vec<BriefRow>>;

    fn brief_state(&self, assignment: AssignmentId) -> IssueFuture<'_, Option<BriefState>>;

    fn settle_brief(
        &self,
        assignment: AssignmentId,
        to: BriefState,
        now: i64,
    ) -> IssueFuture<'_, bool>;

    fn defer_brief(&self, assignment: AssignmentId, at: i64, now: i64) -> IssueFuture<'_, ()>;

    fn renew_brief(
        &self,
        assignment: AssignmentId,
        generation: u32,
        at: i64,
        now: i64,
    ) -> IssueFuture<'_, bool>;
}
