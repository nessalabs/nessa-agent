use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_data::{params, SqlError, SqlStore};
use nessa_local_storage::PrivateAuditDir;
use nessa_telemetry::{Fact, Run};
use serde_json::{json, Value};

use crate::application::{Action, AuditRecord, BuildersAudit, How, Outcome};
use crate::domain::BuildersProblem;

pub type UnixMilliseconds = Arc<dyn Fn() -> u64 + Send + Sync>;

pub struct DurableBuildersAudit {
    audit: PrivateAuditDir,
    now: UnixMilliseconds,
}

impl DurableBuildersAudit {
    #[must_use]
    pub fn new(directory: PathBuf, now: UnixMilliseconds) -> Self {
        Self {
            audit: PrivateAuditDir::new(directory),
            now,
        }
    }
}

#[derive(Clone)]
pub struct SqlBuildersAudit {
    store: SqlStore,
    now: UnixMilliseconds,
    retained: Option<PrivateAuditDir>,
}

impl SqlBuildersAudit {
    #[must_use]
    pub fn new(store: SqlStore, now: UnixMilliseconds) -> Self {
        Self {
            store,
            now,
            retained: None,
        }
    }

    #[must_use]
    pub fn with_retained_dir(mut self, directory: PathBuf) -> Self {
        self.retained = Some(PrivateAuditDir::new(directory));
        self
    }

    pub async fn entries(&self) -> Result<Vec<(String, Value)>, BuildersProblem> {
        let store = self.store.clone();
        nessa_telemetry::blocking(move || {
            store.read::<Vec<(String, Value)>, SqlError>(|tx| {
                let rows = tx.query(
                    "SELECT record_id, body FROM builders_audit ORDER BY observed_at_ms, record_id",
                    params![],
                )?;
                let mut entries = Vec::with_capacity(rows.len());
                for row in rows {
                    let id: String = row.get(0)?;
                    let raw: String = row.get(1)?;
                    let value = serde_json::from_str(&raw)
                        .map_err(|error| SqlError::Conversion(error.to_string()))?;
                    entries.push((id, value));
                }
                Ok(entries)
            })
        })
        .await
        .map_err(|_| BuildersProblem::AuditUnavailable)?
        .map_err(|_| BuildersProblem::AuditUnavailable)
    }
}

fn build_entry(record: &AuditRecord, observed_at_ms: u64) -> (String, Value) {
    let (step, detail) = outcome_json(&record.outcome);
    let name = format!("page-builders-{}-{step}", record.operation_id);
    let action = record.action.name();
    let target = target_json(&record.action);
    let value = json!({
        "recordId": name,
        "observedAtMs": observed_at_ms,
        "operationId": record.operation_id,
        "requestId": record.request,
        "event": format!("{action}-{step}"),
        "cause": "caller_requested",
        "initiator": {
            "kind": "caller",
            "organizationId": record.caller.organization_id,
            "principalId": record.caller.principal_id,
            "credentialId": record.caller.credential_id,
        },
        "target": target,
        "detail": detail,
    });
    (name, value)
}

#[async_trait]
impl BuildersAudit for DurableBuildersAudit {
    async fn record(&self, record: &AuditRecord) -> Result<(), BuildersProblem> {
        let audit = self.audit.clone();
        let (name, value) = build_entry(record, (self.now)());
        let fact = fact(record);
        nessa_telemetry::blocking(move || {
            audit.publish_json(&name, &value)?;
            Run::here().raise(fact);
            Ok::<_, std::io::Error>(())
        })
        .await
        .map_err(|_| BuildersProblem::AuditUnavailable)?
        .map_err(|_| BuildersProblem::AuditUnavailable)
    }
}

#[async_trait]
impl BuildersAudit for SqlBuildersAudit {
    async fn record(&self, record: &AuditRecord) -> Result<(), BuildersProblem> {
        let observed_at_ms = (self.now)();
        let observed_at_i64 =
            i64::try_from(observed_at_ms).map_err(|_| BuildersProblem::AuditUnavailable)?;
        let (name, value) = build_entry(record, observed_at_ms);
        let serialized =
            serde_json::to_string(&value).map_err(|_| BuildersProblem::AuditUnavailable)?;
        let operation_id = record.operation_id.clone();
        let store = self.store.clone();
        let retained = self.retained.clone();
        let fact = fact(record);
        nessa_telemetry::blocking(move || {
            store
                .write::<(), SqlError>(|tx| {
                    tx.execute(
                        "INSERT INTO builders_audit (record_id, observed_at_ms, operation_id, body)
                         VALUES (?, ?, ?, ?)
                         ON CONFLICT(record_id) DO NOTHING",
                        params![name, observed_at_i64, operation_id, serialized],
                    )?;
                    Ok(())
                })
                .map_err(|_| BuildersProblem::AuditUnavailable)?;
            if let Some(retained) = retained {
                retained
                    .publish_json(&name, &value)
                    .map_err(|_| BuildersProblem::AuditUnavailable)?;
            }
            Run::here().raise(fact);
            Ok::<_, BuildersProblem>(())
        })
        .await
        .map_err(|_| BuildersProblem::AuditUnavailable)?
    }
}

fn fact(record: &AuditRecord) -> Fact {
    let fact = match &record.outcome {
        Outcome::Requested => Fact::new("page_builders.change_requested"),
        Outcome::Done { .. } => Fact::new("page_builders.changed"),
        Outcome::Failed { cause } => Fact::new("page_builders.change_failed").word("cause", cause),
    };
    fact.word("act", record.action.name())
        .id_some("page", record.action.page())
        .id("request", &record.operation_id)
}

fn outcome_json(outcome: &Outcome) -> (&'static str, Value) {
    match outcome {
        Outcome::Requested => ("requested", json!({})),
        Outcome::Done { result, taken } => (
            "done",
            json!({
                "result": result,
                "release": taken.as_ref().map(|taken| &taken.release),
                "how": taken.as_ref().map(|taken| how(taken.how)),
            }),
        ),
        Outcome::Failed { cause } => ("failed", json!({ "failure": cause })),
    }
}

fn how(how: How) -> &'static str {
    match how {
        How::Made => "made",
        How::Added => "added",
        How::AlreadyIn => "already_in",
    }
}

fn target_json(action: &Action) -> Value {
    match action {
        Action::TakeIn { page, access, over } => json!({
            "pageId": page, "access": access, "over": over
        }),
        Action::Copy { address, place } => json!({
            "address": address,
            "folderId": place.folder,
            "projectId": place.project,
        }),
        Action::SetDraft {
            page,
            artifact,
            version,
            replaces,
        } => json!({
            "pageId": page,
            "artifactId": artifact,
            "version": version,
            "replaces": replaces,
        }),
        Action::CloseDraft { page, release } => json!({ "pageId": page, "release": release }),
        Action::Invite { page, role } => json!({ "pageId": page, "role": role }),
        Action::SetRole {
            page,
            person,
            change,
            was,
            role,
        } => json!({
            "pageId": page,
            "personId": person,
            "expectedChange": change,
            "roleBefore": was,
            "role": role,
        }),
        Action::RemovePerson {
            page,
            person,
            change,
            was,
        } => json!({
            "pageId": page,
            "personId": person,
            "expectedChange": change,
            "roleBefore": was,
        }),
        Action::RestoreSave { page, save, change } => {
            json!({ "pageId": page, "saveId": save, "expectedChange": change })
        }
    }
}
