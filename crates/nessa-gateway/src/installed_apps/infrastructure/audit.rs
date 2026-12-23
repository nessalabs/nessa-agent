//! Durable evidence of each app install and uninstall, in
//! `<namespace>/conversations/audit/apps`: one private JSON file per record,
//! named by its operation and phase, published once and synced, as the voice
//! audit beside it is. The package's digest names what was installed; its
//! bytes are never copied here.
use std::{io::Write, path::PathBuf, sync::Arc};

use nessa_auth::application::ports::Clock;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use serde_json::{json, Value};

use nessa_apps_core::setup::SetupStep;

use crate::installed_apps::application::{
    step_name, AppsAudit, AppsCause, AppsEvent, AppsRecord, AuditUnavailable, UpdateApprover,
};

pub struct DurableAppsAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableAppsAudit {
    /// The audit in `directory`, created private by its first record.
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Self {
        Self { directory, clock }
    }
}

fn switch(on: bool) -> &'static str {
    if on {
        "on"
    } else {
        "off"
    }
}

fn approver_name(approver: UpdateApprover) -> &'static str {
    match approver {
        UpdateApprover::SignatureCheck => "signature_check",
        UpdateApprover::Person => "person",
    }
}

/// The record's phase in its file name, and what it holds.
fn stored(record: &AppsRecord) -> (&'static str, Value) {
    let (phase, kind, details) = match &record.event {
        AppsEvent::InstallRequested {
            digest,
            package_version,
            trust,
            turned_off,
            sidebar,
        } => (
            "requested",
            "app_install",
            json!({ "digest": digest, "packageVersion": package_version, "trust": trust, "turnedOff": turned_off, "sidebar": sidebar, "before": "absent" }),
        ),
        AppsEvent::Installed { digest } => (
            "installed",
            "app_install",
            json!({ "digest": digest, "after": "installed" }),
        ),
        AppsEvent::InstallFailed { reason } => (
            "failed",
            "app_install",
            json!({ "reason": reason, "after": "absent" }),
        ),
        AppsEvent::UpdateAsked {
            from_digest,
            digest,
            package_version,
            trust,
            installed_trust,
            widened,
        } => (
            "asked",
            "app_update",
            json!({ "before": from_digest, "digest": digest, "packageVersion": package_version, "trust": trust, "installedTrust": installed_trust, "widened": widened, "after": from_digest }),
        ),
        AppsEvent::UpdateRequested {
            from_digest,
            digest,
            package_version,
            trust,
            installed_trust,
            widened,
            approved_by,
            turned_off,
        } => (
            "requested",
            "app_update",
            json!({ "before": from_digest, "digest": digest, "packageVersion": package_version, "trust": trust, "installedTrust": installed_trust, "widened": widened, "approvedBy": approver_name(*approved_by), "turnedOff": turned_off }),
        ),
        AppsEvent::Updated {
            from_digest,
            digest,
            generation,
        } => (
            "updated",
            "app_update",
            json!({ "before": from_digest, "after": digest, "generation": generation }),
        ),
        AppsEvent::UpdateFailed {
            from_digest,
            digest,
            reason,
        } => (
            "failed",
            "app_update",
            json!({ "before": from_digest, "requested": digest, "after": from_digest, "reason": reason }),
        ),
        AppsEvent::UninstallRequested { package_version } => (
            "requested",
            "app_uninstall",
            json!({ "packageVersion": package_version, "before": "installed" }),
        ),
        AppsEvent::Uninstalled => ("uninstalled", "app_uninstall", json!({ "after": "absent" })),
        AppsEvent::PermissionChangeRequested {
            permission,
            before,
            on,
            also,
        } => (
            "requested",
            "app_permission",
            json!({ "permission": permission, "also": also, "before": switch(*before), "after": switch(*on) }),
        ),
        AppsEvent::PermissionChanged {
            permission,
            before,
            on,
            also,
            generation,
        } => (
            "permission_changed",
            "app_permission",
            json!({ "permission": permission, "also": also, "before": switch(*before), "after": switch(*on), "generation": generation }),
        ),
        AppsEvent::PermissionChangeFailed {
            permission,
            before,
            on,
            also,
            reason,
            stored,
        } => (
            "failed",
            "app_permission",
            json!({ "permission": permission, "also": also, "before": switch(*before), "asked": switch(*on), "after": switch(if *stored { *on } else { *before }), "reason": reason }),
        ),
        AppsEvent::SetupStepped { step, made } => (
            match step {
                SetupStep::Row => "setup_row",
                SetupStep::Project => "setup_project",
                SetupStep::Live => "setup_live",
            },
            "app_setup",
            json!({ "after": step_name(*step), "made": made }),
        ),
        AppsEvent::SetupFailed { reason } => {
            ("setup_failed", "app_setup", json!({ "reason": reason }))
        }
        AppsEvent::RecordDeleteRequested { key, revision } => (
            "requested",
            "app_record_delete",
            json!({ "key": key, "before": revision, "after": "absent" }),
        ),
        AppsEvent::RecordDeleted { key, revision } => (
            "deleted",
            "app_record_delete",
            json!({ "key": key, "before": revision, "after": "absent" }),
        ),
        AppsEvent::RecordDeleteFailed {
            key,
            revision,
            reason,
        } => (
            "failed",
            "app_record_delete",
            json!({ "key": key, "before": revision, "reason": reason }),
        ),
        AppsEvent::UninstallFailed { reason } => (
            "failed",
            "app_uninstall",
            json!({ "reason": reason, "after": "installed" }),
        ),
        AppsEvent::CredentialIssued {
            credential_id,
            capabilities,
            generation,
        } => (
            "issued",
            "app_credential",
            json!({ "credentialId": credential_id, "capabilities": capabilities, "generation": generation }),
        ),
        AppsEvent::CredentialsRevoked { revoked } => {
            ("revoked", "app_credential", json!({ "revoked": revoked }))
        }
        AppsEvent::ConversationsStopped => ("stopped", "app_conversations", json!({})),
        AppsEvent::ConversationsErased => ("erased", "app_conversations", json!({})),
        AppsEvent::ProjectRemoved { project, chats } => (
            "removed",
            "app_project",
            json!({ "project": project, "chats": chats, "before": "present", "after": "absent" }),
        ),
        AppsEvent::MountChangeRequested { before, sidebar } => (
            "requested",
            "app_mount",
            json!({ "before": before, "after": sidebar }),
        ),
        AppsEvent::MountChanged { before, sidebar } => (
            if *sidebar { "mounted" } else { "unmounted" },
            "app_mount",
            json!({ "before": before, "after": sidebar, "sidebar": sidebar }),
        ),
        AppsEvent::MountChangeFailed {
            before,
            sidebar,
            reason,
        } => (
            "failed",
            "app_mount",
            json!({ "before": before, "requested": sidebar, "after": before, "reason": reason }),
        ),
        AppsEvent::ApprovalChangeRequested {
            digest,
            before,
            approved,
        } => (
            "requested",
            "app_team_approval",
            json!({ "digest": digest, "before": before, "after": approved }),
        ),
        AppsEvent::ApprovalChanged {
            digest,
            before,
            approved,
        } => (
            if *approved { "approved" } else { "unapproved" },
            "app_team_approval",
            json!({ "digest": digest, "before": before, "after": approved }),
        ),
        AppsEvent::ApprovalChangeFailed {
            digest,
            before,
            approved,
            reason,
        } => (
            "failed",
            "app_team_approval",
            json!({ "digest": digest, "before": before, "requested": approved, "after": before, "reason": reason }),
        ),
        AppsEvent::ApprovalDropped { digest } => (
            "dropped",
            "app_team_approval",
            json!({ "digest": digest, "before": true, "after": false }),
        ),
        AppsEvent::TrustLowered {
            install_id,
            package_version,
            before,
            after,
        } => (
            "trust_lowered",
            "app_trust",
            json!({ "installId": install_id, "packageVersion": package_version, "before": before, "after": after }),
        ),
        AppsEvent::PermissionsRenamed {
            install_id,
            requested,
            turned_off,
        } => (
            "permissions_renamed",
            "app_permission",
            json!({
                "installId": install_id,
                "before": { "requested": requested.0, "turnedOff": turned_off.0 },
                "after": { "requested": requested.1, "turnedOff": turned_off.1 },
            }),
        ),
        AppsEvent::SourceBlockRequested {
            source,
            before,
            blocked,
        } => (
            "requested",
            "app_source_block",
            json!({ "source": source, "before": before, "after": blocked }),
        ),
        AppsEvent::SourceBlockChanged {
            source,
            before,
            blocked,
            ended,
        } => (
            if *blocked { "blocked" } else { "unblocked" },
            "app_source_block",
            json!({ "source": source, "before": before, "after": blocked, "ended": ended }),
        ),
        AppsEvent::SourceBlockFailed {
            source,
            before,
            blocked,
            stored,
            ended,
            failed,
            reason,
        } => (
            "failed",
            "app_source_block",
            json!({ "source": source, "before": before, "requested": blocked, "after": if *stored { *blocked } else { *before }, "ended": ended, "failed": failed, "reason": reason }),
        ),
    };
    let (cause, blocked_source) = match &record.cause {
        AppsCause::CallerRequested => ("caller_requested", None),
        AppsCause::SourceBlocked { source } => ("source_blocked", Some(source.as_str())),
        AppsCause::StoreUpgraded => ("store_upgraded", None),
    };
    let initiator = match &record.cause {
        AppsCause::StoreUpgraded => json!({ "kind": "system" }),
        AppsCause::CallerRequested | AppsCause::SourceBlocked { .. } => json!({
            "kind": "caller",
            "organizationId": record.caller.organization_id,
            "principalId": record.caller.principal_id,
            "credentialId": record.caller.credential_id,
        }),
    };
    let mut value = json!({
            "kind": kind,
            "operationId": record.operation_id,
            "requestId": record.request_id,
            "appId": (!record.app_id.is_empty()).then_some(&record.app_id),
            "phase": phase,
            "details": details,
            "cause": cause,
            "initiator": initiator,
    });
    if let (Some(source), Value::Object(fields)) = (blocked_source, &mut value) {
        fields.insert("blockedSource".into(), json!(source));
    }
    (phase, value)
}

