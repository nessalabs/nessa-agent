use std::{
    fs::OpenOptions,
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use nessa_sandbox::application::{
    EgressConnectionEvent, EgressDecisionEvent, SandboxAudit, SandboxAuditError, SandboxAuditEvent,
    UploadEnd, UploadEndedEvent,
};

/// Durable append-only JSONL audit sink for sandbox lifecycle, upload, and egress events.
#[derive(Clone)]
pub(super) struct DurableSandboxAudit {
    path: PathBuf,
    write_lock: Arc<Mutex<()>>,
}

impl DurableSandboxAudit {
    pub(super) fn open(path: PathBuf) -> Result<Self, SandboxAuditError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                nessa_local_storage::create_directory(parent)
                    .map_err(|error| SandboxAuditError(format!("create audit directory: {error}")))?;
            }
        }
        let sink = Self {
            path,
            write_lock: Arc::new(Mutex::new(())),
        };
        sink.open_file()?;
        Ok(sink)
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    fn open_file(&self) -> Result<std::fs::File, SandboxAuditError> {
        let mut options = OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
        }
        options
            .open(&self.path)
            .map_err(|error| SandboxAuditError(format!("open {}: {error}", self.path.display())))
    }

    fn append(&self, entry: &serde_json::Value) -> Result<(), SandboxAuditError> {
        let mut line = serde_json::to_vec(entry)
            .map_err(|error| SandboxAuditError(format!("serialize audit entry: {error}")))?;
        line.push(b'\n');
        let _guard = self.write_lock.lock().unwrap_or_else(PoisonError::into_inner);
        let mut file = self.open_file()?;
        file.write_all(&line)
            .and_then(|()| file.sync_data())
            .map_err(|error| SandboxAuditError(format!("write {}: {error}", self.path.display())))
    }
}

fn recorded_at_ms() -> u64 {
    nessa_timer::clock::wall_now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX))
}

impl SandboxAudit for DurableSandboxAudit {
    fn record(&self, event: SandboxAuditEvent) -> Result<(), SandboxAuditError> {
        let entry = serde_json::json!({
            "kind": "sandbox_action",
            "recordedAtMs": recorded_at_ms(),
            "sandbox": format!("{:?}", event.sandbox),
            "action": format!("{:?}", event.action),
            "initiator": format!("{:?}", event.initiator),
            "epoch": event.epoch.get(),
            "before": event.before.map(|record| format!("{record:?}")),
            "after": event.after.map(|record| format!("{record:?}")),
            "revision": event.revision.map(|rev| rev.get()),
            "instance": format!("{:?}", event.instance),
            "effect": event.effect.map(|effect| format!("{effect:?}")),
        });
        self.append(&entry)
    }

    fn egress(&self, event: EgressDecisionEvent) -> Result<(), SandboxAuditError> {
        let entry = serde_json::json!({
            "kind": "egress_decision",
            "recordedAtMs": recorded_at_ms(),
            "conversation": event.conversation,
            "candidate": format!("{:?}", event.candidate),
            "verdict": format!("{:?}", event.verdict),
        });
        self.append(&entry)
    }

    fn upload_ended(&self, event: UploadEndedEvent) -> Result<(), SandboxAuditError> {
        let (cause, instance, why) = match &event.end {
            UploadEnd::Abandoned { instance, why } => (
                "abandoned",
                Some(format!("{instance:?}")),
                Some(why.as_str()),
            ),
            UploadEnd::Unnamed => ("unnamed", None, None),
        };
        let entry = serde_json::json!({
            "kind": "upload_ended",
            "recordedAtMs": recorded_at_ms(),
            "upload": event.upload,
            "cause": cause,
            "instance": instance,
            "why": why,
            "initiator": format!("{:?}", event.initiator),
            "epoch": event.epoch.get(),
            "outcome": format!("{:?}", event.outcome),
        });
        self.append(&entry)
    }

    fn connection(&self, event: EgressConnectionEvent) -> Result<(), SandboxAuditError> {
        let report = event.report.clone();
        let conversation = event.conversation.clone();
        let entry = serde_json::json!({
            "kind": "egress_connection",
            "recordedAtMs": recorded_at_ms(),
            "conversation": conversation,
            "run": report.run,
            "host": report.host,
            "port": report.port,
            "allowed": report.allowed,
            "bytesUp": report.bytes_up,
            "bytesDown": report.bytes_down,
        });
        self.append(&entry)?;
        tracing::info!(
            %conversation,
            run = %report.run,
            host = %report.host,
            port = report.port,
            allowed = report.allowed,
            bytes_up = report.bytes_up,
            bytes_down = report.bytes_down,
            "sandbox egress connection"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_deployment::Epoch;
    use nessa_sandbox::application::{EffectOutcome, Initiator};

    #[test]
    fn durable_sandbox_audit_persists_upload_ended_across_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audit").join("sandbox-audit.jsonl");
        let audit = DurableSandboxAudit::open(path.clone()).unwrap();
        audit
            .upload_ended(UploadEndedEvent {
                upload: "snap-1".to_owned(),
                end: UploadEnd::Unnamed,
                initiator: Initiator::Leader,
                epoch: Epoch::new(3).unwrap(),
                outcome: EffectOutcome::Confirmed,
            })
            .unwrap();
        drop(audit);

        let lines: Vec<serde_json::Value> = std::fs::read_to_string(&path)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["kind"], "upload_ended");
        assert_eq!(lines[0]["upload"], "snap-1");
        assert_eq!(lines[0]["cause"], "unnamed");
        assert_eq!(lines[0]["epoch"], 3);
    }

    #[test]
    fn durable_sandbox_audit_fails_closed_when_path_is_a_directory() {
        let dir = tempfile::tempdir().unwrap();
        let err = DurableSandboxAudit::open(dir.path().to_path_buf())
            .err()
            .expect("directory path must fail");
        assert!(!err.0.is_empty());
    }
}
