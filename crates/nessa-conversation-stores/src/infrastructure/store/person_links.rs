use super::LocalConversationStore;
use crate::application::ConversationError;
use nessa_auth_pairing::{
    application::pairing::{
        PairingLinkEvidence, PairingLinkSource, PairingPersonLinks, PersonLinkError,
    },
    domain::pairing::{PairingRecord, PersonLinkCause, PersonLinkChange, PersonLinkInitiator},
};
use nessa_auth_ports::application::ports::Clock;
use nessa_data::local::rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

pub struct LocalPersonLinks {
    connection: Arc<Mutex<Connection>>,
    source: Weak<dyn PairingLinkSource>,
    clock: Arc<dyn Clock>,
    settled_until: Mutex<Option<u64>>,
}
impl LocalPersonLinks {
    pub fn open(
        path: &std::path::Path,
        source: Arc<dyn PairingLinkSource>,
        clock: Arc<dyn Clock>,
    ) -> Result<Arc<Self>, nessa_data::local::OpenError> {
        let connection = super::grant_database::open(path)?;
        Ok(Arc::new(Self {
            connection: Arc::new(Mutex::new(connection)),
            source: Arc::downgrade(&source),
            clock,
            settled_until: Mutex::new(None),
        }))
    }

    pub(super) fn settle(&self) -> Result<(), ConversationError> {
        let now = self.clock.unix_milliseconds() / 1000;
        if self.settled().is_some_and(|until| now < until) {
            return Ok(());
        }
        self.with_current(|| Ok(()))
    }

    fn settled(&self) -> MutexGuard<'_, Option<u64>> {
        self.settled_until
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn with_current<T>(
        &self,
        work: impl FnOnce() -> Result<T, ConversationError>,
    ) -> Result<T, ConversationError> {
        let source = self.source.upgrade().ok_or(ConversationError::Metadata)?;
        let mut work = Some(work);
        let mut result = None;
        source
            .with_current_links(&mut |evidence| {
                let work = work.take().ok_or(PersonLinkError::Conflict)?;
                self.reconcile(evidence)?;
                result = Some(work());
                Ok(())
            })
            .map_err(|_| ConversationError::Metadata)?;
        result.ok_or(ConversationError::Metadata)?
    }
}
impl LocalConversationStore {
    pub fn bind_person_link_source(
        &self,
        source: Arc<dyn PairingLinkSource>,
        clock: Arc<dyn Clock>,
    ) -> Result<Arc<dyn PairingPersonLinks>, ConversationError> {
        let mut slot = self
            .person_links
            .write()
            .map_err(|_| ConversationError::Metadata)?;
        if slot.is_some() {
            return Err(ConversationError::Metadata);
        }
        let links = LocalPersonLinks::open(&self.grant_path, source, clock)
            .map_err(|_| ConversationError::Metadata)?;
        *slot = Some(links.clone());
        Ok(links)
    }
}
fn unavailable(_: nessa_data::local::rusqlite::Error) -> PersonLinkError {
    PersonLinkError::Unavailable
}

