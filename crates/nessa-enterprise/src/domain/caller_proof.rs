use nessa_types::http_origin::HttpOrigin;

use super::Milliseconds;
use nessa_auth::domain::org_statement::CALL_CLAIM_BYTES;
use nessa_auth::domain::OrganizationId;

pub const DIGEST_BYTES: usize = 32;
pub const NONCE_BYTES: usize = 16;

const _: () = assert!(DIGEST_BYTES == CALL_CLAIM_BYTES);

pub type Digest = [u8; DIGEST_BYTES];
pub type Nonce = [u8; NONCE_BYTES];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthorityAddress {
    origin: HttpOrigin,
    tls_root_sha256: Digest,
}

impl AuthorityAddress {
    pub const fn new(origin: HttpOrigin, tls_root_sha256: Digest) -> Self {
        Self {
            origin,
            tls_root_sha256,
        }
    }

    pub const fn origin(&self) -> &HttpOrigin {
        &self.origin
    }

    pub const fn tls_root_sha256(&self) -> &Digest {
        &self.tls_root_sha256
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Observed {
    pub channel: Digest,
    pub audience: HttpOrigin,
    pub request: Digest,
    pub intent: Option<Digest>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CallerProof {
    channel: Digest,
    audience: HttpOrigin,
    organization: OrganizationId,
    request: Digest,
    issued_at_ms: Milliseconds,
    nonce: Nonce,
    intent: Option<Digest>,
}

impl CallerProof {
    pub fn expected(
        observed: Observed,
        organization: OrganizationId,
        issued_at_ms: Milliseconds,
        nonce: Nonce,
    ) -> Self {
        Self {
            channel: observed.channel,
            audience: observed.audience,
            organization,
            request: observed.request,
            issued_at_ms,
            nonce,
            intent: observed.intent,
        }
    }

    pub const fn channel(&self) -> &Digest {
        &self.channel
    }

    pub const fn audience(&self) -> &HttpOrigin {
        &self.audience
    }

    pub const fn organization(&self) -> &OrganizationId {
        &self.organization
    }

    pub const fn request(&self) -> &Digest {
        &self.request
    }

    pub const fn issued_at_ms(&self) -> Milliseconds {
        self.issued_at_ms
    }

    pub const fn nonce(&self) -> &Nonce {
        &self.nonce
    }

    pub const fn intent(&self) -> Option<&Digest> {
        self.intent.as_ref()
    }
}
