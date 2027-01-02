use std::sync::Arc;

use async_trait::async_trait;
use nessa_data::{params, SqlError, SqlStore};
use nessa_telemetry::{Fact, Run};
use serde_json::{json, Value};

use crate::application::{
    AuditRecord, AuditUnavailable, By, CardAnswer, Found, Outcome, PageAct, PagesAudit,
};

pub type UnixMilliseconds = Arc<dyn Fn() -> u64 + Send + Sync>;

#[derive(Clone)]
pub struct SqlPagesAudit {
    store: SqlStore,
    now: UnixMilliseconds,
    retained: Option<Arc<dyn PagesAudit>>,
}

impl SqlPagesAudit {
    #[must_use]
    pub fn new(store: SqlStore, now: UnixMilliseconds) -> Self {
        Self {
            store,
            now,
            retained: None,
        }
    }

    #[must_use]
    pub fn with_retained(mut self, retained: Arc<dyn PagesAudit>) -> Self {
        self.retained = Some(retained);
        self
    }

    pub async fn entries(&self) -> Result<Vec<(String, Value)>, AuditUnavailable> {
        let store = self.store.clone();
        nessa_telemetry::blocking(move || {
            store.read::<Vec<(String, Value)>, SqlError>(|tx| {
                let rows = tx.query(
                    "SELECT id, body FROM pages_audit ORDER BY observed_at_ms, id",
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
        .map_err(|_| AuditUnavailable)?
        .map_err(|_| AuditUnavailable)
    }
}

pub fn open_ledger_and_audit(
    sql: Option<(SqlStore, std::path::PathBuf)>,
    directory: &std::path::Path,
    now: UnixMilliseconds,
    make_dir: impl FnOnce(&std::path::Path) -> std::io::Result<()>,
    retained_audit: impl FnOnce() -> Arc<dyn PagesAudit>,
) -> Option<(Arc<dyn crate::application::Ledger>, Arc<dyn PagesAudit>)> {
    let legacy_path = directory.join("pages").join("pages.sqlite3");
    match sql {
        Some((store, place)) => {
            if let Err(error) =
                super::sql_ledger::migrate_legacy_sqlite(&store, &legacy_path, &place)
            {
                tracing::error!(
                    ?error,
                    path = %legacy_path.display(),
                    "publishing is off this run: existing records could not be migrated"
                );
                return None;
            }
            Some((
                Arc::new(super::sql_ledger::SqlLedger::new(store.clone())),
                Arc::new(SqlPagesAudit::new(store, now).with_retained(retained_audit())),
            ))
        }
        None => {
            if let Err(error) = make_dir(&directory.join("pages")) {
                tracing::error!(%error, "publishing is off this run: its folder could not be made");
                return None;
            }
            let ledger = match super::ledger::SqliteLedger::open(&legacy_path) {
                Ok(ledger) => ledger,
                Err(error) => {
                    tracing::error!(
                        ?error,
                        "publishing is off this run: its records could not be opened"
                    );
                    return None;
                }
            };
            Some((Arc::new(ledger), retained_audit()))
        }
    }
}

pub fn build_audit_entry(record: &AuditRecord, observed_at_ms: u64) -> (String, Value) {
    let id = format!("page-{}", uuid::Uuid::new_v4().simple());
    let body = json!({
        "recordId": id,
        "observedAtMs": observed_at_ms,
        "operationId": record.operation,
        "account": record.account,
        "page": record.page,
        "decidedOnChange": record.decided_on,
        "before": record.found.as_ref().map(before),
        "initiator": {
            "kind": match &record.caller.by {
                By::Person => "person",
                By::Agent(_) => "agent",
                By::Gateway => "gateway",
            },
            "organizationId": record.caller.organization,
            "principalId": record.caller.principal,
            "credentialId": record.caller.credential,
            "agentId": match &record.caller.by {
                By::Agent(agent) => Some(agent),
                By::Person | By::Gateway => None,
            },
        },
        "act": act(&record.act),
        "outcome": outcome(&record.outcome),
    });
    (id, body)
}

#[async_trait]
impl PagesAudit for SqlPagesAudit {
    async fn record(&self, record: &AuditRecord) -> Result<(), AuditUnavailable> {
        let observed_at_ms = (self.now)();
        let observed_at_i64 = i64::try_from(observed_at_ms).map_err(|_| AuditUnavailable)?;
        let (id, body) = build_audit_entry(record, observed_at_ms);
        let serialized = serde_json::to_string(&body).map_err(|_| AuditUnavailable)?;
        let operation_id = record.operation.clone();
        let store = self.store.clone();
        nessa_telemetry::blocking(move || {
            store.write::<(), SqlError>(|tx| {
                tx.execute(
                    "INSERT INTO pages_audit (id, observed_at_ms, operation_id, body)
                     VALUES (?, ?, ?, ?)",
                    params![id, observed_at_i64, operation_id, serialized],
                )?;
                Ok(())
            })
        })
        .await
        .map_err(|_| AuditUnavailable)?
        .map_err(|error| {
            tracing::error!(%error, "a record of a page change could not be written");
            AuditUnavailable
        })?;
        if let Some(retained) = &self.retained {
            retained.record(record).await?;
        } else {
            Run::here().raise(audit_fact(record));
        }
        Ok(())
    }
}

fn before(found: &Found) -> Value {
    json!({
        "change": found.change,
        "access": found.reach,
        "url": found.url,
        "options": found.options,
        "standing": found.standing,
        "live": found.live.map(|live| json!({
            "change": live.change, "together": live.together, "anyone": live.anyone
        })),
    })
}

fn act(act: &PageAct) -> Value {
    match act {
        PageAct::Publish {
            artifact,
            version,
            access,
            opened,
        } => json!({
            "name": "publish",
            "artifact": artifact,
            "version": version,
            "access": access,
            "opened": opened.as_ref().map(|opened| json!({
                "publicName": opened.name,
                "copies": opened.copies,
                "searchable": opened.searchable,
                "together": opened.together,
                "anyone": opened.anyone,
            })),
        }),
        PageAct::Restore { release } => json!({"name": "restore", "release": release}),
        PageAct::SetAccess { access, name } => json!({
            "name": "setAccess", "access": access, "publicName": name
        }),
        PageAct::SetOptions { copies, searchable } => json!({
            "name": "setOptions", "copies": copies, "searchable": searchable
        }),
        PageAct::SetLive { together, anyone } => json!({
            "name": "setLive", "together": together, "anyone": anyone
        }),
        PageAct::ReplaceLink => json!({"name": "replaceLink"}),
        PageAct::TakeDown => json!({"name": "takeDown"}),
        PageAct::TakeIn { artifact, access } => json!({
            "name": "takeIn", "artifact": artifact, "access": access
        }),
        PageAct::Delete => json!({"name": "delete"}),
    }
}

fn outcome(outcome: &Outcome) -> Value {
    match outcome {
        Outcome::Requested => json!({"state": "requested"}),
        Outcome::Done(after) => json!({
            "state": "done", "change": after.change, "liveRelease": after.release
        }),
        Outcome::Failed { cause } => json!({"state": "failed", "cause": cause}),
        Outcome::Asked => json!({"state": "asked"}),
        Outcome::Answered { how, answer } => json!({
            "state": "answered",
            "how": match how {
                CardAnswer::Allowed => "allowed",
                CardAnswer::Declined => "declined",
                CardAnswer::Nobody => "nobody",
                CardAnswer::TurnEnded => "turnEnded",
                CardAnswer::MayNot => "mayNot",
                CardAnswer::Unchecked => "unchecked",
                CardAnswer::NotShown => "notShown",
            },
            "answerId": answer,
        }),
    }
}

pub fn audit_fact(record: &AuditRecord) -> Fact {
    let (name, cause) = match &record.outcome {
        Outcome::Requested => ("page.change_requested", None),
        Outcome::Done(_) => ("page.changed", None),
        Outcome::Failed { cause } => ("page.change_failed", Some(*cause)),
        Outcome::Asked => ("page.person_asked", None),
        Outcome::Answered { .. } => ("page.person_answered", None),
    };
    let act = match &record.act {
        PageAct::Publish { .. } => "publish",
        PageAct::Restore { .. } => "restore",
        PageAct::SetAccess { .. } => "setAccess",
        PageAct::SetOptions { .. } => "setOptions",
        PageAct::SetLive { .. } => "setLive",
        PageAct::ReplaceLink => "replaceLink",
        PageAct::TakeDown => "takeDown",
        PageAct::TakeIn { .. } => "takeIn",
        PageAct::Delete => "delete",
    };
    let fact = Fact::new(name)
        .word("act", act)
        .id("request", &record.operation)
        .id_some("page", record.page.as_deref());
    match (&record.outcome, cause) {
        (Outcome::Done(after), _) => match after.change {
            Some(change) => fact.number("change", change),
            None => fact,
        },
        (_, Some(cause)) => fact.word("cause", cause),
        _ => fact,
    }
}
