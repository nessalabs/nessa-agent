use nessa_auth::{domain::DomainError, domain::NormalizedEmail};
pub use nessa_enterprise_core::{OrgState, MAX_REVISION};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeSet;

pub const MAX_ID_BYTES: usize = 128;
pub const MAX_SUBJECT_BYTES: usize = 255;
pub const MAX_NAME_CHARS: usize = 64;
pub const PERSON_ID_PREFIX: &str = "pe_";
pub const PERSON_ID_SUFFIX_CHARS: usize = 26;
const PERSON_ID_DOMAIN: &[u8] = b"nessa-person-id/v1";
const BASE32: &[u8] = b"abcdefghijklmnopqrstuvwxyz234567";

fn invalid<T>(field: &'static str, reason: &'static str) -> Result<T, DomainError> {
    Err(DomainError::InvalidValue { field, reason })
}

fn token(value: String, field: &'static str, max: usize) -> Result<Box<str>, DomainError> {
    if value.is_empty() || value.len() > max {
        return invalid(field, "must be 1 to the bound's bytes");
    }
    if !value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b':'))
    {
        return invalid(field, "must be ASCII letters, digits, '_', '-', '.' or ':'");
    }
    Ok(value.into_boxed_str())
}

fn text(value: String, field: &'static str, max: usize) -> Result<Box<str>, DomainError> {
    if value.is_empty() || value.len() > max {
        return invalid(field, "must be 1 to the bound's bytes");
    }
    if value.trim() != value || value.chars().any(char::is_control) {
        return invalid(
            field,
            "must not have surrounding whitespace or control characters",
        );
    }
    Ok(value.into_boxed_str())
}

fn name(value: String, field: &'static str) -> Result<Box<str>, DomainError> {
    if value.is_empty() || value.chars().count() > MAX_NAME_CHARS {
        return invalid(field, "must be 1 to 64 characters");
    }
    if value.trim() != value || value.chars().any(char::is_control) {
        return invalid(
            field,
            "must not have surrounding whitespace or control characters",
        );
    }
    Ok(value.into_boxed_str())
}

