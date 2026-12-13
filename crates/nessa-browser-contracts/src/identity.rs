//! Identities the browser phases pass across a seam.
//!
//! `TabId` is the tab. `DocumentToken` is the document in that tab, minted
//! again when a new document is committed and left alone by `pushState`.
//! `RequestId` is one effect. `PolicyRevision` is the revision a host has
//! applied or a grant was stamped with. `Deadline` is a moment the caller
//! already read from `nessa_timer`.

use std::fmt;

pub use nessa_timer::Moment;

use crate::caps::MAX_REQUEST_ID_BYTES;

/// Why an identity string was rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IdentityError {
    /// The text does not use the required prefix.
    Prefix,
    /// The number is missing, padded, or not a canonical `u64`.
    Number,
    /// The token is empty or longer than its cap.
    Length,
    /// The token is not a single visible ASCII word.
    Character,
}

impl fmt::Display for IdentityError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Prefix => "identity prefix",
            Self::Number => "identity number",
            Self::Length => "identity length",
            Self::Character => "identity character",
        })
    }
}

impl std::error::Error for IdentityError {}

pub(crate) fn graphic_token(text: &str, max: usize) -> Result<String, IdentityError> {
    if text.is_empty() || text.len() > max {
        return Err(IdentityError::Length);
    }
    if !text.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err(IdentityError::Character);
    }
    Ok(text.to_string())
}

fn canonical_u64(text: &str) -> Result<u64, IdentityError> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(IdentityError::Number);
    }
    if text.len() > 1 && text.starts_with('0') {
        return Err(IdentityError::Number);
    }
    text.parse().map_err(|_| IdentityError::Number)
}

/// A browser tab, written `web:` plus a canonical number.
///
/// The desktop tab list mints the live id. This type parses that spelling.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct TabId(u64);

impl TabId {
    /// The tab numbered `number`.
    pub const fn from_number(number: u64) -> Self {
        Self(number)
    }

    /// The number in `web:N`.
    pub const fn number(self) -> u64 {
        self.0
    }

    /// Parse `web:` plus a canonical number.
    pub fn parse(text: &str) -> Result<Self, IdentityError> {
        let rest = text.strip_prefix("web:").ok_or(IdentityError::Prefix)?;
        canonical_u64(rest).map(Self)
    }
}

impl fmt::Display for TabId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "web:{}", self.0)
    }
}

/// The document loaded in a tab.
///
/// A commit, a reload, and a reopen mint a new token. `pushState` does not.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct DocumentToken(u64);

impl DocumentToken {
    /// The document numbered `number`.
    pub const fn from_number(number: u64) -> Self {
        Self(number)
    }

    /// The number in `doc:N`.
    pub const fn number(self) -> u64 {
        self.0
    }

    /// Parse `doc:` plus a canonical number.
    pub fn parse(text: &str) -> Result<Self, IdentityError> {
        let rest = text.strip_prefix("doc:").ok_or(IdentityError::Prefix)?;
        canonical_u64(rest).map(Self)
    }
}

impl fmt::Display for DocumentToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "doc:{}", self.0)
    }
}

/// One effect request. A repeat of the same id is the same effect.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct RequestId(String);

impl RequestId {
    /// A visible ASCII token, at most [`MAX_REQUEST_ID_BYTES`] bytes.
    pub fn parse(text: &str) -> Result<Self, IdentityError> {
        graphic_token(text, MAX_REQUEST_ID_BYTES).map(Self)
    }

    /// The token as stored.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RequestId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A browser policy revision.
///
/// The number is the revision the host has applied, or the revision a grant
/// was stamped with. This crate does not parse a policy document.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct PolicyRevision(u64);

impl PolicyRevision {
    /// A revision of `value`.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// The number stored in this revision.
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for PolicyRevision {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// A moment by which an effect must have been admitted.
///
/// The caller reads the clock and passes the moment in. Comparing a deadline
/// does not read the clock again.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Deadline {
    at: Moment,
}

impl Deadline {
    /// A deadline at `moment`.
    pub const fn at(moment: Moment) -> Self {
        Self { at: moment }
    }

    /// The moment this deadline names.
    pub const fn moment(self) -> Moment {
        self.at
    }

    /// Whether `now` has reached this deadline.
    ///
    /// Equal counts as passed: the moment has arrived, so the effect is not started.
    pub fn has_passed(self, now: Moment) -> bool {
        now >= self.at
    }
}
