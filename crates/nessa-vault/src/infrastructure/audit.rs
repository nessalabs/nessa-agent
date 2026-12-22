use crate::{
    application::{is_known, Audit, AuditRecord, ObservationClock, Row},
    contract,
    domain::Failure,
};
use nessa_local_storage::{create_directory, open, sync_directory, OpenMode, PrivateTempFile};
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};
/// Secret-free bounded journal, independently readable while the vault is locked.
pub struct FileAudit {
    directory: PathBuf,
    clock: Arc<dyn ObservationClock>,
}
impl FileAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn ObservationClock>) -> Self {
        Self { directory, clock }
    }

    fn set_aside(&self, journal: &Path) -> Result<(), Failure> {
        let mut number = self.clock.unix_millis()?;
        let beside = loop {
            let beside = self.directory.join(format!("events.damaged-{number}.json"));
            if !beside.try_exists().map_err(problem)? {
                break beside;
            }
            number = number.checked_add(1).ok_or(Failure::AuditUnavailable)?;
        };
        std::fs::rename(journal, beside).map_err(problem)?;
        sync_directory(&self.directory).map_err(problem)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Stored {
    target: Option<String>,
    sequence: u64,
    observed_at_unix_ms: u64,
    operation: u64,
    lease: String,
    principal: String,
    credential: String,
    action: String,
    before: String,
    after: String,
    cause: String,
    result: String,
}
impl Audit for FileAudit {
    fn record(&self, record: &AuditRecord) -> Result<(), Failure> {
        create_directory(&self.directory).map_err(problem)?;
        let lock =
            open(&self.directory.join("audit.lock"), OpenMode::OpenOrCreate).map_err(problem)?;
        lock.lock().map_err(problem)?;
        let path = self.directory.join("events.json");
        let mut rows = match open(&path, OpenMode::Read) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take(2_097_153)
                    .read_to_end(&mut bytes)
                    .map_err(problem)?;
                match undamaged(&bytes) {
                    Some(rows) => rows,
                    None => {
                        self.set_aside(&path)?;
                        Vec::new()
                    }
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(_) => return Err(Failure::AuditUnavailable),
        };
        let sequence = rows
            .last()
            .map_or(Some(1), |row| row.sequence.checked_add(1))
            .ok_or(Failure::AuditUnavailable)?;
        if record.lease.len() > 256
            || record.caller.principal.len() > 256
            || record.caller.credential.len() > 256
        {
            return Err(Failure::AuditUnavailable);
        }
        let observed_at_unix_ms = self.clock.unix_millis()?;
        if observed_at_unix_ms > 9_007_199_254_740_991 {
            return Err(Failure::AuditUnavailable);
        }
        rows.push(Stored {
            observed_at_unix_ms,
            target: record.target.as_ref().map(|name| name.as_str().to_owned()),
            sequence,
            operation: record.operation,
            lease: record.lease.clone(),
            principal: record.caller.principal.clone(),
            credential: record.caller.credential.clone(),
            action: record.action.into(),
            before: record.before.name().into(),
            after: record.after.name().into(),
            cause: record.cause.into(),
            result: record.result.into(),
        });
        validate(&rows)?;
        let keep = rows.len().saturating_sub(contract::AUDIT_ROWS);
        rows.drain(..keep);
        let bytes = serde_json::to_vec(&rows).map_err(|_| Failure::AuditUnavailable)?;
        if bytes.len() > 2_097_152 {
            return Err(Failure::AuditUnavailable);
        }
        let mut temp = PrivateTempFile::new_in(&self.directory).map_err(problem)?;
        temp.as_file_mut().write_all(&bytes).map_err(problem)?;
        temp.as_file().sync_all().map_err(problem)?;
        temp.persist(&path).map_err(problem)?;
        sync_directory(&self.directory).map_err(problem)
    }
}
fn undamaged(bytes: &[u8]) -> Option<Vec<Stored>> {
    if bytes.len() > 2_097_152 {
        return None;
    }
    let rows: Vec<Stored> = serde_json::from_slice(bytes).ok()?;
    (rows.len() <= contract::AUDIT_ROWS && validate(&rows).is_ok()).then_some(rows)
}

fn problem(_: std::io::Error) -> Failure {
    Failure::AuditUnavailable
}

/// sequence orders writes; concurrent operations and UTC time need not be ordered.
fn validate(rows: &[Stored]) -> Result<(), Failure> {
    let mut identities = std::collections::BTreeMap::new();
    let mut operations = std::collections::BTreeSet::new();
    for (index, row) in rows.iter().enumerate() {
        let known_state = |state: &str| matches!(state, "unconfigured" | "locked" | "unlocked");
        if row.sequence == 0
            || (index > 0 && rows[index - 1].sequence.checked_add(1) != Some(row.sequence))
            || row.observed_at_unix_ms > 9_007_199_254_740_991
            || [&row.lease, &row.principal, &row.credential]
                .iter()
                .any(|id| id.is_empty() || id.len() > 256)
            || !known_state(&row.before)
            || !known_state(&row.after)
            || !operations.insert((&row.lease, row.operation))
        {
            return Err(Failure::AuditUnavailable);
        }
        let actor = (&row.principal, &row.credential);
        if identities
            .insert(&row.lease, actor)
            .is_some_and(|prior| prior != actor)
        {
            return Err(Failure::AuditUnavailable);
        }
        let valid = is_known(&Row {
            action: &row.action,
            before: &row.before,
            after: &row.after,
            cause: &row.cause,
            result: &row.result,
            target: row.target.as_deref(),
        });
        if !valid {
            return Err(Failure::AuditUnavailable);
        }
    }
    Ok(())
}
