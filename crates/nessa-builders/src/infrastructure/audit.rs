use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use nessa_telemetry::{Fact, Run};
use serde_json::{json, Value};

use crate::application::{Action, AuditRecord, BuildersAudit, How, Outcome};
use crate::domain::BuildersProblem;

pub type UnixMilliseconds = Arc<dyn Fn() -> u64 + Send + Sync>;

pub struct DurableBuildersAudit {
    directory: PathBuf,
    now: UnixMilliseconds,
}

impl DurableBuildersAudit {
    #[must_use]
    pub fn new(directory: PathBuf, now: UnixMilliseconds) -> Self {
        Self { directory, now }
    }
}

#[async_trait]
impl BuildersAudit for DurableBuildersAudit {
    async fn record(&self, record: &AuditRecord) -> Result<(), BuildersProblem> {
        let directory = self.directory.clone();
        let (step, detail) = outcome_json(&record.outcome);
        let name = format!("page-builders-{}-{step}", record.operation_id);
        let action = record.action.name();
        let target = target_json(&record.action);
        let value = json!({
            "recordId": name,
            "observedAtMs": (self.now)(),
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
        let fact = fact(record);
        nessa_telemetry::blocking(move || {
            write(&directory, &name, &value)?;
            Run::here().raise(fact);
            Ok::<_, std::io::Error>(())
        })
        .await
        .map_err(|_| BuildersProblem::AuditUnavailable)?
        .map_err(|_| BuildersProblem::AuditUnavailable)
    }
}

fn fact(record: &AuditRecord) -> Fact {
    let fact = match &record.outcome {
        Outcome::Requested => Fact::new("page_builders.change_requested"),
        Outcome::Done { left: None, .. } => Fact::new("page_builders.changed"),
        Outcome::Done {
            left: Some(left), ..
        } => Fact::new("page_builders.changed").word("left", left),
        Outcome::Failed { cause } => Fact::new("page_builders.change_failed").word("cause", cause),
    };
    fact.word("act", record.action.name())
        .id_some("page", record.action.page())
        .id("request", &record.operation_id)
}

fn write(directory: &Path, name: &str, value: &Value) -> std::io::Result<()> {
    create_directory(directory)?;
    let mut file = PrivateTempFile::new_in(directory)?;
    serde_json::to_writer(file.as_file_mut(), value)?;
    file.as_file_mut().write_all(b"\n")?;
    file.as_file().sync_all()?;
    file.publish(&directory.join(format!("{name}.json")))?;
    sync_directory(directory)
}

fn outcome_json(outcome: &Outcome) -> (&'static str, Value) {
    match outcome {
        Outcome::Requested => ("requested", json!({})),
        Outcome::Done {
            result,
            taken,
            left,
        } => (
            "done",
            json!({
                "result": result,
                "release": taken.as_ref().map(|taken| &taken.release),
                "how": taken.as_ref().map(|taken| how(taken.how)),
                "left": left,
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
