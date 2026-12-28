use super::{
    audit_diagnostics::{observe_io, unavailable},
    audit_mapping::record_value,
};
use nessa_agent_ports::agent_execution::{
    agents::{AgentError, AgentFuture},
    executions::{ExecutionAudit, ExecutionAuditRecord, TurnResumption},
};
use nessa_auth_ports::application::ports::Clock;
use nessa_local_storage::{
    create_directory, open, physical_operation::Worker, sync_directory, OpenMode, PrivateTempFile,
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    io::{ErrorKind, Read, Result as IoResult, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};
use uuid::Uuid;

pub trait ExecutionAuditFileWriter: Send + Sync {
    fn write(&self, path: &Path, bytes: &[u8]) -> Result<(), AgentError>;

    fn write_once(&self, _path: &Path, _bytes: &[u8]) -> Result<(), AgentError> {
        Err(AgentError::AuditFailure)
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct PreparedDecisionReceipt {
    record_id: String,
    writer_id: String,
    #[serde(rename = "sequence")]
    _sequence: u64,
    #[serde(rename = "observedAtMs")]
    _observed_at_ms: u64,
    record: Box<serde_json::value::RawValue>,
}

struct PrivateExecutionAuditFileWriter;

impl ExecutionAuditFileWriter for PrivateExecutionAuditFileWriter {
    fn write_once(&self, path: &Path, bytes: &[u8]) -> Result<(), AgentError> {
        let directory = path.parent().ok_or(AgentError::AuditFailure)?;
        let expected: PreparedDecisionReceipt =
            serde_json::from_slice(bytes).map_err(|_| AgentError::AuditFailure)?;
        let acknowledge = || -> Result<(), AgentError> {
            let mut file = open(path, OpenMode::ReadWrite).map_err(|_| AgentError::AuditFailure)?;
            let bound = bytes.len().saturating_add(4096);
            if file.metadata().map_err(|_| AgentError::AuditFailure)?.len() > bound as u64 {
                return Err(AgentError::AuditFailure);
            }
            let mut stored = Vec::new();
            (&mut file)
                .take(bound as u64 + 1)
                .read_to_end(&mut stored)
                .map_err(|_| AgentError::AuditFailure)?;
            let value: PreparedDecisionReceipt =
                serde_json::from_slice(&stored).map_err(|_| AgentError::AuditFailure)?;
            if value.record.get() != expected.record.get()
                || value.record_id != expected.record_id
                || Uuid::parse_str(&value.writer_id).is_err()
            {
                return Err(AgentError::AuditFailure);
            }
            file.sync_all().map_err(|_| AgentError::AuditFailure)?;
            sync_directory(directory).map_err(|_| AgentError::AuditFailure)
        };
        match open(path, OpenMode::ReadNonblocking) {
            Ok(_) => return acknowledge(),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(_) => return Err(AgentError::AuditFailure),
        }
        let mut file = PrivateTempFile::new_in(directory).map_err(|_| AgentError::AuditFailure)?;
        file.as_file_mut()
            .write_all(bytes)
            .map_err(|_| AgentError::AuditFailure)?;
        file.as_file_mut()
            .write_all(b"\n")
            .map_err(|_| AgentError::AuditFailure)?;
        file.as_file()
            .sync_all()
            .map_err(|_| AgentError::AuditFailure)?;
        match file.publish(path) {
            Ok(()) => sync_directory(directory).map_err(|_| AgentError::AuditFailure),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => acknowledge(),
            Err(_) => Err(AgentError::AuditFailure),
        }
    }
    fn write(&self, path: &Path, bytes: &[u8]) -> Result<(), AgentError> {
        let directory = path.parent().ok_or_else(|| failure("parent"))?;
        let commit = || -> IoResult<()> {
            let mut file = observe_io(
                "execution",
                "create_temp",
                PrivateTempFile::new_in(directory),
            )?;
            observe_io(
                "execution",
                "write_record",
                file.as_file_mut().write_all(bytes),
            )?;
            observe_io(
                "execution",
                "write_newline",
                file.as_file_mut().write_all(b"\n"),
            )?;
            observe_io("execution", "sync_file", file.as_file().sync_all())?;
            observe_io("execution", "persist", file.persist(path))?;
            observe_io("execution", "sync_directory", sync_directory(directory))
        };
        commit().map_err(|_| AgentError::AuditFailure)
    }
}

pub struct DurableExecutionAudit {
    state: Arc<AuditState>,
    worker: Worker,
}

struct AuditState {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
    writer: Arc<dyn ExecutionAuditFileWriter>,
    writer_id: String,
    sequence: AtomicU64,
}

impl DurableExecutionAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, AgentError> {
        Self::with_writer(directory, clock, Arc::new(PrivateExecutionAuditFileWriter))
    }

    pub fn with_writer(
        directory: PathBuf,
        clock: Arc<dyn Clock>,
        writer: Arc<dyn ExecutionAuditFileWriter>,
    ) -> Result<Self, AgentError> {
        observe_io(
            "execution",
            "create_directory",
            create_directory(&directory),
        )
        .map_err(|_| AgentError::AuditFailure)?;
        Ok(Self {
            state: Arc::new(AuditState {
                directory,
                clock,
                writer,
                writer_id: Uuid::new_v4().to_string(),
                sequence: AtomicU64::new(0),
            }),
            worker: Worker::new(),
        })
    }
}

impl ExecutionAudit for DurableExecutionAudit {
    fn record(&self, record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async move {
            let admission = self
                .worker
                .admit()
                .await
                .map_err(|_| failure("admission"))?;
            let state = self.state.clone();
            admission
                .submit(move || {
                    let stable = match &record {
                        ExecutionAuditRecord::TurnResumed(record)
                            if record.resumption() == &TurnResumption::Declined =>
                        {
                            let key = serde_json::to_vec(&(
                                record.session_id().as_str(),
                                record.execution_id().as_str(),
                            ))
                            .map_err(|_| AgentError::AuditFailure)?;
                            Some(format!("decline-{:x}", Sha256::digest(key)))
                        }
                        ExecutionAuditRecord::QueueSettled(record)
                            if record.after() == nessa_agent_domain::agent_execution::executions::InvocationStage::Cancelled =>
                        {
                            let key = serde_json::to_vec(&(record.session_id().as_str(), record.execution_id().as_str()))
                                .map_err(|_| AgentError::AuditFailure)?;
                            Some(format!("cancellation-{:x}", Sha256::digest(key)))
                        }
                        _ => None,
                    };
                    let id = stable.clone().unwrap_or_else(|| Uuid::new_v4().to_string());
                    let _span = tracing::error_span!(
                        "execution_audit", record_id = %id, writer_id = %state.writer_id
                    )
                    .entered();
                    let value = json!({
                        "recordId": id,
                        "writerId": state.writer_id,
                        "sequence": state.sequence.fetch_add(1, Ordering::SeqCst),
                        "observedAtMs": state.clock.unix_milliseconds(),
                        "record": record_value(&record),
                    });
                    let bytes = serde_json::to_vec(&value).map_err(|_| failure("encode"))?;
                    let path = state.directory.join(format!("{id}.json"));
                    match stable {
                        Some(_) => state.writer.write_once(&path, &bytes),
                        None => state.writer.write(&path, &bytes),
                    }
                    .map_err(|_| failure("writer"))
                })
                .await
                .map_err(|_| failure("worker"))?
        })
    }
}

fn failure(phase: &'static str) -> AgentError {
    unavailable("execution", phase);
    AgentError::AuditFailure
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/audit.rs"]
mod tests;

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/audit_diagnostics.rs"]
mod diagnostics_tests;