impl AppsAudit for DurableAppsAudit {
    fn record(&self, record: &AppsRecord) -> Result<(), AuditUnavailable> {
        let (phase, mut value) = stored(record);
        create_directory(&self.directory).map_err(|_| AuditUnavailable)?;
        let id = format!("app-{}-{phase}", record.operation_id);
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
        let path = self.directory.join(format!("{id}.json"));
        match file.publish(&path) {
            Ok(()) => {}
            Err(error)
                if error.kind() == std::io::ErrorKind::AlreadyExists
                    && same_record(&path, phase, &value) => {}
            Err(_) => return Err(AuditUnavailable),
        }
        sync_directory(&self.directory).map_err(|_| AuditUnavailable)
    }
}

fn same_record(path: &std::path::Path, phase: &str, value: &Value) -> bool {
    let may_repeat = value.get("kind") == Some(&json!("app_setup"))
        || ["dropped", "trust_lowered", "uninstalled"].contains(&phase);
    if !may_repeat {
        return false;
    }
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    let Ok(kept) = serde_json::from_str::<Value>(&text) else {
        return false;
    };
    let comparable = |record: &Value| {
        let mut record = record.clone();
        if let Value::Object(fields) = &mut record {
            fields.remove("recordId");
            fields.remove("observedAtMs");
            if let Some(Value::Object(initiator)) = fields.get_mut("initiator") {
                initiator.remove("credentialId");
            }
        }
        record
    };
    comparable(&kept) == comparable(value)
}
