use crate::token_material::TokenMaterialCore;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct RefreshClaim {
    pub epoch: u64,
    pub generation: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum CredentialState {
    Ready,
    NeedsConsent,
    NotRequired,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConnectorGrantCore<Text = String> {
    pub resource: Text,
    pub issuer: Text,
    pub token_endpoint: Text,
    pub revocation_endpoint: Option<Text>,
    pub client_id: Text,
    pub account: Option<Text>,
}

pub type ConnectorGrant = ConnectorGrantCore<String>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConnectorRowCore<Text = String> {
    pub grant: Option<ConnectorGrantCore<Text>>,
    pub material: Option<TokenMaterialCore<Text>>,
    pub expires_at_ms: Option<u64>,
    pub claim: Option<RefreshClaim>,
    pub state: CredentialState,
    pub floor: u64,
}

pub type ConnectorRow = ConnectorRowCore<String>;

#[derive(Clone, Eq, PartialEq)]
pub enum RefreshOutcomeCore<Text = String> {
    Rotated {
        access_token: Text,
        refresh_token: Option<Text>,
        expires_at_ms: Option<u64>,
    },
    NotSent,
    Refused,
    Lost,
}

pub type RefreshOutcome = RefreshOutcomeCore<String>;

impl<Text> std::fmt::Debug for RefreshOutcomeCore<Text> {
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

impl<Text: Clone> ConnectorRowCore<Text> {
    pub fn not_required(previous: Option<&Self>) -> Self {
        Self {
            grant: None,
            material: None,
            expires_at_ms: None,
            claim: None,
            state: CredentialState::NotRequired,
            floor: previous.map_or(0, Self::issued),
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
        previous: Option<&Self>,
        grant: ConnectorGrantCore<Text>,
        access_token: Text,
        refresh_token: Option<Text>,
        expires_at_ms: Option<u64>,
    ) -> Self {
        let issued = previous.map_or(0, Self::issued);
        let generation = issued.saturating_add(1);
        Self {
            grant: Some(grant),
            material: Some(TokenMaterialCore {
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

    pub fn publish(&self, claim: RefreshClaim, outcome: RefreshOutcomeCore<Text>) -> Option<Self> {
        if self.claim != Some(claim) {
            return None;
        }
        let material = self.material.as_ref()?;
        Some(match outcome {
            RefreshOutcomeCore::Rotated {
                access_token,
                refresh_token,
                expires_at_ms,
            } => {
                let generation = material.generation.checked_add(1)?;
                Self {
                    material: Some(TokenMaterialCore {
                        access_token,
                        refresh_token: refresh_token.or_else(|| material.refresh_token.clone()),
                        generation,
                    }),
                    expires_at_ms,
                    claim: None,
                    state: CredentialState::Ready,
                    grant: self.grant.clone(),
                    floor: self.floor,
                }
            }
            RefreshOutcomeCore::NotSent => Self {
                claim: None,
                ..self.clone()
            },
            RefreshOutcomeCore::Refused | RefreshOutcomeCore::Lost => Self {
                claim: None,
                state: CredentialState::NeedsConsent,
                ..self.clone()
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_grant() -> ConnectorGrant {
        ConnectorGrant {
            resource: "https://mcp.example/mcp".into(),
            issuer: "https://as.example".into(),
            token_endpoint: "https://as.example/token".into(),
            revocation_endpoint: None,
            client_id: "client".into(),
            account: Some("alice@example.com".into()),
        }
    }

    #[test]
    fn consented_at_max_floor_saturates_without_overflow() {
        let prev = ConnectorRow::unreadable(u64::MAX);
        let next = ConnectorRow::consented(Some(&prev), sample_grant(), "tok".into(), None, None);
        assert_eq!(next.generation(), Some(u64::MAX));
        assert_eq!(next.issued(), u64::MAX);
    }

    #[test]
    fn publish_rotated_at_max_generation_refuses_without_overflow() {
        let mut row = ConnectorRow::consented(
            None,
            sample_grant(),
            "tok".into(),
            Some("ref".into()),
            None,
        );
        row.material.as_mut().unwrap().generation = u64::MAX;
        let claimed = row.claim(1).expect("claim succeeds");
        let claim = claimed.claim.unwrap();
        let rotated = claimed.publish(
            claim,
            RefreshOutcome::Rotated {
                access_token: "tok2".into(),
                refresh_token: None,
                expires_at_ms: None,
            },
        );
        assert!(rotated.is_none());
    }
}
