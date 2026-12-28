use super::ports::AccessError;
use crate::domain::{OrganizationId, OwnerRef};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SharedKind {
    Channel,
    Conversation,
    Issue,
}

impl SharedKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Channel => "channel",
            Self::Conversation => "conversation",
            Self::Issue => "issue",
        }
    }

    pub fn parse(kind: &str) -> Option<Self> {
        match kind {
            "channel" => Some(Self::Channel),
            "conversation" => Some(Self::Conversation),
            "issue" => Some(Self::Issue),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SharedResource<'a> {
    pub kind: SharedKind,
    pub id: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShareRole {
    Read,
    Comment,
    Use,
}

impl ShareRole {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Comment => "read+comment",
            Self::Use => "read+comment+drive",
        }
    }

    pub fn parse(role: &str) -> Option<Self> {
        match role {
            "read" => Some(Self::Read),
            "read+comment" => Some(Self::Comment),
            "read+comment+drive" => Some(Self::Use),
            _ => None,
        }
    }

    pub fn capabilities(self) -> &'static [&'static str] {
        match self {
            Self::Read => &["read"],
            Self::Comment => &["read", "comment"],
            Self::Use => &["read", "comment", "drive"],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareRow {
    pub subject: OwnerRef,
    pub role: ShareRole,
    pub ends_at_ms: Option<u64>,
}

pub trait ShareRows: Send + Sync {
    fn reaching(
        &self,
        organization: &OrganizationId,
        resource: SharedResource<'_>,
    ) -> Result<Vec<ShareRow>, AccessError>;
}
