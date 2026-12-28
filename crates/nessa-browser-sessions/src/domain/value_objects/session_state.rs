use super::{BrowserSessionOrigin, Lifetime, RemovalReason};
use nessa_auth_ports::domain::CredentialId;

const RENEWAL_INTERVAL_SECONDS: u64 = 60 * 60;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserSessionState {
    credential_id: CredentialId,
    lifetime: Lifetime,
    origin: BrowserSessionOrigin,
    ends_at: Option<u64>,
}

impl BrowserSessionState {
    pub fn new(
        credential_id: CredentialId,
        origin: BrowserSessionOrigin,
        now: u64,
    ) -> Option<Self> {
        Some(Self {
            lifetime: Lifetime::new(now)?,
            credential_id,
            origin,
            ends_at: None,
        })
    }

    pub fn restore(
        credential_id: CredentialId,
        origin: BrowserSessionOrigin,
        created_at: u64,
        renewed_at: u64,
        idle_expires_at: u64,
    ) -> Option<Self> {
        Some(Self {
            lifetime: Lifetime::restore(created_at, renewed_at, idle_expires_at)?,
            credential_id,
            origin,
            ends_at: None,
        })
    }

    pub fn ending_at(self, ends_at: Option<u64>) -> Self {
        Self { ends_at, ..self }
    }

    pub fn ends_at(&self) -> Option<u64> {
        self.ends_at
    }

    pub fn renewed_for_check(&self, now: u64) -> Option<Self> {
        if !self.is_active_at(now) {
            return None;
        }
        if now.saturating_sub(self.renewed_at()) < RENEWAL_INTERVAL_SECONDS {
            return Some(self.clone());
        }
        let lifetime = self.lifetime.renew(now)?;
        Some(Self {
            credential_id: self.credential_id.clone(),
            origin: self.origin.clone(),
            lifetime,
            ends_at: self.ends_at,
        })
    }

    pub fn is_active_at(&self, now: u64) -> bool {
        self.lifetime.is_active_at(now) && self.ends_at.is_none_or(|end| now < end)
    }

    pub fn is_plausible_at(&self, now: u64) -> bool {
        self.lifetime.is_plausible_at(now)
    }

    pub fn expiration_reason(&self, now: u64) -> Option<RemovalReason> {
        if self.is_active_at(now) {
            None
        } else if self.ends_at.is_some_and(|end| now >= end) {
            Some(RemovalReason::CredentialExpired)
        } else {
            Some(RemovalReason::IdleExpired)
        }
    }

    pub fn credential_id(&self) -> &CredentialId {
        &self.credential_id
    }

    pub fn origin(&self) -> &str {
        self.origin.as_str()
    }

    pub fn created_at(&self) -> u64 {
        self.lifetime.created_at()
    }

    pub fn renewed_at(&self) -> u64 {
        self.lifetime.renewed_at()
    }

    pub fn idle_expires_at(&self) -> u64 {
        self.lifetime.idle_expires_at()
    }

    pub fn cookie_expires_at(&self) -> u64 {
        self.ends_at.map_or(self.idle_expires_at(), |end| {
            end.min(self.idle_expires_at())
        })
    }
}
