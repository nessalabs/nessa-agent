use super::{
    credential_journal::JournalIdentity, dto::CredentialTransitionDto, ports::AccessError,
};
use crate::domain::{Credential, CredentialTransition, IssuanceCause, TransitionCause};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CredentialOrigin {
    transition: CredentialTransition,
    journal: JournalIdentity,
}

impl CredentialOrigin {
    pub fn restore(
        mut record: CredentialTransitionDto,
        current: &Credential,
    ) -> Result<Self, AccessError> {
        let journal = JournalIdentity::take(&mut record)?;
        let transition =
            CredentialTransition::try_from(record).map_err(|_| AccessError::Unavailable)?;
        if !matches!(transition.cause(), TransitionCause::Issued(_)) {
            return Err(AccessError::Unavailable);
        }
        if matches!(
            transition.cause(),
            TransitionCause::Issued(IssuanceCause::WebhookIssue)
        ) && (journal.correlation().is_none()
            || !matches!(
                transition.initiator(),
                crate::domain::Initiator::Principal(_)
            ))
        {
            return Err(AccessError::Unavailable);
        }
        let origin = Self {
            transition,
            journal,
        };
        if !origin.matches(current, u64::MAX) {
            return Err(AccessError::IdentityMismatch);
        }
        Ok(origin)
    }

    pub fn matches(&self, current: &Credential, revision: u64) -> bool {
        self.journal.revision() <= revision
            && self.transition.credential_id() == current.id()
            && self.transition.after().issued_at == current.issued_at()
            && self.transition.after().expires_at == current.expires_at()
    }

    pub fn transition(&self) -> &CredentialTransition {
        &self.transition
    }
    pub fn correlation(&self) -> Option<&str> {
        self.journal.correlation()
    }
    pub fn sequence(&self) -> u64 {
        self.journal.sequence()
    }
    pub fn revision(&self) -> u64 {
        self.journal.revision()
    }
    pub fn cause(&self) -> IssuanceCause {
        match self.transition.cause() {
            TransitionCause::Issued(cause) => *cause,
            TransitionCause::Revoked(_) => unreachable!("origin restoration accepts issuance only"),
        }
    }

    pub fn requires_webhook_recovery(&self) -> bool {
        match self.cause() {
            IssuanceCause::AdminIssue => true,
            IssuanceCause::Bootstrap
            | IssuanceCause::AppIssue
            | IssuanceCause::WebhookIssue
            | IssuanceCause::DevicePairing
            | IssuanceCause::SurfaceProvision
            | IssuanceCause::OwnerRecovery
            | IssuanceCause::WindowIssue
            | IssuanceCause::ExternalSignIn => false,
        }
    }
}
