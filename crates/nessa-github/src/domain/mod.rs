mod pull_merge;
mod repository;
pub use pull_merge::{MergeMethod, PullMerge};
pub use repository::{
    parse_rfc3339, rfc3339, BranchName, CommitSha, GithubListedState, GithubReadInputError,
    GithubReadKind, GithubRepository, GithubUserRead, GithubWriteKind,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GithubAccount {
    pub id: u64,
    pub login: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct AccessToken(zeroize::Zeroizing<String>);

impl AccessToken {
    pub fn new(token: String) -> Option<Self> {
        (!token.is_empty() && !token.chars().any(char::is_control))
            .then_some(Self(zeroize::Zeroizing::new(token)))
    }
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for AccessToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AccessToken(..)")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GithubSignIn {
    pub account: GithubAccount,
    pub token: AccessToken,
    pub refresh_token: Option<AccessToken>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectEnd {
    Expired,
    Denied,
    Cancelled,
    Rejected,
    Unreachable,
    StoreUnavailable,
    AuditUnavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GithubStatus {
    SignedOut {
        last: Option<ConnectEnd>,
        unrecorded: bool,
    },
    Connecting {
        user_code: String,
        verification_uri: String,
        expires_in_seconds: u64,
    },
    Connected {
        account: GithubAccount,
        unrecorded: bool,
    },
}
