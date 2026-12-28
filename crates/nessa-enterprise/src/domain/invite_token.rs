use super::caller_proof::{AuthorityAddress, Digest};
use super::values::{EnterpriseId, EnterpriseName, InviteId, Milliseconds, OrgName};
use super::view::PinnedKeys;
use nessa_auth::{domain::DomainError, domain::OrganizationId};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use sha2::{Digest as _, Sha256};
use std::fmt;

pub const INVITE_REF_DOMAIN: &[u8] = b"nessa-invite-ref/v1";
pub const INVITE_FINGERPRINT_DOMAIN: &[u8] = b"nessa-invite-fingerprint/v1";
pub const INVITE_REF_BYTES: usize = 16;
pub const INVITE_REF_CHARS: usize = 26;
pub const FINGERPRINT_BYTES: usize = 10;
pub const FINGERPRINT_CHARS: usize = 19;
pub const MAX_AUTHORITY_TLS_ROOTS: usize = 2;

const CROCKFORD: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

fn invalid<T>(field: &'static str, reason: &'static str) -> Result<T, DomainError> {
    Err(DomainError::InvalidValue { field, reason })
}

fn crockford_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity((bytes.len() * 8).div_ceil(5));
    let mut acc: u16 = 0;
    let mut bits: u8 = 0;
    for &byte in bytes {
        acc = (acc << 8) | u16::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            let idx = ((acc >> bits) & 0x1f) as usize;
            out.push(CROCKFORD[idx] as char);
        }
    }
    if bits > 0 {
        let idx = ((acc << (5 - bits)) & 0x1f) as usize;
        out.push(CROCKFORD[idx] as char);
    }
    out
}

fn crockford_value(byte: u8) -> Option<u8> {
    CROCKFORD
        .iter()
        .position(|&candidate| candidate == byte)
        .and_then(|idx| u8::try_from(idx).ok())
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct InviteRef(String);

impl InviteRef {
    pub fn of(invite: &InviteId) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(INVITE_REF_DOMAIN);
        hasher.update(invite.as_str().as_bytes());
        let hash = hasher.finalize();
        Self(crockford_encode(&hash[..INVITE_REF_BYTES]))
    }

    pub fn parse(text: impl Into<String>) -> Result<Self, DomainError> {
        let text = text.into();
        let bytes = text.as_bytes();
        if bytes.len() != INVITE_REF_CHARS {
            return invalid("invite_ref", "must be 26 Crockford base32 characters");
        }
        let mut last = 0u8;
        for &byte in bytes {
            let Some(val) = crockford_value(byte) else {
                return invalid("invite_ref", "must use uppercase Crockford base32");
            };
            last = val;
        }
        if last & 0x03 != 0 {
            return invalid("invite_ref", "non-canonical trailing bits");
        }
        Ok(Self(text))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for InviteRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Fingerprint(String);

impl Fingerprint {
    pub fn parse(text: impl Into<String>) -> Result<Self, DomainError> {
        let text = text.into();
        let bytes = text.as_bytes();
        if bytes.len() != FINGERPRINT_CHARS {
            return invalid(
                "fingerprint",
                "must be four groups of four Crockford base32 characters",
            );
        }
        for (idx, &byte) in bytes.iter().enumerate() {
            if matches!(idx, 4 | 9 | 14) {
                if byte != b'-' {
                    return invalid("fingerprint", "must separate groups with hyphens");
                }
            } else if crockford_value(byte).is_none() {
                return invalid("fingerprint", "must use uppercase Crockford base32");
            }
        }
        Ok(Self(text))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthorityTlsRoots(Vec<Digest>);

impl AuthorityTlsRoots {
    pub fn single(root: Digest) -> Self {
        Self(vec![root])
    }

    pub fn new(roots: Vec<Digest>) -> Result<Self, DomainError> {
        if roots.is_empty() || roots.len() > MAX_AUTHORITY_TLS_ROOTS {
            return invalid("authority_tls_roots", "must hold 1 or 2 TLS root hashes");
        }
        if roots.len() == 2 && roots[0] == roots[1] {
            return invalid("authority_tls_roots", "TLS root hashes must be distinct");
        }
        Ok(Self(roots))
    }

    pub fn as_slice(&self) -> &[Digest] {
        &self.0
    }

    pub fn contains(&self, root: &Digest) -> bool {
        self.0.contains(root)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InviteToken {
    pub enterprise: EnterpriseId,
    pub enterprise_name: EnterpriseName,
    pub invite: InviteId,
    pub organization_name: OrgName,
    pub expires_at_ms: Milliseconds,
    pub issued_at_ms: Milliseconds,
    pub authority: AuthorityAddress,
    pub view_key: DeviceKey,
}

impl InviteToken {
    pub fn pins(&self, organization: OrganizationId) -> PinnedKeys {
        PinnedKeys::new(self.enterprise.clone(), organization, [self.view_key])
    }

    pub fn invite_ref(&self) -> InviteRef {
        InviteRef::of(&self.invite)
    }

    pub fn fingerprint(&self) -> Fingerprint {
        let mut hasher = Sha256::new();
        hasher.update(INVITE_FINGERPRINT_DOMAIN);
        hasher.update(self.enterprise.as_str().as_bytes());
        hasher.update(self.view_key.bytes());
        hasher.update(self.authority.tls_root_sha256());
        let hash = hasher.finalize();
        let raw = crockford_encode(&hash[..FINGERPRINT_BYTES]);
        Fingerprint(format!(
            "{}-{}-{}-{}",
            &raw[0..4],
            &raw[4..8],
            &raw[8..12],
            &raw[12..16]
        ))
    }
}
