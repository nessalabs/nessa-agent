use std::io::Write;

use nessa_deployment::application::{AuditEvent, AuditSink, Initiator};
use nessa_deployment::DeploymentId;
use nessa_sandbox::application::SandboxSecrets;

use crate::core::RunError;

const AUDIT_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

pub(crate) fn refused(error: &dyn std::fmt::Display) -> RunError {
    RunError::Agent(format!("nessa deployment: {error}"))
}

pub(crate) enum Owed<T> {
    Absent,
    Recorded,
    Unrecorded(T),
    Unreadable(String),
}

pub(crate) struct Written {
    pub(crate) fingerprint: String,
    pub(crate) initiator: String,
    pub(crate) epoch: u64,
    pub(crate) replaced: Option<String>,
}

pub(crate) trait OperatorSecret {
    type Set;
    const NAME: &'static str;
    const VERB: &'static str;
    const CAUSE: &'static str;
    const ACTION: &'static str;
    fn stored(secrets: &dyn SandboxSecrets) -> Result<Owed<Self::Set>, String>;
    fn written(set: &Self::Set) -> Written;
    fn described(set: &Self::Set, event: AuditEvent) -> AuditEvent;
    fn recorded(secrets: &dyn SandboxSecrets, fingerprint: &str) -> Result<(), String>;
}

pub(crate) async fn record<S: OperatorSecret>(
    deployment: &DeploymentId,
    set: &S::Set,
    secrets: &dyn SandboxSecrets,
    audit: &dyn AuditSink,
) -> Result<(), RunError> {
    let written = S::written(set);
    let unwritten = |error: &dyn std::fmt::Display| {
        refused(&format!(
            "the {} {} WAS {}, but its audit record was not written: {error}. Run the command again with --if-absent at its end to write the record; the stored {} stays as it is",
            S::NAME, written.fingerprint, S::VERB, S::NAME
        ))
    };
    let initiator = Initiator::recorded(&written.initiator).ok_or_else(|| {
        unwritten(&format!(
            "the stored {} does not name who {} it",
            S::NAME,
            S::VERB
        ))
    })?;
    let mut event = AuditEvent::new(S::ACTION, initiator)
        .with("deployment", deployment.as_str())
        .with("cause", S::CAUSE)
        .with("epoch", written.epoch.to_string())
        .with("fingerprint", written.fingerprint.clone());
    event = S::described(set, event);
    if let Some(replaced) = &written.replaced {
        event = event.with("replaced", replaced.clone());
    }
    match nessa_timer::clock::timeout(AUDIT_WAIT, audit.record(&event)).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => return Err(unwritten(&error)),
        Err(_) => return Err(unwritten(&"the audit store did not answer in time")),
    }
    S::recorded(secrets, &written.fingerprint).map_err(|error| {
        refused(&format!(
            "the {} {} is {} and its audit record is written, but it was not marked as recorded: {error}. Run the command again with --if-absent at its end; it writes the record once more",
            S::NAME, written.fingerprint, S::VERB
        ))
    })
}

pub(crate) enum Settled {
    Kept,
    Replace,
}

pub(crate) async fn settle_owed<S: OperatorSecret>(
    deployment: &DeploymentId,
    if_absent: bool,
    secrets: &dyn SandboxSecrets,
    audit: &dyn AuditSink,
    out: &mut dyn Write,
) -> Result<Settled, RunError> {
    let stored = S::stored(secrets).map_err(|error| {
        refused(&format!(
            "the stored {} was not read: {error}; nothing was changed",
            S::NAME
        ))
    })?;
    if let (Owed::Unreadable(why), true) = (&stored, if_absent) {
        return Err(refused(&format!(
            "the stored {} was not read: {why}; nothing was changed. Run the command without --if-absent to replace it",
            S::NAME
        )));
    }
    if let Owed::Unrecorded(earlier) = &stored {
        record::<S>(deployment, earlier, secrets, audit).await?;
        let _ = writeln!(
            out,
            "the audit record of the {} {}, {} earlier, was written",
            S::NAME,
            S::written(earlier).fingerprint,
            S::VERB
        );
    }
    if if_absent && !matches!(stored, Owed::Absent) {
        let _ = writeln!(
            out,
            "a {} is already stored for deployment {}; it was kept",
            S::NAME,
            deployment.as_str()
        );
        return Ok(Settled::Kept);
    }
    Ok(Settled::Replace)
}
