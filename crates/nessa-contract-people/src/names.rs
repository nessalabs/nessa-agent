use crate::shapes::{
    ConnectorKind, ConnectorStatus, DirectoryCapability, EnterpriseMembershipSource,
    EnterpriseRole, MembershipRole, MembershipSource, MembershipState,
    OrganizationDirectoryListing, PrincipalKind, SessionCapability, SessionToolPreset,
    ShareAccessLevel,
};

impl EnterpriseRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Member => "member",
        }
    }
}
impl OrganizationDirectoryListing {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Listed => "listed",
            Self::Hidden => "hidden",
        }
    }
}
impl EnterpriseMembershipSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TokenClaim => "token_claim",
            Self::Roster => "roster",
            Self::Feed => "feed",
            Self::Listing => "listing",
        }
    }
}
impl ShareAccessLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Comment => "comment",
            Self::Use => "use",
        }
    }
}
impl MembershipSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Feed => "feed",
            Self::Listing => "listing",
            Self::Roster => "roster",
            Self::Token => "token",
        }
    }
}
impl PrincipalKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Human => "human",
            Self::Integration => "integration",
            Self::Agent => "agent",
            Self::Gateway => "gateway",
        }
    }
}
impl MembershipRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Member => "member",
        }
    }
}
impl MembershipState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Disabled => "disabled",
        }
    }
}
impl SessionCapability {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Comment => "comment",
            Self::Drive => "drive",
        }
    }
}
impl SessionToolPreset {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ReadOnlyTools => "read_only_tools",
            Self::NoShell => "no_shell",
            Self::AskEverything => "ask_everything",
            Self::All => "all",
        }
    }
}
impl DirectoryCapability {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
        }
    }
}
impl ConnectorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RemoteMcp => "remote_mcp",
            Self::GithubApp => "github_app",
        }
    }
}
impl ConnectorStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::NeedsConsent => "needs_consent",
            Self::ConsentPending => "consent_pending",
            Self::NotRequired => "not_required",
            Self::Unavailable => "unavailable",
        }
    }
}
