use crate::error::DomainError;
use crate::identifiers::{CredentialId, PrincipalId};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct CredentialLifecycle {
    pub issued_at: u64,
    pub expires_at: Option<u64>,
    pub revoked_at: Option<u64>,
}

impl CredentialLifecycle {
    pub fn new(issued_at: u64, expires_at: Option<u64>) -> Result<Self, DomainError> {
        if let Some(expiry) = expires_at.filter(|expiry| *expiry <= issued_at) {
            return Err(DomainError::InvalidCredentialLifetime {
                issued_at,
                expires_at: expiry,
            });
        }
        Ok(Self {
            issued_at,
            expires_at,
            revoked_at: None,
        })
    }

    pub fn is_valid_at(&self, now: u64) -> bool {
        self.revoked_at.is_none()
            && self.issued_at <= now
            && self.expires_at.is_none_or(|expiry| now < expiry)
    }

    pub fn record_revocation(&mut self, revoked_at: u64) -> Result<bool, DomainError> {
        if self.revoked_at.is_some() {
            return Ok(false);
        }
        if revoked_at < self.issued_at {
            return Err(DomainError::RevokedBeforeIssued {
                issued_at: self.issued_at,
                revoked_at,
            });
        }
        self.revoked_at = Some(revoked_at);
        Ok(true)
    }

