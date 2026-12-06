use super::TokenMaterial;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RefreshClaim {
    pub epoch: u64,
    pub generation: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CredentialState {
    Ready,
    NeedsConsent,
    NotRequired,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConnectorGrant {
    pub resource: String,
    pub issuer: String,
    pub token_endpoint: String,
    pub revocation_endpoint: Option<String>,
    pub client_id: String,
    pub account: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConnectorRow {
    pub grant: Option<ConnectorGrant>,
    pub material: Option<TokenMaterial>,
    pub expires_at_ms: Option<u64>,
    pub claim: Option<RefreshClaim>,
    pub state: CredentialState,
    pub floor: u64,
}

#[derive(Clone, Eq, PartialEq)]
pub enum RefreshOutcome {
    Rotated {
        access_token: String,
        refresh_token: Option<String>,
        expires_at_ms: Option<u64>,
    },
    NotSent,
    Refused,
    Lost,
}

impl std::fmt::Debug for RefreshOutcome {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rotated { expires_at_ms, .. } => formatter
                .debug_struct("Rotated")
                .field("expires_at_ms", expires_at_ms)
                .finish_non_exhaustive(),
            Self::NotSent => formatter.write_str("NotSent"),
            Self::Refused => formatter.write_str("Refused"),
            Self::Lost => formatter.write_str("Lost"),
        }
    }
}

impl ConnectorRow {
    pub fn not_required(previous: Option<&ConnectorRow>) -> Self {
        Self {
            grant: None,
            material: None,
            expires_at_ms: None,
            claim: None,
            state: CredentialState::NotRequired,
            floor: previous.map_or(0, ConnectorRow::issued),
        }
    }

    pub fn unreadable(revision: u64) -> Self {
        Self {
            grant: None,
            material: None,
            expires_at_ms: None,
            claim: None,
            state: CredentialState::NeedsConsent,
            floor: revision,
        }
    }

    pub fn retired(&self) -> Self {
        Self {
            grant: None,
            material: None,
            expires_at_ms: None,
            claim: None,
            state: CredentialState::NeedsConsent,
            floor: self.issued(),
        }
    }

    pub fn needs_consent(&self) -> Self {
        Self {
            claim: None,
            state: CredentialState::NeedsConsent,
            ..self.clone()
        }
    }

    pub fn issued(&self) -> u64 {
        self.generation().unwrap_or(0).max(self.floor)
    }

    pub fn holds_material(&self) -> bool {
        self.material.is_some()
    }

    pub fn stuck(&self, now_ms: u64) -> bool {
        self.state == CredentialState::Ready
            && self.claim.is_none()
            && !self.usable(now_ms, 0)
            && self.claim(0).is_none()
    }

    pub fn consented(
        previous: Option<&ConnectorRow>,
        grant: ConnectorGrant,
        access_token: String,
        refresh_token: Option<String>,
        expires_at_ms: Option<u64>,
    ) -> Self {
        let issued = previous.map_or(0, ConnectorRow::issued);
        let generation = issued + 1;
        Self {
            grant: Some(grant),
            material: Some(TokenMaterial {
                access_token,
                refresh_token,
                generation,
            }),
            expires_at_ms,
            claim: None,
            state: CredentialState::Ready,
            floor: issued,
        }
    }

    pub fn generation(&self) -> Option<u64> {
        self.material.as_ref().map(|material| material.generation)
    }

    pub fn usable(&self, now_ms: u64, skew_ms: u64) -> bool {
        self.state == CredentialState::Ready
            && self.claim.is_none()
            && self.material.is_some()
            && self
                .expires_at_ms
                .is_none_or(|expires| now_ms.saturating_add(skew_ms) < expires)
    }

    pub fn claim(&self, epoch: u64) -> Option<Self> {
        let material = self.material.as_ref()?;
        let refreshable = self.state == CredentialState::Ready
            && self.claim.is_none()
            && material.refresh_token.is_some()
            && self.grant.is_some();
        refreshable.then(|| Self {
            claim: Some(RefreshClaim {
                epoch,
                generation: material.generation,
            }),
            ..self.clone()
        })
    }

    pub fn orphaned_claim(&self) -> Option<Self> {
        self.claim.map(|_| Self {
            claim: None,
            state: CredentialState::NeedsConsent,
            ..self.clone()
        })
    }

    pub fn publish(&self, claim: RefreshClaim, outcome: RefreshOutcome) -> Option<Self> {
        if self.claim != Some(claim) {
            return None;
        }
        let material = self.material.as_ref()?;
        Some(match outcome {
            RefreshOutcome::Rotated {
                access_token,
                refresh_token,
                expires_at_ms,
            } => Self {
                material: Some(TokenMaterial {
                    access_token,
                    refresh_token: refresh_token.or_else(|| material.refresh_token.clone()),
                    generation: material.generation + 1,
                }),
                expires_at_ms,
                claim: None,
                state: CredentialState::Ready,
                grant: self.grant.clone(),
                floor: self.floor,
            },
            RefreshOutcome::NotSent => Self {
                claim: None,
                ..self.clone()
            },
            RefreshOutcome::Refused | RefreshOutcome::Lost => Self {
                claim: None,
                state: CredentialState::NeedsConsent,
                ..self.clone()
            },
        })
    }
}
