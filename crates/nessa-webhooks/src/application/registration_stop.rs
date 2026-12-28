use super::OutboxError;
use crate::domain::{ExpiryObserver, StopObservation, StopReason};
use nessa_auth_ports::{
    application::{
        ports::{AccessAdmission, AccessError, Clock},
        revocation::{CredentialRevocation, RevocationRecord},
    },
    domain::CredentialId,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum StopFact {
    Revoked(RevocationRecord),
    Expired {
        observed_by: ExpiryObserver,
        at_ms: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegistrationStop {
    fact: StopFact,
    observation: StopObservation,
}
impl RegistrationStop {
    pub fn revoked(fact: &CredentialRevocation, observed_at_ms: u64) -> Self {
        Self::restore_revocation(fact.retained_record().clone(), observed_at_ms)
    }
    pub(crate) fn restore_revocation(record: RevocationRecord, observed_at_ms: u64) -> Self {
        let transition = record.transition();
        let cause = record.cause();
        let at_ms = observed_at_ms;
        let observation = StopObservation::new(
            StopReason::Revoked {
                initiator: transition.initiator().clone(),
                cause: cause.clone(),
            },
            at_ms,
        );
        Self {
            fact: StopFact::Revoked(record),
            observation,
        }
    }
    pub fn expired(observed_by: ExpiryObserver, at_ms: u64) -> Self {
        let observation = StopObservation::new(
            StopReason::Expired {
                observed_by: observed_by.clone(),
            },
            at_ms,
        );
        Self {
            fact: StopFact::Expired { observed_by, at_ms },
            observation,
        }
    }
    pub fn observation(&self) -> &StopObservation {
        &self.observation
    }
    pub(crate) fn fact(&self) -> &StopFact {
        &self.fact
    }
    pub(crate) fn matches_credential(&self, credential: &CredentialId) -> bool {
        match &self.fact {
            StopFact::Revoked(record) => record.transition().credential_id() == credential,
            StopFact::Expired { .. } => true,
        }
    }
    pub(crate) fn matches_registration(
        &self,
        credential: &CredentialId,
        issued_at_ms: u64,
    ) -> bool {
        self.matches_credential(credential)
            && match &self.fact {
                StopFact::Revoked(record) => {
                    record.transition().after().issued_at == issued_at_ms / 1000
                }
                StopFact::Expired { .. } => true,
            }
    }
}

#[async_trait::async_trait]
pub trait RegistrationStops: Send + Sync {
    async fn stop_credential(
        &self,
        credential: CredentialId,
        stop: RegistrationStop,
    ) -> Result<(), OutboxError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopFailure {
    Access(AccessError),
    Store(OutboxError),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopObservationResult {
    NoStopObserved,
    StopAcknowledged,
}

pub struct ObserveRegistrationStop<'a> {
    pub credentials: &'a dyn AccessAdmission,
    pub stops: &'a dyn RegistrationStops,
    pub clock: &'a dyn Clock,
}
impl ObserveRegistrationStop<'_> {
    pub async fn execute(
        &self,
        credential: &CredentialId,
        reader: ExpiryObserver,
    ) -> Result<StopObservationResult, StopFailure> {
        let held = self
            .credentials
            .hold(credential)
            .await
            .map_err(StopFailure::Access)?;
        if held.snapshot.credential.id() != credential {
            return Err(StopFailure::Access(AccessError::IdentityMismatch));
        }
        let now_ms = self.clock.unix_milliseconds();
        let stop = if let Some(fact) = held
            .snapshot
            .revocation_fact()
            .map_err(StopFailure::Access)?
        {
            RegistrationStop::revoked(fact, now_ms)
        } else if held
            .snapshot
            .credential
            .expires_at()
            .is_some_and(|at| now_ms / 1000 >= at)
        {
            RegistrationStop::expired(reader, now_ms)
        } else {
            return Ok(StopObservationResult::NoStopObserved);
        };
        let outcome = self.stops.stop_credential(credential.clone(), stop).await;
        drop(held);
        outcome.map_err(StopFailure::Store)?;
        Ok(StopObservationResult::StopAcknowledged)
    }
}
