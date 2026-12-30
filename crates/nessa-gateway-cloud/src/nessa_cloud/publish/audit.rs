use std::{io::Write, path::PathBuf, sync::Arc};

use async_trait::async_trait;
use nessa_auth_ports::application::ports::Clock;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use nessa_publish::application::{
    AuditRecord, AuditUnavailable, By, CardAnswer, Found, Outcome, PageAct, PagesAudit,
};
use nessa_telemetry::{Fact, Run};
use serde_json::{json, Value};

#[derive(Clone)]
pub struct DurablePagesAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurablePagesAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Self {
        Self { directory, clock }
    }

    fn write(&self, record: &AuditRecord) -> std::io::Result<()> {
        create_directory(&self.directory)?;
        let id = format!("page-{}", uuid::Uuid::new_v4().simple());
        let body = json!({
            "recordId": id,
            "observedAtMs": self.clock.unix_milliseconds(),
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
        let mut file = PrivateTempFile::new_in(&self.directory)?;
        serde_json::to_writer(file.as_file_mut(), &body)?;
        file.as_file_mut().write_all(b"\n")?;
        file.as_file().sync_all()?;
        file.publish(&self.directory.join(format!("{id}.json")))?;
        sync_directory(&self.directory)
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

#[async_trait]
impl PagesAudit for DurablePagesAudit {
    async fn record(&self, record: &AuditRecord) -> Result<(), AuditUnavailable> {
        let (audit, written) = (self.clone(), record.clone());
        nessa_telemetry::blocking(move || audit.write(&written))
            .await
            .map_err(|_| AuditUnavailable)?
            .map_err(|error| {
                tracing::error!(%error, "a record of a page change could not be written");
                AuditUnavailable
            })?;
        Run::here().raise(fact(record));
        Ok(())
    }
}

fn fact(record: &AuditRecord) -> Fact {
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
