use super::cleanup::SettleCleanup;
use super::receivers::PairingReceivers;
use nessa_auth_pairing::{
    application::pairing::{
        AuthorizePairing, OwnerDecision, PairingAdmission, PairingStore, PairingStoreError,
    },
    domain::pairing::{
        validate_pairing_collection, ConsentClass, ConsentIntent, ConsentIntentId, InvitationId,
        PairingError, PairingPolicy, PairingRecord,
    },
};
use nessa_auth_ports::{
    application::{
        ports::{AccessError, Clock},
        session::AuthenticatedSession,
    },
    domain::Resource,
};
use std::{collections::HashSet, sync::Arc};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerError {
    Authorization(AccessError),
    Enrollment(PairingStoreError),
    Domain(PairingError),
    Entropy,
}
pub type Holds<'a> = &'a (dyn Fn() -> bool + Send + Sync);
pub struct PreparedInvitation {
    record: PairingRecord,
    admission: PairingAdmission,
}
impl PreparedInvitation {
    pub fn record(&self) -> &PairingRecord {
        &self.record
    }
}
pub struct PairingOwner<'a> {
    pub authorization: AuthorizePairing<'a>,
    pub enrollments: &'a Arc<dyn PairingStore>,
    pub receivers: &'a dyn PairingReceivers,
    pub gateway: &'a Resource,
    pub policy: PairingPolicy,
    pub clock: &'a dyn Clock,
}
impl PairingOwner<'_> {
    pub async fn prepare(
        &self,
        session: &AuthenticatedSession,
        id: InvitationId,
        consent: ConsentIntentId,
        class: ConsentClass,
        same_person: bool,
    ) -> Result<PreparedInvitation, OwnerError> {
        let context = session.context();
        let intent = ConsentIntent::new(
            consent,
            1,
            context.audience_id().clone(),
            context.principal_id().clone(),
            context.membership_id().clone(),
            self.gateway.clone(),
            class,
        )
        .and_then(|intent| intent.with_same_person(same_person))
        .map_err(OwnerError::Domain)?;
        self.authorization
            .execute(session, &intent, self.gateway)
            .await
            .map_err(OwnerError::Authorization)?;
        if intent.same_person() {
            self.enrollments
                .validate_same_person_owner(&intent)
                .map_err(OwnerError::Enrollment)?;
        }
        for record in self
            .enrollments
            .pending_pairings()
            .map_err(OwnerError::Enrollment)?
        {
            if record.intent().resource() == self.gateway {
                self.expire(record.id()).await?;
            }
        }
        let admission = self
            .authorization
            .execute(session, &intent, self.gateway)
            .await
            .map_err(OwnerError::Authorization)?;
        let record = PairingRecord::new(id, intent, self.clock.unix_milliseconds(), self.policy)
            .map_err(OwnerError::Domain)?;
        let mut records = self
            .enrollments
            .pending_pairings()
            .map_err(OwnerError::Enrollment)?
            .into_vec();
        records.push(record.clone());
        validate_pairing_collection(&records).map_err(OwnerError::Domain)?;
        Ok(PreparedInvitation { record, admission })
    }
    pub async fn create(&self, prepared: PreparedInvitation) -> Result<PairingRecord, OwnerError> {
        self.enrollments
            .create_pairing(&prepared.record, &prepared.admission, self.clock)
            .await
            .map_err(OwnerError::Enrollment)
    }
    pub async fn pending(
        &self,
        session: &AuthenticatedSession,
    ) -> Result<Box<[PairingRecord]>, OwnerError> {
        let records = self
            .enrollments
            .pending_pairings()
            .map_err(OwnerError::Enrollment)?;
        let context = session.context();
        let belongs_to_owner = |record: &PairingRecord| {
            record.intent().matches_owner(
                context.principal_id(),
                context.membership_id(),
                context.audience_id(),
                context.organization_id(),
                self.gateway,
            )
        };
        let mut admitted = HashSet::new();
        for record in records.into_vec().into_iter().filter(belongs_to_owner) {
            admitted.insert(self.status(session, record.id()).await?.id());
        }
        let current = self
            .enrollments
            .pending_pairings()
            .map_err(OwnerError::Enrollment)?;
        current
            .into_vec()
            .into_iter()
            .filter(belongs_to_owner)
            .map(|record| {
                if admitted.contains(&record.id()) {
                    Ok(record)
                } else {
                    Err(OwnerError::Enrollment(PairingStoreError::StaleRevision))
                }
            })
            .collect()
    }
    pub async fn status(
        &self,
        session: &AuthenticatedSession,
        id: InvitationId,
    ) -> Result<PairingRecord, OwnerError> {
        self.admit(session, id).await?;
        self.expire(id).await
    }
    pub async fn decide(
        &self,
        session: &AuthenticatedSession,
        id: InvitationId,
        decision: OwnerDecision,
    ) -> Result<PairingRecord, OwnerError> {
        self.decide_while(session, id, decision, &|| true).await
    }
    pub(super) async fn decide_while(
        &self,
        session: &AuthenticatedSession,
        id: InvitationId,
        decision: OwnerDecision,
        holds: Holds<'_>,
    ) -> Result<PairingRecord, OwnerError> {
        self.admit(session, id).await?;
        self.expire(id).await?;
        let admission = self.admit(session, id).await?;
        if !holds() {
            return Err(OwnerError::Authorization(AccessError::Denied));
        }
        self.enrollments
            .decide_pairing(id, decision, &admission, self.clock)
            .await
            .map_err(OwnerError::Enrollment)
    }
    pub(super) async fn admit(
        &self,
        session: &AuthenticatedSession,
        id: InvitationId,
    ) -> Result<PairingAdmission, OwnerError> {
        let record = self
            .enrollments
            .read_pairing(id)
            .map_err(OwnerError::Enrollment)?;
        self.authorization
            .execute(session, record.intent(), self.gateway)
            .await
            .map_err(OwnerError::Authorization)
    }
    pub(super) async fn expire(&self, id: InvitationId) -> Result<PairingRecord, OwnerError> {
        let record = self
            .enrollments
            .expire_pairing_if_due(id, self.clock)
            .map_err(OwnerError::Enrollment)?;
        if !record.cleanup_pending() {
            return Ok(record);
        }
        match (SettleCleanup {
            enrollments: self.enrollments,
            receivers: self.receivers,
            clock: self.clock,
        })
        .execute(id)
        .await
        {
            Ok(settled) => Ok(settled),
            Err(error) => {
                tracing::warn!(invitation = ?id, ?error, "device pairing cleanup left pending");
                self.enrollments
                    .read_pairing(id)
                    .map_err(OwnerError::Enrollment)
            }
        }
    }
}
