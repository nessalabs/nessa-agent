use std::fmt;

use super::GatewayPublicKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudProblem {
    UserId,
    Username,
    Email,
    Tier,
    Provider,
    Expiry,
    Token,
    Endpoint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignInProvider {
    Google,
    Apple,
    Github,
    Email,
}

impl SignInProvider {
    pub fn parse(text: &str) -> Result<Self, CloudProblem> {
        match text {
            "google" => Ok(Self::Google),
            "apple" => Ok(Self::Apple),
            "github" => Ok(Self::Github),
            "email" => Ok(Self::Email),
            _ => Err(CloudProblem::Provider),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Apple => "apple",
            Self::Github => "github",
            Self::Email => "email",
        }
    }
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
    user_id: String,
    username: Option<String>,
    email: Option<String>,
    tier: CloudTier,
    expires_at_seconds: u64,
}

impl CloudAccount {
    pub fn new(
        user_id: String,
        username: Option<String>,
        email: Option<String>,
        tier: CloudTier,
        expires_at_seconds: u64,
    ) -> Result<Self, CloudProblem> {
        let user_id = bounded_non_empty(user_id, 128, CloudProblem::UserId)?;
        let username = match username {
            Some(value) if !value.trim().is_empty() => {
                Some(bounded_non_empty(value, 64, CloudProblem::Username)?)
            }
            _ => None,
        };
        let email = match email {
            Some(value) if !value.trim().is_empty() => {
                Some(bounded_non_empty(value, 320, CloudProblem::Email)?)
            }
            _ => None,
        };
        if expires_at_seconds == 0 || expires_at_seconds > 9_007_199_254_740_991 {
            return Err(CloudProblem::Expiry);
        }
        Ok(Self {
            user_id,
            username,
            email,
            tier,
            expires_at_seconds,
        })
    }

    pub fn user_id(&self) -> &str {
        &self.user_id
    }

    pub fn username(&self) -> Option<&str> {
        self.username.as_deref()
    }

    pub fn email(&self) -> Option<&str> {
        self.email.as_deref()
    }

    pub fn tier(&self) -> CloudTier {
        self.tier
    }

    pub fn expires_at_seconds(&self) -> u64 {
        self.expires_at_seconds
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

#[derive(Clone, PartialEq, Eq)]
pub struct VerifiedCloudConnection {
    account: CloudAccount,
    gateway_key: GatewayPublicKey,
    hooks_url: String,
    relay_url: String,
    admission_token: AdmissionToken,
}

impl VerifiedCloudConnection {
    pub fn new(
        account: CloudAccount,
        gateway_key: GatewayPublicKey,
        hooks_url: String,
        relay_url: String,
        admission_token: AdmissionToken,
    ) -> Result<Self, CloudProblem> {
        let hooks_url = bounded_non_empty(hooks_url, 512, CloudProblem::Endpoint)?;
        let relay_url = bounded_non_empty(relay_url, 256, CloudProblem::Endpoint)?;
        Ok(Self {
            account,
            gateway_key,
            hooks_url,
            relay_url,
            admission_token,
        })
    }

    pub fn account(&self) -> &CloudAccount {
        &self.account
    }

    pub fn gateway_key(&self) -> GatewayPublicKey {
        self.gateway_key
    }

    pub fn hooks_url(&self) -> &str {
        &self.hooks_url
    }

    pub fn relay_url(&self) -> &str {
        &self.relay_url
    }

    pub fn admission_token(&self) -> &AdmissionToken {
        &self.admission_token
    }
}

impl fmt::Debug for VerifiedCloudConnection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VerifiedCloudConnection")
            .field("account", &self.account)
            .field("gateway_key", &self.gateway_key)
            .field("hooks_url", &self.hooks_url)
            .field("relay_url", &self.relay_url)
            .field("admission_token", &self.admission_token)
            .finish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectEnd {
    Denied,
    Expired,
    Rejected,
    VaultLocked,
    StoreUnavailable,
    AuditUnavailable,
}

impl ConnectEnd {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Denied => "denied",
            Self::Expired => "expired",
            Self::Rejected => "rejected",
            Self::VaultLocked => "vault_locked",
            Self::StoreUnavailable => "nessa_cloud_storage_unavailable",
            Self::AuditUnavailable => "nessa_cloud_audit_unavailable",
        }
    }
}

fn bounded_non_empty(
    value: String,
    max_bytes: usize,
    problem: CloudProblem,
) -> Result<String, CloudProblem> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.len() > max_bytes || trimmed.chars().any(char::is_control) {
        return Err(problem);
    }
    Ok(trimmed.to_owned())
}
