use nessa_auth_ports::application::ports::Clock;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use nessa_mcp_servers::application::{
    AuditUnavailable, AuditedServer, InspectCut, LiveSetOutcome, McpServerAction, McpServerAudit,
    McpServerAuditPhase, McpServerAuditRecord, McpServerCause, McpServerOutcome, ServerNames,
    AUTHORIZATION_HELD,
};
use nessa_telemetry::{Fact, Run};
use serde_json::{json, Value};
use std::{io::Write, path::PathBuf, sync::Arc};

pub struct DurableMcpServerAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableMcpServerAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, AuditUnavailable> {
        create_directory(&directory).map_err(|_| AuditUnavailable)?;
        Ok(Self { directory, clock })
    }
}

fn server(server: &AuditedServer) -> Value {
    let mut value = json!({
        "name": server.name,
        "command": server.command.to_string_lossy(),
        "args": server.args,
        "enabled": server.enabled,
        "envNames": server.env_names,
    });
    if let Some(url) = &server.url {
        value["url"] = json!(url);
    }
    if let Some(id) = &server.remote_id {
        value["id"] = json!(id);
    }
    value
}

fn names(names: &ServerNames) -> Value {
    json!({
        "revision": names.revision,
        "names": names.names,
        "target": names.target.as_deref().map(server),
    })
}

fn stored(record: &McpServerAuditRecord) -> Value {
    let request = &record.request;
    let (phase, transition) = match &record.phase {
        McpServerAuditPhase::Requested if request.action == McpServerAction::Inspect => (
            "requested",
            json!({
                "revision": request.revision,
                "server": request.server.as_deref().map(server),
            }),
        ),
        McpServerAuditPhase::Requested => (
            "requested",
            json!({
                "requestedRevision": request.revision,
                "server": request.server.as_deref().map(server),
            }),
        ),
        McpServerAuditPhase::Outcome(McpServerOutcome::Applied {
            before,
            after,
            live_set,
            durable,
        }) => (
            "outcome",
            json!({
                "outcome": "applied",
                "before": names(before),
                "after": names(after),
                "liveSet": live(*live_set),
                "durable": durable,
            }),
        ),
        McpServerAuditPhase::Outcome(McpServerOutcome::Refused { reason, before }) => (
            "outcome",
            json!({"outcome": "refused", "reason": reason, "before": before.as_ref().map(names)}),
        ),
        McpServerAuditPhase::Outcome(McpServerOutcome::Failed { reason, before }) => (
            "outcome",
            json!({"outcome": "failed", "reason": reason, "before": before.as_ref().map(names)}),
        ),
        McpServerAuditPhase::Outcome(McpServerOutcome::InspectFailed { reason, started }) => (
            "outcome",
            json!({"outcome": "failed", "reason": reason, "started": started}),
        ),
        McpServerAuditPhase::Outcome(McpServerOutcome::Inspected { tools, cut }) => (
            "outcome",
            json!({
                "outcome": "inspected",
                "tools": tools,
                "cut": cut.map(cut_at),
            }),
        ),
    };
    let (cause, initiator) = match &record.cause {
        McpServerCause::CallerRequested(caller) => (
            "caller_requested",
            json!({
                "kind": "caller",
                "organizationId": caller.organization_id,
                "principalId": caller.principal_id,
                "credentialId": caller.credential_id,
            }),
        ),
        McpServerCause::GatewayStopping => ("gateway_stopping", json!({"kind": "system"})),
    };
    json!({
        "kind": "mcp_servers",
        "operationId": record.operation_id,
        "phase": phase,
        "action": match request.action {
            McpServerAction::Save => "save",
            McpServerAction::Remove => "remove",
            McpServerAction::Inspect => "inspect",
        },
        "target": {"name": request.target, "previousName": request.previous_name},
        "transition": transition,
        "cause": cause,
        "initiator": initiator,
    })
}