macro_rules! value {
    ($name:ident, $field:literal, $check:expr) => {
        #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
        pub struct $name(Box<str>);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
                ($check)(value.into(), $field).map(Self)
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}

value!(EnterpriseId, "enterprise id", |value, field| token(
    value,
    field,
    MAX_ID_BYTES
));
value!(InviteId, "invite id", |value, field| token(
    value,
    field,
    MAX_ID_BYTES
));
value!(Issuer, "issuer", |value, field| text(
    value,
    field,
    MAX_SUBJECT_BYTES
));
value!(ClientId, "client id", |value, field| text(
    value,
    field,
    MAX_SUBJECT_BYTES
));
value!(Subject, "subject", |value, field| text(
    value,
    field,
    MAX_SUBJECT_BYTES
));
value!(EnterpriseName, "enterprise name", name);
value!(OrgName, "organization name", name);

impl From<&OrgName> for EnterpriseName {
    fn from(organization: &OrgName) -> Self {
        Self(organization.0.clone())
    }
}
value!(PersonId, "person id", person_id);

fn person_id(value: String, field: &'static str) -> Result<Box<str>, DomainError> {
    let Some(suffix) = value.strip_prefix(PERSON_ID_PREFIX) else {
        return invalid(field, "must start with pe_");
    };
    if suffix.len() != PERSON_ID_SUFFIX_CHARS || !suffix.bytes().all(|byte| BASE32.contains(&byte))
    {
        return invalid(field, "must be pe_ and 26 lowercase base32 characters");
    }
    Ok(value.into_boxed_str())
}

pub const MAX_ENTERPRISE_ADMINS: usize = 64;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AdminSet(BTreeSet<PersonId>);

impl AdminSet {
    pub fn new(admins: BTreeSet<PersonId>) -> Result<Self, DomainError> {
        if admins.len() > MAX_ENTERPRISE_ADMINS {
            return invalid("admins", "at most 64 enterprise admins");
        }
        Ok(Self(admins))
    }

    pub fn people(&self) -> &BTreeSet<PersonId> {
        &self.0
    }
}

impl PersonId {
    pub fn of(binding: &Binding) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(PERSON_ID_DOMAIN);
        for part in [
            binding.issuer.as_str(),
            binding.client.as_str(),
            binding.subject.as_str(),
        ] {
            hasher.update((part.len() as u64).to_be_bytes());
            hasher.update(part.as_bytes());
        }
        let mut bytes = [0u8; 17];
        bytes.copy_from_slice(&hasher.finalize()[..17]);
        Self::from_bytes(bytes)
    }

    pub fn from_bytes(bytes: [u8; 17]) -> Self {
        let mut suffix = String::with_capacity(PERSON_ID_SUFFIX_CHARS);
        let mut buffer = 0u32;
        let mut bits = 0u32;
        for byte in bytes {
            buffer = (buffer << 8) | u32::from(byte);
            bits += 8;
            while bits >= 5 && suffix.len() < PERSON_ID_SUFFIX_CHARS {
                bits -= 5;
                suffix.push(char::from(BASE32[((buffer >> bits) & 31) as usize]));
            }
        }
        Self(format!("{PERSON_ID_PREFIX}{suffix}").into_boxed_str())
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Revision(nessa_enterprise_core::Revision);

impl Revision {
    pub const FIRST: Self = Self(nessa_enterprise_core::Revision::FIRST);

    pub fn new(value: u64) -> Result<Self, DomainError> {
        nessa_enterprise_core::Revision::new(value)
            .map(Self)
            .ok_or(DomainError::InvalidValue {
                field: "revision",
                reason: "must be 1 to 2^53-1",
            })
    }

    pub const fn get(self) -> u64 {
        self.0.get()
    }

    pub const fn next(self) -> Option<Self> {
        match self.0.next() {
            Some(next) => Some(Self(next)),
            None => None,
        }
    }

    pub(crate) const fn into_core(self) -> nessa_enterprise_core::Revision {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Milliseconds(nessa_enterprise_core::Milliseconds);

impl Milliseconds {
    pub fn new(value: u64) -> Result<Self, DomainError> {
        nessa_enterprise_core::Milliseconds::new(value)
            .map(Self)
            .ok_or(DomainError::InvalidValue {
                field: "milliseconds",
                reason: "must be 0 to 2^53-1",
            })
    }

    pub const fn get(self) -> u64 {
        self.0.get()
    }

    pub(crate) const fn into_core(self) -> nessa_enterprise_core::Milliseconds {
        self.0
    }

    pub(crate) const fn from_core(value: nessa_enterprise_core::Milliseconds) -> Self {
        Self(value)
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Binding {
    pub issuer: Issuer,
    pub client: ClientId,
    pub subject: Subject,
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct VerifiedEmail(NormalizedEmail);

impl VerifiedEmail {
    pub fn parse(value: &str) -> Result<Self, DomainError> {
        NormalizedEmail::parse(value).map(Self)
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Standing {
    Active,
    Suspended,
    Removed,
}

impl Standing {
    pub const ALL: [Self; 3] = [Self::Active, Self::Suspended, Self::Removed];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Suspended => "suspended",
            Self::Removed => "removed",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Directory {
    Listed,
    Hidden,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Sharing {
    On,
    Off,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct OrgPolicy {
    pub directory: Directory,
    pub sharing_out: Sharing,
    pub sharing_in: Sharing,
}

impl OrgPolicy {
    pub const OPEN: Self = Self {
        directory: Directory::Listed,
        sharing_out: Sharing::On,
        sharing_in: Sharing::On,
    };
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum MembershipSource {
    TokenClaim,
    Roster,
    Feed,
    Listing,
}

impl MembershipSource {
    pub const ALL: [Self; 4] = [Self::TokenClaim, Self::Roster, Self::Feed, Self::Listing];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TokenClaim => "tokenClaim",
            Self::Roster => "roster",
            Self::Feed => "feed",
            Self::Listing => "listing",
        }
    }

    pub const fn has_follower(self) -> bool {
        matches!(self, Self::Feed | Self::Listing)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ProviderRole {
    Admin,
    Member,
}

impl ProviderRole {
    pub const ALL: [Self; 2] = [Self::Admin, Self::Member];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Member => "member",
        }
    }
}

pub const MAX_FEED_CURSOR_BYTES: usize = 256;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct FeedCursor(String);

impl FeedCursor {
    pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
        let value = value.into();
        if value.is_empty()
            || value.len() > MAX_FEED_CURSOR_BYTES
            || value.chars().any(char::is_control)
        {
            return Err(DomainError::InvalidValue {
                field: "feed cursor",
                reason: "must be 1..=256 non-control bytes",
            });
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct IdentitySource {
    pub issuer: Issuer,
    pub client: ClientId,
    pub membership: MembershipSource,
}

impl IdentitySource {
    pub fn holds(&self, binding: &Binding) -> bool {
        self.issuer == binding.issuer && self.client == binding.client
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_minted_person_id_is_a_valid_person_id() {
        for seed in [[0u8; 17], [255u8; 17], [7u8; 17]] {
            let minted = PersonId::from_bytes(seed);
            assert_eq!(PersonId::new(minted.as_str()).unwrap(), minted);
        }
        assert_ne!(
            PersonId::from_bytes([1u8; 17]),
            PersonId::from_bytes([2u8; 17])
        );
    }

    #[test]
    fn spec_entid_013_one_sign_in_is_one_person_everywhere() {
        let binding = |issuer: &str, client: &str, subject: &str| Binding {
            issuer: Issuer::new(issuer).unwrap(),
            client: ClientId::new(client).unwrap(),
            subject: Subject::new(subject).unwrap(),
        };
        let ada = binding("https://acme.okta.com", "nessa", "ada");
        let id = PersonId::of(&ada);
        assert_eq!(id, PersonId::of(&ada.clone()));
        assert_eq!(PersonId::new(id.as_str()).unwrap(), id);
        for other in [
            binding("https://globex.okta.com", "nessa", "ada"),
            binding("https://acme.okta.com", "other", "ada"),
            binding("https://acme.okta.com", "nessa", "gil"),
            binding("https://acme.okta.com", "nessaa", "da"),
        ] {
            assert_ne!(PersonId::of(&other), id);
        }
    }

    #[test]
    fn person_ids_refuse_other_shapes() {
        assert!(PersonId::new("pe_abc").is_err());
        assert!(PersonId::new(format!("pe_{}", "A".repeat(26))).is_err());
        assert!(PersonId::new(format!("px_{}", "a".repeat(26))).is_err());
        assert!(PersonId::new(format!("pe_{}", "a".repeat(26))).is_ok());
    }

    #[test]
    fn revisions_stay_in_the_safe_integer_range() {
        assert!(Revision::new(0).is_err());
        assert!(Revision::new(MAX_REVISION + 1).is_err());
        assert_eq!(Revision::new(MAX_REVISION).unwrap().next(), None);
        assert_eq!(Revision::FIRST.next().map(Revision::get), Some(2));
    }

    #[test]
    fn ids_refuse_text_that_could_change_meaning_on_the_wire() {
        assert!(EnterpriseId::new("en 1").is_err());
        assert!(EnterpriseId::new("").is_err());
        assert!(EnterpriseId::new("a".repeat(MAX_ID_BYTES + 1)).is_err());
        assert!(Subject::new(" padded").is_err());
        assert!(OrgName::new("x".repeat(65)).is_err());
    }
}
