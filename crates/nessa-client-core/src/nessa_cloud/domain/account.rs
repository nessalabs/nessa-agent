use std::fmt::{Debug, Formatter, Result as FormatResult};

/// The Nessa Cloud account a phone is signed in to, as the issuer's phone
/// token states it. The token is kept so the phone can present it; it is
/// never printed.
#[derive(Clone, Eq, PartialEq)]
pub struct CloudAccount {
    pub(crate) user_id: String,
    pub(crate) username: Option<String>,
    pub(crate) email: Option<String>,
    pub(crate) tier: String,
    pub(crate) expires_at_s: u64,
    pub(crate) phone_token: String,
}

impl CloudAccount {
    /// The account's user id, from the verified token.
    pub fn user_id(&self) -> &str {
        &self.user_id
    }
    /// The account's username, as the sign-in answer named it.
    pub fn username(&self) -> Option<&str> {
        self.username.as_deref()
    }
    /// The account's email, as the sign-in answer named it.
    pub fn email(&self) -> Option<&str> {
        self.email.as_deref()
    }
    /// The account's plan, from the verified token.
    pub fn tier(&self) -> &str {
        &self.tier
    }
    /// When the phone token expires, in Unix seconds.
    pub fn expires_at_s(&self) -> u64 {
        self.expires_at_s
    }
    /// Whether the phone token has expired at `now_s`.
    pub fn expired(&self, now_s: u64) -> bool {
        now_s >= self.expires_at_s
    }
    pub(crate) fn phone_token(&self) -> &str {
        &self.phone_token
    }
}

impl Debug for CloudAccount {
    fn fmt(&self, output: &mut Formatter<'_>) -> FormatResult {
        output
            .debug_struct("CloudAccount")
            .field("user_id", &self.user_id)
            .field("tier", &self.tier)
            .field("expires_at_s", &self.expires_at_s)
            .finish_non_exhaustive()
    }
}
