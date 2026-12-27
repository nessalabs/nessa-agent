use super::{
    credential_journal::JournalIdentity, dto::CredentialTransitionDto, ports::AccessError,
};
use crate::domain::{Credential, CredentialTransition, RevocationCause, TransitionCause};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevocationRecord {
    transition: CredentialTransition,
    journal: JournalIdentity,
}
impl RevocationRecord {
    pub fn decode(mut record: CredentialTransitionDto) -> Result<Self, AccessError> {
        let journal = JournalIdentity::take(&mut record)?;
        let transition =
            CredentialTransition::try_from(record).map_err(|_| AccessError::Unavailable)?;
        if !matches!(transition.cause(), TransitionCause::Revoked(_)) {
            return Err(AccessError::Unavailable);
        }
        Ok(Self {
            transition,
            journal,
        })
    }
    pub fn transition(&self) -> &CredentialTransition {
        &self.transition
    }
    pub fn cause(&self) -> &RevocationCause {
        match self.transition.cause() {
            TransitionCause::Revoked(cause) => cause,
            TransitionCause::Issued(_) => unreachable!("record decoding accepts revocation only"),
        }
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
    pub fn to_dto(&self) -> CredentialTransitionDto {
        CredentialTransitionDto::record(
            &self.transition,
            self.sequence(),
            self.revision(),
            self.correlation().map(str::to_owned),
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CredentialRevocation {
    record: RevocationRecord,
}
impl CredentialRevocation {
    pub fn restore(
        record: CredentialTransitionDto,
        current: &Credential,
    ) -> Result<Self, AccessError> {
        let fact = Self {
            record: RevocationRecord::decode(record)?,
        };
        if !fact.matches(current, u64::MAX) {
            return Err(AccessError::IdentityMismatch);
        }
        Ok(fact)
    }
    pub fn matches(&self, current: &Credential, revision: u64) -> bool {
        let transition = self.transition();
        self.revision() <= revision
            && transition.credential_id() == current.id()
            && transition.after().issued_at == current.issued_at()
            && transition.after().expires_at == current.expires_at()
            && transition.after().revoked_at == current.revoked_at()
    }
    pub fn retained_record(&self) -> &RevocationRecord {
        &self.record
    }
    pub fn transition(&self) -> &CredentialTransition {
        self.record.transition()
    }
    pub fn correlation(&self) -> Option<&str> {
        self.record.correlation()
    }
    pub fn sequence(&self) -> u64 {
        self.record.sequence()
    }
    pub fn revision(&self) -> u64 {
        self.record.revision()
    }
}