impl McpServerAudit for DurableMcpServerAudit {
    fn record(&self, record: &McpServerAuditRecord) -> Result<(), AuditUnavailable> {
        let phase = match record.phase {
            McpServerAuditPhase::Requested => "requested",
            McpServerAuditPhase::Outcome(_) => "outcome",
        };
        let id = format!("mcp-servers-{}-{phase}", record.operation_id);
        let mut value = stored(record);
        if let Value::Object(fields) = &mut value {
            fields.insert("recordId".into(), json!(id));
            fields.insert("observedAtMs".into(), json!(self.clock.unix_milliseconds()));
        }
        let mut file = PrivateTempFile::new_in(&self.directory).map_err(|_| AuditUnavailable)?;
        serde_json::to_writer(file.as_file_mut(), &value).map_err(|_| AuditUnavailable)?;
        file.as_file_mut()
            .write_all(b"\n")
            .and_then(|_| file.as_file().sync_all())
            .map_err(|_| AuditUnavailable)?;
        file.publish(&self.directory.join(format!("{id}.json")))
            .map_err(|_| AuditUnavailable)?;
        sync_directory(&self.directory).map_err(|_| AuditUnavailable)?;
        Run::here().raise(fact(record));
        Ok(())
    }
}

fn fact(record: &McpServerAuditRecord) -> Fact {
    use McpServerAction::{Inspect, Remove, Save};
    let action = record.request.action;
    let named = |save, remove, inspect| {
        Fact::new(match action {
            Save => save,
            Remove => remove,
            Inspect => inspect,
        })
    };
    let failed = |reason| {
        named(
            "mcp_server.save_failed",
            "mcp_server.remove_failed",
            "mcp_server.inspect_failed",
        )
        .word("failure", reason)
    };
    let outcome = match &record.phase {
        McpServerAuditPhase::Requested => {
            return named(
                "mcp_server.save_requested",
                "mcp_server.remove_requested",
                "mcp_server.inspect_requested",
            )
        }
        McpServerAuditPhase::Outcome(outcome) => outcome,
    };
    match outcome {
        McpServerOutcome::Applied {
            live_set, durable, ..
        } => named(
            "mcp_server.saved",
            "mcp_server.removed",
            "mcp_server.inspected",
        )
        .word("live_set", live(*live_set))
        .word("durable", yes_or_no(*durable)),
        McpServerOutcome::Refused { reason, .. } => named(
            "mcp_server.save_refused",
            "mcp_server.remove_refused",
            "mcp_server.inspect_failed",
        )
        .word("failure", reason),
        McpServerOutcome::Failed {
            reason: AUTHORIZATION_HELD,
            ..
        } => named(
            "mcp_server.saved_not_in_use",
            "mcp_server.removed_not_shut_out",
            "mcp_server.inspect_failed",
        )
        .word("failure", AUTHORIZATION_HELD),
        McpServerOutcome::Failed { reason, .. } => failed(reason),
        McpServerOutcome::InspectFailed { reason, started } => {
            failed(reason).word("started", yes_or_no(*started))
        }
        McpServerOutcome::Inspected { tools, cut } => {
            let inspected = Fact::new("mcp_server.inspected")
                .number("tools", u64::try_from(*tools).unwrap_or(u64::MAX));
            match cut {
                Some(cut) => inspected.word("cut", cut_at(*cut)),
                None => inspected,
            }
        }
    }
}

fn yes_or_no(is: bool) -> &'static str {
    if is {
        "yes"
    } else {
        "no"
    }
}

fn live(set: LiveSetOutcome) -> &'static str {
    match set {
        LiveSetOutcome::Replaced => "replaced",
        LiveSetOutcome::Withdrawn => "withdrawn",
        LiveSetOutcome::Kept => "kept",
    }
}

fn cut_at(cut: InspectCut) -> &'static str {
    match cut {
        InspectCut::Tools => "tools",
        InspectCut::Ui => "ui",
        InspectCut::Bytes => "bytes",
        InspectCut::Stopping => "stopping",
    }
}
