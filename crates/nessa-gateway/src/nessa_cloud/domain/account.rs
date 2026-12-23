use std::fmt;

use super::GatewayPublicKey;

pub const MAX_USER_ID_BYTES: usize = 128;
pub const MAX_USERNAME_BYTES: usize = 64;
pub const MAX_EMAIL_BYTES: usize = 320;
pub const MAX_ENDPOINT_BYTES: usize = 512;
pub const MIN_EXPIRES_AT_SECONDS: u64 = 1;
pub const MAX_EXPIRES_AT_SECONDS: u64 = 9_007_199_254_740_991;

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
        let user_id = strict_bounded(user_id, MAX_USER_ID_BYTES, CloudProblem::UserId)?;
        let username = match username {
            Some(value) => Some(strict_bounded(
                value,
                MAX_USERNAME_BYTES,
                CloudProblem::Username,
            )?),
            None => None,
        };
        let email = match email {
            Some(value) => Some(strict_bounded(value, MAX_EMAIL_BYTES, CloudProblem::Email)?),
            None => None,
        };
        if !(MIN_EXPIRES_AT_SECONDS..=MAX_EXPIRES_AT_SECONDS).contains(&expires_at_seconds) {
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
pub struct AccountToken(String);

impl AccountToken {
    pub fn new(raw: String) -> Result<Self, CloudProblem> {
        AdmissionToken::new(raw).map(|token| Self(token.0))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for AccountToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AccountToken(..)")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountAccess {
    pub account: String,
    pub person: String,
    pub username: Option<String>,
    pub device: String,
    pub tier: CloudTier,
    pub token: AccountToken,
}

#[derive(Clone, PartialEq, Eq)]
pub struct VerifiedCloudConnection {
    account: CloudAccount,
    gateway_key: GatewayPublicKey,
    hooks_url: String,
    admission_token: AdmissionToken,
    account_token: Option<AccountToken>,
    signed_in_by: String,
}

impl VerifiedCloudConnection {
    pub fn new(
        account: CloudAccount,
        gateway_key: GatewayPublicKey,
        hooks_url: String,
        admission_token: AdmissionToken,
    ) -> Result<Self, CloudProblem> {
        let hooks_url = strict_bounded(hooks_url, MAX_ENDPOINT_BYTES, CloudProblem::Endpoint)?;
        Ok(Self {
            account,
            gateway_key,
            hooks_url,
            admission_token,
            account_token: None,
            signed_in_by: String::new(),
        })
    }

    pub fn with_account_token(mut self, token: Option<AccountToken>) -> Self {
        self.account_token = token;
        self
    }

    pub fn with_signed_in_by(mut self, person: String) -> Self {
        self.signed_in_by = person;
        self
    }

    pub fn signed_in_by(&self) -> &str {
        &self.signed_in_by
    }

    pub fn account_token(&self) -> Option<&AccountToken> {
        self.account_token.as_ref()
    }

    pub fn account_access(&self) -> Option<AccountAccess> {
        Some(AccountAccess {
            account: self.account.user_id.clone(),
            person: self.signed_in_by.clone(),
            username: self.account.username.clone(),
            device: self.gateway_key.device_id(),
            tier: self.account.tier,
            token: self.account_token.clone()?,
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
            .field("admission_token", &self.admission_token)
            .field("account_token", &self.account_token)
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
    pub fn is_outage(self) -> bool {
        match self {
            Self::StoreUnavailable | Self::AuditUnavailable => true,
            Self::Denied | Self::Expired | Self::Rejected | Self::VaultLocked => false,
        }
    }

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
