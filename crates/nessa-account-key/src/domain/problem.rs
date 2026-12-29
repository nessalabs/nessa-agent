use nessa_cloud_sealing::SealingProblem;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyServiceProblem {
    Unavailable,
    SlowDown { seconds: u32 },
    SignInRequired,
    Malformed,
    Changed { current: u64 },
    AccountKeyReplaced { newest: u32 },
    KeyInUse,
    ProofRefused,
    Forbidden,
    NotFound,
    RequestReused,
    Refused,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountKeyProblem {
    VaultLocked,
    StorageUnavailable,
    AuditUnavailable,
    NotConnected,
    Service(KeyServiceProblem),
    AlreadyExists,
    Missing,
    RecoveryCodeMissing,
    RecoveryCodeWrong,
    RecoveryCodeNeeded,
    Replaced { version: u32 },
    NeedsUnlock,
    ApprovalNotFound,
    ApprovalNumberWrong,
    DeviceNotFound,
    LastDevice,
    NessaCannotHelp,
    NotTrusted,
    PersonChanged { code: String },
    PersonNotFound,
    TooManyPeople,
    KeyNotFound,
    KeyChanging,
    NotAllowed,
    NoRandomness,
}

impl From<KeyServiceProblem> for AccountKeyProblem {
    fn from(problem: KeyServiceProblem) -> Self {
        match problem {
            KeyServiceProblem::AccountKeyReplaced { .. } => Self::KeyChanging,
            other => Self::Service(other),
        }
    }
}

impl From<SealingProblem> for AccountKeyProblem {
    fn from(problem: SealingProblem) -> Self {
        match problem {
            SealingProblem::NoRandomness => Self::NoRandomness,
            SealingProblem::Malformed
            | SealingProblem::CannotOpen
            | SealingProblem::UnusableKey => Self::NotTrusted,
        }
    }
}

impl KeyServiceProblem {
    #[must_use]
    pub fn cause(&self) -> &'static str {
        match self {
            Self::Unavailable => "unavailable",
            Self::SlowDown { .. } => "slow_down",
            Self::SignInRequired => "sign_in_required",
            Self::Malformed => "malformed",
            Self::Changed { .. } => "changed",
            Self::AccountKeyReplaced { .. } => "account_key_replaced",
            Self::KeyInUse => "key_in_use",
            Self::ProofRefused => "proof_refused",
            Self::Forbidden => "forbidden",
            Self::NotFound => "not_found",
            Self::RequestReused => "request_reused",
            Self::Refused => "refused",
        }
    }
}

impl AccountKeyProblem {
    #[must_use]
    pub fn cause(&self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::StorageUnavailable => "storage_unavailable",
            Self::AuditUnavailable => "audit_unavailable",
            Self::NotConnected => "not_connected",
            Self::Service(problem) => problem.cause(),
            Self::AlreadyExists => "account_key_exists",
            Self::Missing => "account_key_missing",
            Self::RecoveryCodeMissing => "recovery_code_missing",
            Self::NeedsUnlock => "needs_unlock",
            Self::RecoveryCodeWrong => "recovery_code_wrong",
            Self::RecoveryCodeNeeded => "recovery_code_needed",
            Self::Replaced { .. } => "key_replaced",
            Self::ApprovalNotFound => "approval_not_found",
            Self::ApprovalNumberWrong => "approval_number_wrong",
            Self::DeviceNotFound => "device_not_found",
            Self::LastDevice => "last_device",
            Self::NessaCannotHelp => "nessa_cannot_help",
            Self::NotTrusted => "not_trusted",
            Self::PersonChanged { .. } => "person_changed",
            Self::PersonNotFound => "person_not_found",
            Self::TooManyPeople => "too_many_people",
            Self::KeyNotFound => "key_not_found",
            Self::KeyChanging => "key_changing",
            Self::NotAllowed => "not_allowed",
            Self::NoRandomness => "no_randomness",
        }
    }
}
