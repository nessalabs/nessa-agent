//! Authorization evidence on disk. A record names the server, the action,
//! whether it was the intent or the outcome, the generation, the resource
//! and the phase. It never contains a token.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use nessa_local_storage::physical_operation::Worker;
use nessa_telemetry::{Fact, Run};

use async_trait::async_trait;

use crate::application::team_credentials::{TeamAuditRecord, TeamCredentialAudit};
use crate::application::{AuditFailure, AuthAuditRecord, AuthorizationAudit};

pub struct FileAuthorizationAudit {
    state: Arc<AuditState>,
    worker: Worker,
    #[cfg(test)]
    probe: Arc<super::physical_tests::Probe>,
}

struct AuditState {
    path: PathBuf,
    lock: Mutex<()>,
    #[cfg(test)]
    gate: Option<Arc<super::physical_tests::Gate>>,
}

impl FileAuthorizationAudit {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            state: Arc::new(AuditState {
                path: path.into(),
                lock: Mutex::new(()),
                #[cfg(test)]
                gate: None,
            }),
            worker: Worker::new(),
            #[cfg(test)]
            probe: Arc::new(super::physical_tests::Probe::default()),
        }
    }
}

#[async_trait]
impl AuthorizationAudit for FileAuthorizationAudit {
    async fn record(&self, record: &AuthAuditRecord) -> Result<(), AuditFailure> {
        let permit = self.worker.admit().await.map_err(|_| AuditFailure)?;
        let state = self.state.clone();
        #[cfg(not(test))]
        let record = record.clone();
        #[cfg(test)]
        let record = self.probe.clone_input(|| record.clone());
        let run = Run::here();
        let operation = move || {
            state.record(&record)?;
            run.raise(fact(&record));
            Ok(())
        };
        #[cfg(test)]
        let operation = self.probe.wrap(operation);
        permit.submit(operation).await.map_err(|_| AuditFailure)?
    }
}

#[async_trait]
impl TeamCredentialAudit for FileAuthorizationAudit {
    async fn record_team(&self, record: &TeamAuditRecord) -> Result<(), AuditFailure> {
        let line = serde_json::to_vec(&serde_json::json!({
            "organization": record.organization,
            "connector": record.connector,
            "initiator": record.initiator,
            "action": record.action,
            "intent": record.intent,
            "generation": record.generation,
            "outcome": record.outcome,
        }))
        .map_err(|_| AuditFailure)?;
        let permit = self.worker.admit().await.map_err(|_| AuditFailure)?;
        let state = self.state.clone();
        let (run, fact) = (Run::here(), team_fact(record));
        permit
            .submit(move || {
                state.line(&line)?;
                run.raise(fact.clone());
                Ok(())
            })
            .await
            .map_err(|_| AuditFailure)?
    }
}

fn fact(record: &AuthAuditRecord) -> Fact {
    Fact::new(if record.intent {
        "tool_sign_in.step_requested"
    } else {
        "tool_sign_in.step_ended"
    })
    .word("act", record.action)
    .id("server", &record.server.to_string())
    .id("phase", &record.phase)
}

fn team_fact(record: &TeamAuditRecord) -> Fact {
    Fact::new(if record.intent {
        "team_sign_in.step_requested"
    } else {
        "team_sign_in.step_ended"
    })
    .word("act", record.action)
    .word("outcome", record.outcome)
}

impl AuditState {
    fn line(&self, bytes: &[u8]) -> Result<(), AuditFailure> {
        let _guard = self.lock.lock().map_err(|_| AuditFailure)?;
        append(&self.path, bytes)
    }

    fn record(&self, record: &AuthAuditRecord) -> Result<(), AuditFailure> {
        #[cfg(test)]
        if let Some(gate) = &self.gate {
            gate.enter();
        }
        let line = serde_json::json!({
            "server": record.server.to_string(),
            "action": record.action,
            "intent": record.intent,
            "generation": record.generation,
            "resource": record.resource,
            "phase": record.phase,
        });
        let bytes = serde_json::to_vec(&line).map_err(|_| AuditFailure)?;
        let path = self.path.clone();
        let _guard = self.lock.lock().map_err(|_| AuditFailure)?;
        append(&path, &bytes)
    }
}

fn append(path: &Path, line: &[u8]) -> Result<(), AuditFailure> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|_| AuditFailure)?;
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|_| AuditFailure)?;
    file.write_all(line).map_err(|_| AuditFailure)?;
    file.write_all(b"\n").map_err(|_| AuditFailure)?;
    file.sync_all().map_err(|_| AuditFailure)
}

#[cfg(test)]
mod tests;
