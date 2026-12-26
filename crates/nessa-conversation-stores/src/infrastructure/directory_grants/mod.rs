//! The SQLite store of directory grants, their change journal and the
//! decision records: one file, one connection, every grant change committed
//! with its journal row.
use crate::application::{
    DirectoryApproval, DirectoryChange, DirectoryDecisionRecord, DirectoryGrantStore,
    DirectoryStoreError,
};
use crate::domain::{
    DirectoryCommandRule, DirectoryConstraint, DirectoryGrant, DirectoryResource,
    DirectoryRuleEffect, DirectorySubject, DirectorySubjectKind,
};
use nessa_auth::application::ports::Clock;
use nessa_data::local::rusqlite::{
    params, Connection, OptionalExtension, Row, Transaction, TransactionBehavior,
};
use nessa_data::local::{OpenError, Schema, Upgrade};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Beside the access-grant file, in the same private directory.
pub fn directory_grants_path(namespace: &Path) -> PathBuf {
    namespace
        .join("access-grants")
        .join("directory-grants.sqlite3")
}

const UPGRADES: [Upgrade; 1] = [Upgrade::new(1, include_str!("schema_from_1.sql"))];

pub struct SqliteDirectoryGrants {
    connection: Mutex<Connection>,
    clock: Arc<dyn Clock>,
}

impl SqliteDirectoryGrants {
    /// Open or create the store. A file at another version is refused and
    /// left as it was.
    pub fn open(path: &Path, clock: Arc<dyn Clock>) -> Result<Self, OpenError> {
        let schema = Schema::new(include_str!("schema.sql"))?.with_upgrades(&UPGRADES)?;
        let connection = nessa_data::local::open(path, &schema)?;
        Ok(Self {
            connection: Mutex::new(connection),
            clock,
        })
    }

