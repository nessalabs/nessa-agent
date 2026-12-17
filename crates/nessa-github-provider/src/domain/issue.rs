//! A GitHub issue as the provider reads it, and the rules that turn it into
//! the contract's generic issue: which workflow state it is in, what address
//! it has, and which comments belong to it.
use super::reaction::Reaction;

/// Whether an issue is open, done, or closed as not planned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueState {
    Open,
    Closed,
    NotPlanned,
}

impl IssueState {
    /// The product's issue status (`$defs/IssueStatus`) for this state.
    pub fn status(self) -> &'static str {
        match self {
            Self::Open => "todo",
            Self::Closed => "done",
            Self::NotPlanned => "canceled",
        }
    }

    /// GitHub's own name for the state, kept as the workflow's native value.
    pub fn native(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Closed => "closed",
            Self::NotPlanned => "not_planned",
        }
    }
}

/// How many people gave one reaction, and whether the signed-in person did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReactionCount {
    pub reaction: Reaction,
    pub count: u64,
    pub mine: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssueComment {
    /// The comment's GraphQL node id.
    pub id: String,
    pub author: String,
    pub body: String,
    pub reactions: Vec<ReactionCount>,
}

/// One issue, read whole: its fields, every comment, every reaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GithubIssue {
    /// The issue's GraphQL node id: the handle. GitHub keeps it across a
    /// transfer, so a moved issue keeps its Nessa issue.
    pub handle: String,
    pub repository: u64,
    /// `owner/name` of the repository it is in now.
    pub repository_name: String,
    pub number: u64,
    pub title: String,
    pub body: String,
    pub state: IssueState,
    pub author: String,
    pub labels: Vec<Label>,
    pub assignees: Vec<String>,
    pub milestone: Option<String>,
    pub locked: bool,
    pub url: String,
    pub reactions: Vec<ReactionCount>,
    pub comments: Vec<IssueComment>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    pub name: String,
    /// Six hex digits, as GitHub stores a label's colour.
    pub color: String,
}

impl GithubIssue {
    /// The item's address inside its scope: `owner/name#number`. It changes
    /// when the repository is renamed or the issue moves; the handle does not.
    pub fn address(&self) -> String {
        format!("{}#{}", self.repository_name, self.number)
    }

    /// Whether `comment` is one of this issue's comments. A reaction on a
    /// comment is only sent for a comment of the issue the caller named.
    pub fn has_comment(&self, comment: &str) -> bool {
        self.comments.iter().any(|c| c.id == comment)
    }
}
