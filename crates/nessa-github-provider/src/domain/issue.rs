use super::reaction::Reaction;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueState {
    Open,
    Closed,
    NotPlanned,
}

impl IssueState {
    pub fn status(self) -> &'static str {
        match self {
            Self::Open => "todo",
            Self::Closed => "done",
            Self::NotPlanned => "canceled",
        }
    }

    pub fn native(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Closed => "closed",
            Self::NotPlanned => "not_planned",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReactionCount {
    pub reaction: Reaction,
    pub count: u64,
    pub mine: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssueComment {
    pub id: String,
    pub author: String,
    pub body: String,
    pub reactions: Vec<ReactionCount>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GithubIssue {
    pub handle: String,
    pub node: String,
    pub transferred_from: Option<u64>,
    pub repository: u64,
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
    pub color: String,
}

impl GithubIssue {
    pub fn address(&self) -> String {
        format!("{}#{}", self.repository_name, self.number)
    }

    pub fn has_comment(&self, comment: &str) -> bool {
        self.comments.iter().any(|c| c.id == comment)
    }
}