    fn write<T>(
        &self,
        work: impl FnOnce(&Transaction<'_>) -> Result<T, DirectoryStoreError>,
    ) -> Result<T, DirectoryStoreError> {
        let mut connection = self.connection.lock().unwrap_or_else(|p| p.into_inner());
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        let value = work(&transaction)?;
        transaction.commit().map_err(unavailable)?;
        Ok(value)
    }

    fn change(
        &self,
        transaction: &Transaction<'_>,
        subject: &DirectorySubject,
        after: &str,
        change: &DirectoryChange,
    ) -> Result<i64, DirectoryStoreError> {
        let before = current(transaction, subject)?.map_or("none".to_owned(), |c| describe(&c));
        transaction
            .execute(
                "INSERT INTO directory_grant_changes (subject_kind, subject_id, before, after, initiator, surface, request, changed_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![kind(subject), subject.id(), before, after, change.initiator, change.surface, change.request, self.now()],
            )
            .map_err(unavailable)?;
        Ok(transaction.last_insert_rowid())
    }

    fn now(&self) -> i64 {
        i64::try_from(self.clock.unix_milliseconds()).unwrap_or(i64::MAX)
    }
}

/// The revision and the change a request already made for this subject, if
/// it made one; a request id reused for another subject is a conflict, and
/// each caller refuses one reused for another change.
fn earlier(
    transaction: &Transaction<'_>,
    subject: &DirectorySubject,
    change: &DirectoryChange,
) -> Result<Option<(i64, String)>, DirectoryStoreError> {
    let found: Option<(i64, String, String, String)> = transaction
        .query_row(
            "SELECT sequence, subject_kind, subject_id, after FROM directory_grant_changes WHERE initiator = ?1 AND surface = ?2 AND request = ?3",
            params![change.initiator, change.surface, change.request],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()
        .map_err(unavailable)?;
    match found {
        Some((sequence, kind_text, id, made))
            if kind_text == kind(subject) && id == subject.id() =>
        {
            Ok(Some((sequence, made)))
        }
        Some(_) => Err(DirectoryStoreError::Conflict),
        None => Ok(None),
    }
}

impl DirectoryGrantStore for SqliteDirectoryGrants {
    fn constraint(
        &self,
        subject: &DirectorySubject,
    ) -> Result<Option<DirectoryConstraint>, DirectoryStoreError> {
        let connection = self.connection.lock().unwrap_or_else(|p| p.into_inner());
        current(&connection, subject)
    }

    fn share(
        &self,
        subject: &DirectorySubject,
        resource: &DirectoryResource,
        grant: &DirectoryGrant,
        change: &DirectoryChange,
    ) -> Result<i64, DirectoryStoreError> {
        let live = DirectoryConstraint::Live {
            resource: resource.clone(),
            grant: grant.clone(),
            revision: 0,
        };
        let after = describe(&live);
        self.write(|transaction| {
            match earlier(transaction, subject, change)? {
                Some((revision, made)) if made == after => return Ok(revision),
                Some(_) => return Err(DirectoryStoreError::Conflict),
                None => {}
            }
            transaction
                .execute(
                    "INSERT INTO directory_resources (environment, canonical_path) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
                    params![resource.environment(), resource.canonical_path()],
                )
                .map_err(unavailable)?;
            let resource_id: i64 = transaction
                .query_row(
                    "SELECT id FROM directory_resources WHERE environment = ?1 AND canonical_path = ?2",
                    params![resource.environment(), resource.canonical_path()],
                    |row| row.get(0),
                )
                .map_err(unavailable)?;
            let revision = self.change(transaction, subject, &after, change)?;
            transaction
                .execute(
                    "INSERT INTO directory_grants (subject_kind, subject_id, resource_id, capabilities, command_rules, revision) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                     ON CONFLICT (subject_kind, subject_id) DO UPDATE SET resource_id = excluded.resource_id, capabilities = excluded.capabilities, command_rules = excluded.command_rules, revision = excluded.revision",
                    params![kind(subject), subject.id(), resource_id, grant.capabilities().bits(), rules_text(grant), revision],
                )
                .map_err(unavailable)?;
            Ok(revision)
        })
    }

    fn revoke(
        &self,
        subject: &DirectorySubject,
        change: &DirectoryChange,
    ) -> Result<Option<i64>, DirectoryStoreError> {
        self.write(|transaction| {
            match earlier(transaction, subject, change)? {
                Some((revision, made)) if made == REVOKED => return Ok(Some(revision)),
                Some((_, made)) if made == NOTHING_REVOKED => return Ok(None),
                Some(_) => return Err(DirectoryStoreError::Conflict),
                None => {}
            }
            // Nothing live to revoke: the request is kept, so its retry
            // answers the same after a later share, and the grant is left
            // as it was.
            if !matches!(current(transaction, subject)?, Some(DirectoryConstraint::Live { .. })) {
                self.change(transaction, subject, NOTHING_REVOKED, change)?;
                return Ok(None);
            }
            let revision = self.change(transaction, subject, REVOKED, change)?;
            transaction
                .execute(
                    "UPDATE directory_grants SET resource_id = NULL, capabilities = NULL, command_rules = NULL, revision = ?3 WHERE subject_kind = ?1 AND subject_id = ?2",
                    params![kind(subject), subject.id(), revision],
                )
                .map_err(unavailable)?;
            Ok(Some(revision))
        })
    }

    fn record(&self, record: &DirectoryDecisionRecord) -> Result<(), DirectoryStoreError> {
        let connection = self.connection.lock().unwrap_or_else(|p| p.into_inner());
        connection
            .execute(
                "INSERT INTO directory_decisions (subject_kind, subject_id, revision, operation, target, allowed, policy_ids, reason, approval, conversation, call, initiator, surface, decided_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    kind(&record.subject), record.subject.id(), record.revision, record.operation,
                    record.target, record.allowed, json!(record.policy_ids).to_string(), record.reason,
                    record.approval.as_ref().map(approval_json),
                    record.call.conversation, record.call.call, record.call.initiator, record.call.surface,
                    self.now(),
                ],
            )
            .map(|_| ())
            .map_err(unavailable)
    }

    fn list(&self) -> Result<Vec<(DirectorySubject, DirectoryConstraint)>, DirectoryStoreError> {
        let connection = self.connection.lock().unwrap_or_else(|p| p.into_inner());
        let mut statement = connection
            .prepare(&format!("{SELECT} ORDER BY g.subject_kind, g.subject_id"))
            .map_err(unavailable)?;
        let rows = statement
            .query_map([], |row| {
                let subject = DirectorySubject::new(
                    match row.get::<_, String>(0)?.as_str() {
                        "receiver" => DirectorySubjectKind::Receiver,
                        "project" => DirectorySubjectKind::Project,
                        _ => DirectorySubjectKind::Principal,
                    },
                    row.get(1)?,
                );
                Ok((subject, constraint_of(row, 2)))
            })
            .map_err(unavailable)?;
        rows.map(|row| match row.map_err(unavailable)? {
            (Ok(subject), Ok(constraint)) => Ok((subject, constraint)),
            _ => Err(DirectoryStoreError::Unavailable),
        })
        .collect()
    }
}

/// What a revoke's journal row says it set.
const REVOKED: &str = "revoked";
/// What a revoke that found no live grant left: nothing changed.
const NOTHING_REVOKED: &str = "nothing revoked";

const SELECT: &str = "SELECT g.subject_kind, g.subject_id, g.revision, r.environment, r.canonical_path, g.capabilities, g.command_rules FROM directory_grants g LEFT JOIN directory_resources r ON r.id = g.resource_id";

fn current(
    connection: &Connection,
    subject: &DirectorySubject,
) -> Result<Option<DirectoryConstraint>, DirectoryStoreError> {
    connection
        .query_row(
            &format!("{SELECT} WHERE g.subject_kind = ?1 AND g.subject_id = ?2"),
            params![kind(subject), subject.id()],
            |row| Ok(constraint_of(row, 2)),
        )
        .optional()
        .map_err(unavailable)?
        .transpose()
}

/// A stored row the domain refuses is damage, never a live grant.
/// A review's outcome as its record keeps it.
fn approval_json(approval: &DirectoryApproval) -> String {
    json!({
        "review": approval.review,
        "answer": approval.answer,
        "answerer": approval.answerer.as_ref().map(|answerer| json!({
            "principal": answerer.principal,
            "owner": answerer.owner,
        })),
    })
    .to_string()
}

fn constraint_of(row: &Row<'_>, at: usize) -> Result<DirectoryConstraint, DirectoryStoreError> {
    let read = || -> Option<DirectoryConstraint> {
        let revision: i64 = row.get(at).ok()?;
        let Some(environment) = row.get::<_, Option<String>>(at + 1).ok()? else {
            return Some(DirectoryConstraint::Revoked { revision });
        };
        let resource =
            DirectoryResource::from_canonical(environment, row.get(at + 2).ok()?).ok()?;
        let capabilities = crate::for_stores::directory_capabilities(row.get(at + 3).ok()?).ok()?;
        let rules: Value = serde_json::from_str(&row.get::<_, String>(at + 4).ok()?).ok()?;
        let rules = rules
            .as_array()?
            .iter()
            .map(|rule| {
                let effect = match rule["effect"].as_str()? {
                    "allow" => DirectoryRuleEffect::Allow,
                    "deny" => DirectoryRuleEffect::Deny,
                    _ => return None,
                };
                let argv = rule["argv"]
                    .as_array()?
                    .iter()
                    .map(|arg| arg.as_str().map(str::to_owned))
                    .collect::<Option<Vec<_>>>()?;
                DirectoryCommandRule::new(effect, rule["program"].as_str()?.to_owned(), argv).ok()
            })
            .collect::<Option<Vec<_>>>()?;
        Some(DirectoryConstraint::Live {
            resource,
            grant: DirectoryGrant::new(capabilities, rules).ok()?,
            revision,
        })
    };
    read().ok_or(DirectoryStoreError::Unavailable)
}

fn rules_text(grant: &DirectoryGrant) -> String {
    Value::Array(
        grant
            .command_rules()
            .iter()
            .map(|rule| {
                json!({
                    "effect": match rule.effect() {
                        DirectoryRuleEffect::Allow => "allow",
                        DirectoryRuleEffect::Deny => "deny",
                    },
                    "program": rule.program(),
                    "argv": rule.argv(),
                })
            })
            .collect(),
    )
    .to_string()
}

fn describe(constraint: &DirectoryConstraint) -> String {
    match constraint {
        DirectoryConstraint::Revoked { .. } => REVOKED.to_owned(),
        DirectoryConstraint::Live {
            resource, grant, ..
        } => json!({
            "environment": resource.environment(),
            "path": resource.canonical_path(),
            "capabilities": grant.capabilities().bits(),
            "commandRules": serde_json::from_str::<Value>(&rules_text(grant)).unwrap_or_default(),
        })
        .to_string(),
    }
}

fn kind(subject: &DirectorySubject) -> &'static str {
    match subject.kind() {
        DirectorySubjectKind::Principal => "principal",
        DirectorySubjectKind::Receiver => "receiver",
        DirectorySubjectKind::Project => "project",
    }
}

fn unavailable(_: impl std::fmt::Debug) -> DirectoryStoreError {
    DirectoryStoreError::Unavailable
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../../tests/conversation/directory_grants.rs"]
mod tests;