    pub fn record_supersession(&mut self, at: u64) -> Option<u64> {
        if self.revoked_at.is_some() {
            return None;
        }
        let revoked_at = at.max(self.issued_at);
        self.revoked_at = Some(revoked_at);
        Some(revoked_at)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum IssuanceCause {
    Bootstrap,
    AdminIssue,
    AppIssue,
    WebhookIssue,
    DevicePairing,
    SurfaceProvision,
    OwnerRecovery,
    WindowIssue,
    ExternalSignIn,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Supersession {
    Provision,
    OwnerRecovery,
    AppReissue,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum RevocationCauseCore<C> {
    Explicit,
    Superseded { by: C, kind: Supersession },
}

pub type RevocationCause = RevocationCauseCore<CredentialId>;

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum TransitionCauseCore<C> {
    Issued(IssuanceCause),
    Revoked(RevocationCauseCore<C>),
}

pub type TransitionCause = TransitionCauseCore<CredentialId>;

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum InitiatorCore<P> {
    Principal(P),
    LocalOperator,
}

pub type Initiator = InitiatorCore<PrincipalId>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CredentialTransitionCore<C, P> {
    credential_id: C,
    before: Option<CredentialLifecycle>,
    after: CredentialLifecycle,
    cause: TransitionCauseCore<C>,
    initiator: InitiatorCore<P>,
    at: u64,
}

pub type CredentialTransition = CredentialTransitionCore<CredentialId, PrincipalId>;

impl<C: PartialEq, P> CredentialTransitionCore<C, P> {
    pub fn new(
        credential_id: C,
        before: Option<CredentialLifecycle>,
        after: CredentialLifecycle,
        cause: TransitionCauseCore<C>,
        initiator: InitiatorCore<P>,
        at: u64,
    ) -> Result<Self, DomainError> {
        let invalid = |reason| Err(DomainError::InvalidTransition { reason });
        match &cause {
            TransitionCauseCore::Issued(_) => {
                if before.is_some() || after.revoked_at.is_some() || at != after.issued_at {
                    return invalid("issuance has no prior state and is not revoked");
                }
            }
            TransitionCauseCore::Revoked(revocation) => {
                let Some(prior) = before else {
                    return invalid("revocation needs a prior state");
                };
                let Some(revoked_at) = after.revoked_at else {
                    return invalid("revocation must record a revocation time");
                };
                if prior.revoked_at.is_some()
                    || prior.issued_at != after.issued_at
                    || prior.expires_at != after.expires_at
                    || revoked_at < after.issued_at
                {
                    return invalid("revocation changes only the revocation time");
                }
                match revocation {
                    RevocationCauseCore::Explicit if at != revoked_at => {
                        return invalid("explicit revocation is recorded at its requested time");
                    }
                    RevocationCauseCore::Superseded { by, .. } if by == &credential_id => {
                        return invalid("a credential cannot supersede itself");
                    }
                    RevocationCauseCore::Superseded { .. }
                        if revoked_at != at.max(after.issued_at) =>
                    {
                        return invalid(
                            "supersession is recorded at the later of command and issuance",
                        );
                    }
                    _ => {}
                }
            }
        }
        Ok(Self {
            credential_id,
            before,
            after,
            cause,
            initiator,
            at,
        })
    }

    pub fn credential_id(&self) -> &C {
        &self.credential_id
    }
    pub fn before(&self) -> Option<&CredentialLifecycle> {
        self.before.as_ref()
    }
    pub fn after(&self) -> &CredentialLifecycle {
        &self.after
    }
    pub fn cause(&self) -> &TransitionCauseCore<C> {
        &self.cause
    }
    pub fn initiator(&self) -> &InitiatorCore<P> {
        &self.initiator
    }
    pub fn at(&self) -> u64 {
        self.at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(value: &str) -> CredentialId {
        CredentialId::new(value).unwrap()
    }
    fn live() -> CredentialLifecycle {
        CredentialLifecycle {
            issued_at: 100,
            expires_at: Some(200),
            revoked_at: None,
        }
    }
    fn revoked(at: u64) -> CredentialLifecycle {
        CredentialLifecycle {
            revoked_at: Some(at),
            ..live()
        }
    }

    #[test]
    fn issuance_needs_no_prior_state_and_matches_its_instant() {
        let cause = TransitionCause::Issued(IssuanceCause::AdminIssue);
        assert!(CredentialTransition::new(
            id("c"),
            None,
            live(),
            cause.clone(),
            Initiator::LocalOperator,
            100
        )
        .is_ok());
        assert!(CredentialTransition::new(
            id("c"),
            Some(live()),
            live(),
            cause.clone(),
            Initiator::LocalOperator,
            100
        )
        .is_err());
        assert!(CredentialTransition::new(
            id("c"),
            None,
            live(),
            cause,
            Initiator::LocalOperator,
            99
        )
        .is_err());
    }

    #[test]
    fn revocation_changes_only_the_revocation_time() {
        let explicit = TransitionCause::Revoked(RevocationCause::Explicit);
        let operator = Initiator::LocalOperator;
        assert!(CredentialTransition::new(
            id("c"),
            Some(live()),
            revoked(150),
            explicit.clone(),
            operator.clone(),
            150
        )
        .is_ok());
        assert!(CredentialTransition::new(
            id("c"),
            None,
            revoked(150),
            explicit.clone(),
            operator.clone(),
            150
        )
        .is_err());
        assert!(CredentialTransition::new(
            id("c"),
            Some(revoked(120)),
            revoked(150),
            explicit.clone(),
            operator.clone(),
            150
        )
        .is_err());
        assert!(CredentialTransition::new(
            id("c"),
            Some(live()),
            revoked(150),
            explicit.clone(),
            operator.clone(),
            151
        )
        .is_err());
        assert!(CredentialTransition::new(
            id("c"),
            Some(live()),
            revoked(99),
            explicit,
            operator,
            99
        )
        .is_err());
    }

    #[test]
    fn supersession_is_clamped_forward_and_never_by_itself() {
        let by = |value: &str| {
            TransitionCause::Revoked(RevocationCause::Superseded {
                by: id(value),
                kind: Supersession::Provision,
            })
        };
        let operator = Initiator::LocalOperator;
        assert!(CredentialTransition::new(
            id("c"),
            Some(live()),
            revoked(100),
            by("d"),
            operator.clone(),
            50
        )
        .is_ok());
        assert!(CredentialTransition::new(
            id("c"),
            Some(live()),
            revoked(50),
            by("d"),
            operator.clone(),
            50
        )
        .is_err());
        assert!(CredentialTransition::new(
            id("c"),
            Some(live()),
            revoked(150),
            by("c"),
            operator,
            150
        )
        .is_err());
    }
}
