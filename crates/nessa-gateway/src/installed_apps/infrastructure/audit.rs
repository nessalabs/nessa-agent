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
    step_name, AppsAudit, AppsEvent, AppsRecord, AuditUnavailable,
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
        } => (
            "requested",
            "app_permission",
            json!({ "permission": permission, "before": switch(*before), "after": switch(*on) }),
        ),
        AppsEvent::PermissionChanged {
            permission,
            before,
            on,
            generation,
        } => (
            "permission_changed",
            "app_permission",
            json!({ "permission": permission, "before": switch(*before), "after": switch(*on), "generation": generation }),
        ),
        AppsEvent::PermissionChangeFailed {
            permission,
            before,
            on,
            reason,
            stored,
        } => (
            "failed",
            "app_permission",
            json!({ "permission": permission, "before": switch(*before), "asked": switch(*on), "after": switch(if *stored { *on } else { *before }), "reason": reason }),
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
    };
    (
        phase,
        json!({
            "kind": kind,
            "operationId": record.operation_id,
            "requestId": record.request_id,
            "appId": record.app_id,
            "phase": phase,
            "details": details,
            "cause": "caller_requested",
            "initiator": {
                "kind": "caller",
                "organizationId": record.caller.organization_id,
                "principalId": record.caller.principal_id,
                "credentialId": record.caller.credential_id,
            },
        }),
    )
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
                    && same_record(&path, &value) => {}
            Err(_) => return Err(AuditUnavailable),
        }
        sync_directory(&self.directory).map_err(|_| AuditUnavailable)
    }
}

fn same_record(path: &std::path::Path, value: &Value) -> bool {
    if value.get("kind") != Some(&json!("app_setup")) {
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
