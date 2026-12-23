use std::fmt;

pub const MAX_ACCOUNT_BYTES: usize = 128;
pub const MAX_NAME_BYTES: usize = 256;
pub const MAX_EMAIL_BYTES: usize = 320;
pub const MIN_EXPIRES_AT_SECONDS: u64 = 1;
pub const MAX_EXPIRES_AT_SECONDS: u64 = 9_007_199_254_740_991;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudProblem {
    Account,
    Name,
    Email,
    Tier,
    Token,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudTier {
    Free,
    Pro,
    Max,
    Custom,
}

impl CloudTier {
    pub fn parse(text: &str) -> Result<Self, CloudProblem> {
        match text {
            "free" => Ok(Self::Free),
            "pro" => Ok(Self::Pro),
            "max" => Ok(Self::Max),
            "custom" => Ok(Self::Custom),
            _ => Err(CloudProblem::Tier),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Pro => "pro",
            Self::Max => "max",
            Self::Custom => "custom",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloudAccount {
    id: String,
    name: Option<String>,
    email: Option<String>,
}

impl CloudAccount {
    pub fn new(
        id: String,
        name: Option<String>,
        email: Option<String>,
    ) -> Result<Self, CloudProblem> {
        Ok(Self {
            id: strict_bounded(id, MAX_ACCOUNT_BYTES, CloudProblem::Account)?,
            name: name
                .map(|name| strict_bounded(name, MAX_NAME_BYTES, CloudProblem::Name))
                .transpose()?,
            email: email
                .map(|email| strict_bounded(email, MAX_EMAIL_BYTES, CloudProblem::Email))
                .transpose()?,
        })
    }

    pub fn of(id: &str, name: Option<String>, email: Option<String>) -> Self {
        let shown = |text: Option<String>, most| {
            text.and_then(|text| strict_bounded(text, most, CloudProblem::Name).ok())
        };
        Self {
            id: id.to_owned(),
            name: shown(name, MAX_NAME_BYTES),
            email: shown(email, MAX_EMAIL_BYTES),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn email(&self) -> Option<&str> {
        self.email.as_deref()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct AdmissionToken(String);

impl AdmissionToken {
    pub fn new(raw: String) -> Result<Self, CloudProblem> {
        if raw.is_empty()
            || raw.len() > 8192
            || raw
                .bytes()
                .any(|byte| !(byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.')))
        {
            return Err(CloudProblem::Token);
        }
        if raw.split('.').count() != 2 {
            return Err(CloudProblem::Token);
        }
        Ok(Self(raw))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for AdmissionToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AdmissionToken(..)")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectEnd {
    Denied,
    Expired,
    Rejected,
    VaultLocked,
    CloudUnreachable,
    SignedOutByCloud,
    StoreUnavailable,
    AuditUnavailable,
}

impl ConnectEnd {
    pub fn is_outage(self) -> bool {
        match self {
            Self::StoreUnavailable | Self::AuditUnavailable => true,
            Self::Denied
            | Self::Expired
            | Self::Rejected
            | Self::VaultLocked
            | Self::CloudUnreachable
            | Self::SignedOutByCloud => false,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Denied => "denied",
            Self::Expired => "expired",
            Self::Rejected => "rejected",
            Self::VaultLocked => "vault_locked",
            Self::CloudUnreachable => "nessa_cloud_unreachable",
            Self::SignedOutByCloud => "signed_out_by_nessa_cloud",
            Self::StoreUnavailable => "nessa_cloud_storage_unavailable",
            Self::AuditUnavailable => "nessa_cloud_audit_unavailable",
        }
    }
}

fn strict_bounded(
    value: String,
    max_bytes: usize,
    problem: CloudProblem,
) -> Result<String, CloudProblem> {
    if value.is_empty()
        || value.len() > max_bytes
        || value.trim() != value
        || value.chars().any(char::is_control)
    {
        return Err(problem);
    }
    Ok(value)
}
