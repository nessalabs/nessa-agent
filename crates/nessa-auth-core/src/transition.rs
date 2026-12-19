//! Evidence of one credential lifecycle change: what it targeted, what it looked
//! like before and after, why it happened, and who caused it.
//!
//! No clock, serde, or persistence here: `at` is the command's own time in Unix
//! seconds.
use crate::error::DomainError;
use crate::identifiers::{CredentialId, PrincipalId};

/// The fields of a credential that a lifecycle transition can change.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct CredentialLifecycle {
    /// Inclusive start of validity, in Unix seconds.
    pub issued_at: u64,
    /// Exclusive end of validity, in Unix seconds.
    pub expires_at: Option<u64>,
    /// Recorded revocation time, or None while still unrevoked.
    pub revoked_at: Option<u64>,
}

impl CredentialLifecycle {
    /// Validate and build an unrevoked credential lifecycle.
    ///
    /// Returns [`DomainError::InvalidCredentialLifetime`] if `expires_at` is
    /// present and not strictly after `issued_at`.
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

    /// Check `now` (Unix seconds) against issuance, exclusive expiry, and revocation.
    /// Any recorded revocation denies use, even when `now` precedes that record.
    pub fn is_valid_at(&self, now: u64) -> bool {
        self.revoked_at.is_none()
            && self.issued_at <= now
            && self.expires_at.is_none_or(|expiry| now < expiry)
    }

    /// Keep the first recorded revocation; refuse one before issuance.
    /// Returns whether the record changed.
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

    /// Retire this lifecycle automatically at the later of `at` and `issued_at`.
    /// Already-revoked lifecycles are unchanged and return `None`.
    pub fn record_supersession(&mut self, at: u64) -> Option<u64> {
        if self.revoked_at.is_some() {
            return None;
        }
        let revoked_at = at.max(self.issued_at);
        self.revoked_at = Some(revoked_at);
        Some(revoked_at)
    }
}

/// Which command created a credential.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum IssuanceCause {
    /// First owner credential of a fresh registry, written offline.
    Bootstrap,
    /// `credential.issue` by an authenticated admin.
    AdminIssue,
    /// Owner-approved app credential; not an ordinary Product session.
    AppIssue,
    /// Outbound webhook registration; never a product session.
    WebhookIssue,
    /// Exact approved native device enrollment published after receiver staging.
    DevicePairing,
    /// Offline provisioning of a distinct surface credential.
    SurfaceProvision,
    /// Offline replacement of the owner credential.
    OwnerRecovery,
    WindowIssue,
    /// First sign-in of an identity-provider member on a hosted gateway.
    ExternalSignIn,
}

/// Which automatic command replaced a credential.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Supersession {
    /// A surface was re-provisioned and its earlier credential retired.
    Provision,
    /// The owner recovered and the earlier owner credential was displaced.
    OwnerRecovery,
    /// The owner issued an installed app a new credential, which ends the
    /// one it held: an app holds at most one.
    AppReissue,
}

/// Why a credential stopped being valid.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum RevocationCauseCore<C> {
    /// `credential.revoke` naming this credential deliberately.
    Explicit,
    /// Replaced automatically by `by` as part of the named command.
    Superseded { by: C, kind: Supersession },
}

/// Concrete revocation cause carrying [`CredentialId`].
pub type RevocationCause = RevocationCauseCore<CredentialId>;

/// Lifecycle cause of a transition. Expiry is not a cause: nothing happens at
/// expiry, and the expiry instant is already part of the issuance evidence.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum TransitionCauseCore<C> {
    Issued(IssuanceCause),
    Revoked(RevocationCauseCore<C>),
}

/// Concrete transition cause carrying [`CredentialId`].
pub type TransitionCause = TransitionCauseCore<CredentialId>;

/// Who caused a transition. Automatic revocations carry the initiator of the
/// command that triggered them; the cause says that they were automatic.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum InitiatorCore<P> {
    /// Verified principal that issued the command.
    Principal(P),
    /// The operating-system owner running an offline command under the registry
    /// lock. There is no authenticated principal to name.
    LocalOperator,
}

/// Concrete initiator carrying [`PrincipalId`].
pub type Initiator = InitiatorCore<PrincipalId>;

/// One validated lifecycle change of one credential.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CredentialTransitionCore<C, P> {
    credential_id: C,
    before: Option<CredentialLifecycle>,
    after: CredentialLifecycle,
    cause: TransitionCauseCore<C>,
    initiator: InitiatorCore<P>,
    at: u64,
}

/// Concrete credential transition carrying [`CredentialId`] and [`PrincipalId`].
pub type CredentialTransition = CredentialTransitionCore<CredentialId, PrincipalId>;

impl<C: PartialEq, P> CredentialTransitionCore<C, P> {
    /// Assemble a transition and check that its shape matches its cause.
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

    /// Credential this transition changed.
    pub fn credential_id(&self) -> &C {
        &self.credential_id
    }
    /// Lifecycle before the change; None for issuance.
    pub fn before(&self) -> Option<&CredentialLifecycle> {
        self.before.as_ref()
    }
    /// Lifecycle after the change.
    pub fn after(&self) -> &CredentialLifecycle {
        &self.after
    }
    /// Why the change happened.
    pub fn cause(&self) -> &TransitionCauseCore<C> {
        &self.cause
    }
    /// Who caused it.
    pub fn initiator(&self) -> &InitiatorCore<P> {
        &self.initiator
    }
    /// The command's own time in Unix seconds, not an observation time.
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