impl PairingPersonLinks for LocalPersonLinks {
    fn require_absent(&self, record: &PairingRecord) -> Result<(), PersonLinkError> {
        let principal = record
            .credential_principal()
            .ok_or(PersonLinkError::Conflict)?;
        let connection = self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let found: bool = connection.query_row("SELECT EXISTS(SELECT 1 FROM person_links WHERE organization_id=?1 AND gateway_principal=?2)", params![record.intent().resource().organization_id().as_str(), principal.as_str()], |row| row.get(0)).map_err(unavailable)?;
        if found {
            Err(PersonLinkError::Conflict)
        } else {
            Ok(())
        }
    }
    fn owe(&self) {
        *self.settled() = None;
    }
    fn reconcile(&self, evidence: &[PairingLinkEvidence]) -> Result<(), PersonLinkError> {
        *self.settled() = None;
        let observed = self.clock.unix_milliseconds();
        let changes = evidence
            .iter()
            .map(|fact| {
                if fact
                    .revocation
                    .as_ref()
                    .is_some_and(|revocation| !revocation.matches(&fact.credential, u64::MAX))
                {
                    return Err(PersonLinkError::Conflict);
                }
                PersonLinkChange::from_record(
                    &fact.record,
                    &fact.owner,
                    &fact.credential,
                    fact.revocation.as_ref().map(|r| r.transition()),
                    observed / 1000,
                )
                .map_err(|_| PersonLinkError::Conflict)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let changes: Vec<_> = changes.into_iter().flatten().collect();
        let mut credentials = std::collections::HashSet::new();
        if changes
            .iter()
            .any(|change| !credentials.insert(change.credential()))
        {
            return Err(PersonLinkError::Conflict);
        }
        let mut active = std::collections::HashSet::new();
        for change in changes.iter().filter(|change| change.links()) {
            if !active.insert((change.organization(), change.gateway())) {
                return Err(PersonLinkError::Conflict);
            }
        }
        let mut connection = self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        for change in changes
            .iter()
            .filter(|change| !change.links())
            .chain(changes.iter().filter(|change| change.links()))
        {
            let existing: Option<(String,String,String)> = transaction.query_row("SELECT person_principal, credential_id, invitation FROM person_links WHERE organization_id=?1 AND gateway_principal=?2", params![change.organization().as_str(), change.gateway().as_str()], |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?))).optional().map_err(unavailable)?;
            let invitation = change
                .invitation()
                .bytes()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>();
            let retired: bool = transaction.query_row("SELECT EXISTS(SELECT 1 FROM person_link_changes WHERE credential_id=?1 AND person_after IS NULL)", [change.credential().as_str()], |row| row.get(0)).map_err(unavailable)?;
            if retired {
                continue;
            }
            let before = if change.links() {
                match existing.as_ref() {
                    Some((person, credential, original))
                        if person == change.person().as_str()
                            && credential == change.credential().as_str()
                            && original == &invitation =>
                    {
                        continue
                    }
                    Some(_) => return Err(PersonLinkError::Conflict),
                    None => {}
                }
                transaction.execute("INSERT INTO person_links (organization_id,gateway_principal,person_principal,credential_id,invitation) VALUES (?1,?2,?3,?4,?5)", params![change.organization().as_str(),change.gateway().as_str(),change.person().as_str(),change.credential().as_str(),invitation]).map_err(unavailable)?;
                None
            } else {
                match existing.as_ref() {
                    Some((person, credential, original))
                        if credential == change.credential().as_str() =>
                    {
                        if person != change.person().as_str() || original != &invitation {
                            return Err(PersonLinkError::Conflict);
                        }
                        transaction.execute("DELETE FROM person_links WHERE organization_id=?1 AND gateway_principal=?2 AND credential_id=?3", params![change.organization().as_str(),change.gateway().as_str(),change.credential().as_str()]).map_err(unavailable)?;
                        Some(person.as_str())
                    }
                    Some(_) | None => None,
                }
            };
            let cause = match change.cause() {
                PersonLinkCause::SamePersonChoice => "same_person_choice",
                PersonLinkCause::CredentialRevoked => "credential_revoked",
                PersonLinkCause::CredentialExpired => "credential_expired",
                PersonLinkCause::EnrollmentRevoked => "enrollment_revoked",
            };
            let (kind, id) = match change.initiator() {
                PersonLinkInitiator::Principal(id) => ("principal", Some(id.as_str())),
                PersonLinkInitiator::LocalOperator => ("local_operator", None),
                PersonLinkInitiator::Expiry => ("expiry", None),
            };
            transaction.execute("INSERT INTO person_link_changes (organization_id,gateway_principal,credential_id,invitation,person_before,person_after,cause,initiator_kind,initiator_id,observed_at_ms) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",params![change.organization().as_str(),change.gateway().as_str(),change.credential().as_str(),invitation,before,change.links().then(||change.person().as_str()),cause,kind,id,i64::try_from(observed).map_err(|_|PersonLinkError::Conflict)?]).map_err(unavailable)?;
        }
        transaction.commit().map_err(unavailable)?;
        let next_expiry = evidence
            .iter()
            .filter_map(|fact| fact.credential.expires_at())
            .filter(|expiry| *expiry >= observed / 1000)
            .min();
        *self.settled() = Some(next_expiry.unwrap_or(u64::MAX));
        Ok(())
    }
}
