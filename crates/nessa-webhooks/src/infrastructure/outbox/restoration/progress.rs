use super::{contextual, registry, unavailable, Record, SavedAudit};
use crate::{application::OutboxError, domain::RegistrationPhase};
use nessa_data::local::rusqlite::Connection;
use uuid::Uuid;

pub(super) fn is_initial(record: &Record) -> bool {
    use super::audit::Cause;
    match record {
        Record::Registration { cause, .. }
        | Record::Cursor { cause, .. }
        | Record::Delivery { cause, .. } => match cause {
            Cause::CredentialIssue => true,
            Cause::CredentialRevoked
            | Cause::CredentialExpired
            | Cause::CredentialExpiryObserved
            | Cause::Drained
            | Cause::RegistrationCancelled
            | Cause::Admission
            | Cause::Response
            | Cause::Deadline
            | Cause::AdmissionRefused
            | Cause::AuditUnavailable
            | Cause::Reconcile
            | Cause::AdmissionExpired
            | Cause::Restart
            | Cause::SourceChanged
            | Cause::SourceCheckpoint
            | Cause::OwnerReset => false,
        },
    }
}

#[derive(Default)]
struct RetainedProgress {
    initial: Option<(Uuid, bool)>,
    later_audit: bool,
}
impl RetainedProgress {
    fn include(&mut self, record: &Record, published: bool) -> Result<(), OutboxError> {
        if is_initial(record) {
            if self
                .initial
                .replace((record.keys()?.0, published))
                .is_some()
            {
                return Err(OutboxError::Invalid);
            }
        } else {
            self.later_audit = true;
        }
        Ok(())
    }
}

pub(in super::super) fn validate(
    connection: &Connection,
    registration: Uuid,
) -> Result<(), OutboxError> {
    let key = registration.to_string();
    let mut progress = RetainedProgress::default();
    let mut statement = connection.prepare(AUDIT).map_err(unavailable)?;
    let rows = statement
        .query_map([&key], SavedAudit::row)
        .map_err(unavailable)?;
    for row in rows {
        let saved = row.map_err(unavailable)?;
        let published = saved.published == 1;
        let (_, text) = saved.checked()?;
        let record = Record::decode(&text)?;
        contextual(connection, &record, !published)?;
        progress.include(&record, published)?;
    }
    if matches!(progress.initial, Some((_, false))) {
        let retained_work = connection
            .query_row(WORK, [&key], |row| row.get::<_, bool>(0))
            .map_err(unavailable)?;
        if progress.later_audit || retained_work {
            return Err(OutboxError::Invalid);
        }
        if registry::by_id(connection, registration)?.lifecycle.phase() != RegistrationPhase::Active
        {
            return Err(OutboxError::Invalid);
        }
    }
    Ok(())
}

pub(in super::super) const WORK: &str = "SELECT EXISTS(SELECT 1 FROM cursors WHERE registration=?1) OR EXISTS(SELECT 1 FROM deliveries WHERE registration=?1) OR EXISTS(SELECT 1 FROM source_reset_facts WHERE registration=?1) OR EXISTS(SELECT 1 FROM retirements WHERE id=?1)";
pub(in super::super) const AUDIT: &str = "SELECT id,registration,delivery,record,published,source_reset FROM audit WHERE registration=?1";
