#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudProblem {
    Unavailable,
    SlowDown { seconds: u32 },
    SignInRequired,
    Paused,
    CopiesStopped,
    AttemptReplaced,
    Changed,
    KeyReplaced,
    AccountKeyReplaced,
    PartsMissing,
    LimitReached,
    NotFound,
    CursorExpired,
    Malformed,
    Refused { code: &'static str },
}

impl CloudProblem {
    pub fn cause(self) -> &'static str {
        match self {
            Self::Unavailable => "unavailable",
            Self::SlowDown { .. } => "slow_down",
            Self::SignInRequired => "sign_in_required",
            Self::Paused => "paused",
            Self::CopiesStopped => "copies_stopped",
            Self::AttemptReplaced => "attempt_replaced",
            Self::Changed => "changed",
            Self::KeyReplaced => "key_replaced",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::PartsMissing => "parts_missing",
            Self::LimitReached => "limit_reached",
            Self::NotFound => "not_found",
            Self::CursorExpired => "cursor_expired",
            Self::Malformed => "malformed",
            Self::Refused { code } => code,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyProblem {
    VaultLocked,
    Missing,
    NotSignedIn,
    Changing,
    Unavailable,
    SlowDown { seconds: u32 },
    StorageUnavailable,
    NotFound,
    NotTrusted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreProblem {
    Moved,
    RequestReused,
    Unavailable(String),
    Corrupt(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceProblem {
    Gone,
    Unavailable(String),
}
