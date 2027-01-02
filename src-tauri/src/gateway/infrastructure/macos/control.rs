#![allow(clippy::disallowed_types)]
use super::startup::{
    diagnose, log_tail, parse_last_exit, recorded_failure, LastExit, RecordedFailure,
};
use crate::gateway::domain::value_objects::LifecycleCommandResult;
use crate::gateway::infrastructure::retirement::refusal_read;
pub(super) use crate::gateway::infrastructure::retirement::RetirementFailure;
use nessa_local_storage::OpenMode;
use serde::{Deserialize, Deserializer};
use std::{
    fs::File,
    io::{Error, ErrorKind, Read, Write},
    net::TcpStream,
    os::fd::AsRawFd,
    path::Path,
    process::{Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::gateway::infrastructure) struct ManagedRuntime {
    pub fingerprint: String,
    pub generation: String,
    pub instance: String,
    pub pid: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::gateway::infrastructure) enum Health {
    Legacy,
    Managed(ManagedRuntime),
}
#[derive(Clone, Copy, Debug)]
pub(super) enum Registration {
    Unloaded,
    Loaded,
}
pub(in crate::gateway::infrastructure) struct ServiceStatus {
    pub loaded: bool,
    pub pid: Option<u32>,
    pub process_identity_known: bool,
    pub last_exit: LastExit,
}
#[derive(Debug, PartialEq, Eq)]
pub(super) enum ServiceState {
    Unloaded,
    ManagedCurrent(ManagedRuntime),
    ManagedStale(ManagedRuntime),
    LegacyExactService,
    ForeignPort,
    UnavailableLoadedService,
}
pub(super) fn classify(
    registration: Registration,
    loaded_pid: Option<u32>,
    definition_matches: bool,
    running: Option<Health>,
    expected: (&str, &str),
    port_occupied: bool,
    legacy_listener: Option<u32>,
) -> ServiceState {
    if matches!(registration, Registration::Unloaded) {
        return if port_occupied {
            ServiceState::ForeignPort
        } else {
            ServiceState::Unloaded
        };
    }
    let Some(pid) = loaded_pid else {
        return ServiceState::UnavailableLoadedService;
    };
    match running {
        Some(Health::Managed(runtime)) if runtime.pid == pid => {
            if runtime.fingerprint == expected.0
                && runtime.generation == expected.1
                && definition_matches
            {
                ServiceState::ManagedCurrent(runtime)
            } else {
                ServiceState::ManagedStale(runtime)
            }
        }
        Some(Health::Legacy) if legacy_listener == Some(pid) => ServiceState::LegacyExactService,
        Some(_) => ServiceState::ForeignPort,
        None => ServiceState::UnavailableLoadedService,
    }
}
pub(super) fn service_status(service: &str) -> Result<ServiceStatus, String> {
    let output = bounded_output(
        Command::new("/bin/launchctl")
            .args(["print", service])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
        LAUNCHCTL_DEADLINE,
    )?;
    if !output.status.success() {
        return Ok(ServiceStatus {
            loaded: false,
            pid: None,
            process_identity_known: true,
            last_exit: LastExit::Unknown,
        });
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let process = parse_service_process(&text);
    Ok(ServiceStatus {
        loaded: true,
        pid: process.as_ref().ok().copied().flatten(),
        process_identity_known: process.is_ok(),
        last_exit: parse_last_exit(&text),
    })
}
fn parse_service_process(text: &str) -> Result<Option<u32>, ()> {
    let mut depth = 0usize;
    let mut pid = None;
    let mut saw_root = false;
    for line in text.lines().map(str::trim) {
        if let Some(value) = line.strip_prefix("pid = ") {
            if depth != 1 || pid.is_some() {
                return Err(());
            }
            pid = Some(parse_pid(value).ok_or(())?);
        }
        if line.ends_with("{") {
            if depth == 0 {
                if saw_root {
                    return Err(());
                }
                saw_root = true;
            }
            depth = depth.checked_add(1).ok_or(())?;
        }
        if line == "}" {
            depth = depth.checked_sub(1).ok_or(())?;
        }
    }
    if depth == 0 && saw_root {
        Ok(pid)
    } else {
        Err(())
    }
}
fn parse_pid(text: &str) -> Option<u32> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse::<u32>().ok().filter(|pid| *pid > 0)
}
pub(super) fn legacy_listener_pid(port: u16) -> Option<u32> {
    let output = Command::new("/usr/sbin/lsof")
        .args(["-nP", &format!("-iTCP:{port}"), "-sTCP:LISTEN", "-t"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_listener_pid(std::str::from_utf8(&output.stdout).ok()?)
}
fn parse_listener_pid(text: &str) -> Option<u32> {
    let mut pid = None;
    for line in text.lines() {
        let candidate = parse_pid(line.trim())?;
        if pid.is_some_and(|previous| previous != candidate) {
            return None;
        }
        pid = Some(candidate);
    }
    pid
}

pub(super) struct NamespaceLock(File);
impl std::os::fd::AsRawFd for NamespaceLock {
    fn as_raw_fd(&self) -> std::os::fd::RawFd {
        self.0.as_raw_fd()
    }
}
impl Drop for NamespaceLock {
    fn drop(&mut self) {
        if unsafe { libc::flock(self.0.as_raw_fd(), libc::LOCK_UN) } != 0 {
            crate::host_log::warn(format!(
                "could not release the gateway reconciliation lock: {}",
                Error::last_os_error()
            ));
        }
    }
}
pub(super) fn lock_namespace(data: &Path) -> Result<NamespaceLock, String> {
    let file =
        nessa_local_storage::open(&data.join("gateway-upgrade.lock"), OpenMode::OpenOrCreate)
            .map_err(|e| e.to_string())?;
    let deadline = nessa_timer::clock::os::now() + Duration::from_secs(120);
    loop {
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            return Ok(NamespaceLock(file));
        }
        let error = Error::last_os_error();
        if error.kind() != ErrorKind::WouldBlock || nessa_timer::clock::os::now() >= deadline {
            return Err(format!(
                "Cannot acquire gateway reconciliation lock: {error}"
            ));
        }
        nessa_timer::clock::os::sleep(Duration::from_millis(50));
    }
}
pub(super) fn bootout(service: &str) -> LifecycleCommandResult {
    bootout_answer(
        service,
        bounded_output(
            Command::new("/bin/launchctl")
                .args(["bootout", service])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped()),
            LAUNCHCTL_DEADLINE,
        ),
    )
}
pub(super) fn bootout_answer(
    service: &str,
    answer: Result<Output, BoundedOutputError>,
) -> LifecycleCommandResult {
    match answer {
        Err(error @ BoundedOutputError::Deadline(_)) => {
            LifecycleCommandResult::Indeterminate(error.to_string())
        }
        Err(BoundedOutputError::Run(error)) => LifecycleCommandResult::Failed(error),
        Ok(output) if matches!(output.status.code(), Some(0 | libc::EINPROGRESS)) => {
            LifecycleCommandResult::Accepted
        }
        Ok(output) => LifecycleCommandResult::Rejected(format!(
            "launchctl bootout {service}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )),
    }
}
pub(super) const LAUNCHCTL_DEADLINE: Duration = Duration::from_secs(30);
pub(super) const UNLOAD_DEADLINE: Duration = Duration::from_secs(40);

pub(super) struct Unload {
    pub(super) command: LifecycleCommandResult,
    pub(super) dropped: Result<(), String>,
}

pub(super) fn unload(launchctl: &dyn super::Launchctl, service: &str, within: Duration) -> Unload {
    let command = launchctl.bootout(service);
    let dropped = wait_until_dropped(launchctl, service, &command, within);
    Unload { command, dropped }
}

fn wait_until_dropped(
    launchctl: &dyn super::Launchctl,
    service: &str,
    command: &LifecycleCommandResult,
    within: Duration,
) -> Result<(), String> {
    let deadline = nessa_timer::clock::os::now() + within;
    while launchctl.status(service)?.loaded {
        if let LifecycleCommandResult::Rejected(error) | LifecycleCommandResult::Failed(error) =
            command
        {
            return Err(error.clone());
        }
        if nessa_timer::clock::os::now() >= deadline {
            return Err(format!(
                "launchd still lists {service} {} s after it was told to unload it",
                within.as_secs()
            ));
        }
        nessa_timer::clock::os::sleep(Duration::from_millis(20));
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum BoundedOutputError {
    Deadline(Duration),
    Run(String),
}
impl std::fmt::Display for BoundedOutputError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Deadline(deadline) => write!(
                output,
                "launchctl did not finish within {} s",
                deadline.as_secs()
            ),
            Self::Run(error) => output.write_str(error),
        }
    }
}
impl From<BoundedOutputError> for String {
    fn from(error: BoundedOutputError) -> Self {
        error.to_string()
    }
}

pub(super) fn bounded_output(
    command: &mut Command,
    deadline: Duration,
) -> Result<Output, BoundedOutputError> {
    let run = |error: String| BoundedOutputError::Run(error);
    let mut child = command.spawn().map_err(|error| run(error.to_string()))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| run("launchctl stdout unavailable".into()))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| run("launchctl stderr unavailable".into()))?;
    let stdout = thread::spawn(move || {
        let mut bytes = Vec::new();
        let mut output = stdout;
        output.read_to_end(&mut bytes).map(|_| bytes)
    });
    let stderr = thread::spawn(move || {
        let mut bytes = Vec::new();
        let mut output = stderr;
        output.read_to_end(&mut bytes).map(|_| bytes)
    });
    let until = nessa_timer::clock::os::now() + deadline;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(run(error.to_string()));
            }
        }
        if nessa_timer::clock::os::now() >= until {
            let _ = child.kill();
            let _ = child.wait();
            let _ = stdout.join();
            let _ = stderr.join();
            return Err(BoundedOutputError::Deadline(deadline));
        }
        nessa_timer::clock::os::sleep(Duration::from_millis(10));
    };
    Ok(Output {
        status,
        stdout: stdout
            .join()
            .map_err(|_| run("launchctl stdout reader panicked".into()))?
            .map_err(|error| run(error.to_string()))?,
        stderr: stderr
            .join()
            .map_err(|_| run("launchctl stderr reader panicked".into()))?
            .map_err(|error| run(error.to_string()))?,
    })
}
pub(super) fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let directory = path.parent().ok_or("Missing parent directory")?;
    let output = Command::new("/usr/bin/uuidgen")
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("Could not create private file identity".into());
    }
    let suffix = String::from_utf8(output.stdout).map_err(|e| e.to_string())?;
    let temporary = directory.join(format!(".nessa-{}.tmp", suffix.trim()));
    let result = (|| {
        let mut file = nessa_local_storage::open(&temporary, OpenMode::CreateNew)
            .map_err(|e| e.to_string())?;
        file.write_all(bytes).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        nessa_local_storage::replace(&temporary, path).map_err(|e| e.to_string())?;
        nessa_local_storage::sync_directory(directory).map_err(|e| e.to_string())
    })();
    let _ = std::fs::remove_file(&temporary);
    result
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RetirementResult {
    request_id: String,
    target_fingerprint: String,
    running_fingerprint: String,
    running_instance: String,
    requested_instance: String,
    running_generation: String,
    requested_running_generation: String,
    target_generation: String,
    retired: bool,
    #[serde(deserialize_with = "required_nullable_error")]
    retirement_request_id: Option<String>,
    #[serde(deserialize_with = "required_nullable_cause")]
    retirement_cause: Option<RetirementCause>,
    #[serde(deserialize_with = "required_nullable_error")]
    cleanup_error: Option<String>,
    #[serde(deserialize_with = "required_nullable_error")]
    audit_error: Option<String>,
    #[serde(default)]
    refusal: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RetirementCause {
    principal_id: String,
    surface_id: String,
    request_id: String,
}
#[derive(Debug)]
pub(super) struct RetirementEvidence {
    pub fingerprint: String,
    pub generation: String,
    pub retired: bool,
}
impl RetirementEvidence {
    pub fn matches(&self, fingerprint: &str, generation: &str) -> bool {
        self.fingerprint == fingerprint && self.generation == generation
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RetirementRequest {
    request_id: String,
    target_fingerprint: String,
    running_instance: String,
    running_generation: String,
    target_generation: String,
}
pub(super) fn read_pending_retirement(
    data: &Path,
    running: &ManagedRuntime,
) -> Result<Option<RetirementEvidence>, String> {
    let file = match nessa_local_storage::open(
        &data.join("gateway-upgrade/request.json"),
        OpenMode::ReadNonblocking,
    ) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    let mut bytes = Vec::new();
    file.take(65537)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() > 65536 {
        return Err("Pending retirement request exceeds limit; service preserved".into());
    }
    parse_pending_retirement(&bytes, running)
}
fn parse_pending_retirement(
    bytes: &[u8],
    running: &ManagedRuntime,
) -> Result<Option<RetirementEvidence>, String> {
    let request: RetirementRequest = serde_json::from_slice(bytes).map_err(|error| {
        format!("Cannot validate pending retirement request; service preserved: {error}")
    })?;
    if !canonical_uuid(&request.request_id)
        || !canonical_uuid(&request.running_instance)
        || !sha256(&request.target_fingerprint)
        || !sha256(&request.running_generation)
        || !sha256(&request.target_generation)
    {
        return Err("Invalid pending retirement request identity; service preserved".into());
    }
    Ok((request.running_instance == running.instance
        && request.running_generation == running.generation
        && request.target_generation != request.running_generation)
        .then_some(RetirementEvidence {
            fingerprint: running.fingerprint.clone(),
            generation: running.generation.clone(),
            retired: false,
        }))
}
pub(super) fn read_retirement_evidence(data: &Path) -> Result<Option<RetirementEvidence>, String> {
    let file = match nessa_local_storage::open(
        &data.join("gateway-upgrade/result.json"),
        OpenMode::ReadNonblocking,
    ) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    let mut bytes = Vec::new();
    file.take(65537)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() > 65536 {
        return Err("Retirement fence exceeds limit; service preserved".into());
    }
    parse_retirement_evidence(&bytes)
}
fn parse_retirement_evidence(bytes: &[u8]) -> Result<Option<RetirementEvidence>, String> {
    let result: RetirementResult = serde_json::from_slice(bytes)
        .map_err(|error| format!("Cannot validate retirement fence; service preserved: {error}"))?;
    let admitted_identity = result.requested_instance == result.running_instance
        && result.requested_running_generation == result.running_generation;
    if !canonical_uuid(&result.request_id)
        || !canonical_uuid(&result.requested_instance)
        || !canonical_uuid(&result.running_instance)
        || !sha256(&result.target_fingerprint)
        || !sha256(&result.running_fingerprint)
        || !sha256(&result.target_generation)
        || !sha256(&result.running_generation)
        || !sha256(&result.requested_running_generation)
        || !valid_retirement_cause(result.retirement_cause.as_ref())
        || result.retirement_request_id.as_deref()
            != result
                .retirement_cause
                .as_ref()
                .map(|cause| cause.request_id.as_str())
        || (result.retirement_cause.is_none() && admitted_identity)
        || (result.retirement_request_id.is_some()
            && (result.requested_instance != result.running_instance
                || result.requested_running_generation != result.running_generation
                || result.target_generation == result.requested_running_generation))
        || result
            .retirement_request_id
            .as_deref()
            .is_some_and(|id| !canonical_uuid(id))
        || result.retired
            && (result.retirement_request_id.is_none()
                || !valid_confirmed_cause(result.retirement_cause.as_ref())
                || result.cleanup_error.is_some()
                || result.audit_error.is_some())
        || (!result.retired && result.cleanup_error.is_none() && result.audit_error.is_none())
        || (result.retired && result.refusal.is_some())
    {
        return Err(
            "Invalid retirement fence identity or acknowledgement; service preserved".into(),
        );
    }
    Ok(result
        .retirement_request_id
        .is_some()
        .then_some(RetirementEvidence {
            fingerprint: result.running_fingerprint,
            generation: result.running_generation,
            retired: result.retired,
        }))
}
fn required_nullable_error<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    Option::<String>::deserialize(deserializer)
}
fn required_nullable_cause<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<RetirementCause>, D::Error> {
    Option::<RetirementCause>::deserialize(deserializer)
}
fn valid_retirement_cause(cause: Option<&RetirementCause>) -> bool {
    cause.is_none_or(|cause| {
        [&cause.principal_id, &cause.surface_id, &cause.request_id]
            .into_iter()
            .all(|value| !value.trim().is_empty() && value.len() <= 256)
            && canonical_uuid(&cause.request_id)
    })
}
fn valid_confirmed_cause(cause: Option<&RetirementCause>) -> bool {
    cause.is_some_and(|cause| {
        cause.principal_id == "gateway" && cause.surface_id == "gateway_upgrade"
    })
}
fn acknowledge(
    bytes: &[u8],
    request: &str,
    target: &str,
    running: &str,
    instance: &str,
    running_generation: &str,
    target_generation: &str,
) -> Result<bool, RetirementFailure> {
    let Ok(result) = serde_json::from_slice::<RetirementResult>(bytes) else {
        return Ok(false);
    };
    if result.request_id != request {
        return Ok(false);
    }
    if result.target_fingerprint != target
        || result.running_fingerprint != running
        || result.running_instance != instance
        || result.requested_instance != instance
        || result.running_generation != running_generation
        || result.requested_running_generation != running_generation
        || result.target_generation != target_generation
        || (result.retirement_request_id.is_some()
            && result.target_generation == result.requested_running_generation)
        || !sha256(&result.running_generation)
        || !sha256(&result.target_generation)
        || !valid_retirement_cause(result.retirement_cause.as_ref())
        || result.retirement_request_id.as_deref()
            != result
                .retirement_cause
                .as_ref()
                .map(|cause| cause.request_id.as_str())
    {
        return Ok(false);
    }
    if result
        .retirement_request_id
        .as_deref()
        .is_some_and(|identity| !canonical_uuid(identity))
        || (result.retired
            && (result.retirement_request_id.is_none()
                || !valid_confirmed_cause(result.retirement_cause.as_ref())))
        || (result.retired && result.refusal.is_some())
    {
        return Ok(false);
    }
    let failed = result.cleanup_error.is_some() || result.audit_error.is_some();
    if !result.retired || failed {
        let attributed = result.retirement_request_id.is_some()
            && valid_confirmed_cause(result.retirement_cause.as_ref());
        return Err(RetirementFailure::Refused {
            refusal: refusal_read(result.refusal.as_deref(), attributed, failed),
            message: format!(
                "Gateway retirement was not acknowledged: retired={}, cleanup={:?}, audit={:?}",
                result.retired, result.cleanup_error, result.audit_error
            ),
        });
    }
    Ok(true)
}
fn prepare_request(
    directory: &Path,
    request: &str,
    target: &str,
    instance: &str,
    running_generation: &str,
    target_generation: &str,
) -> Result<(), String> {
    let bytes = serde_json::to_vec(&serde_json::json!({"requestId":request,"targetFingerprint":target,"runningInstance":instance,"runningGeneration":running_generation,"targetGeneration":target_generation}))
        .map_err(|error| error.to_string())?;
    atomic_write(&directory.join("request.json"), &bytes)
}
fn read_acknowledgement(
    directory: &Path,
    request: &str,
    target: &str,
    running: &str,
    instance: &str,
    running_generation: &str,
    target_generation: &str,
) -> Result<bool, RetirementFailure> {
    match nessa_local_storage::open(&directory.join("result.json"), OpenMode::ReadNonblocking) {
        Ok(file) => {
            let mut bytes = Vec::new();
            (&file)
                .take(65537)
                .read_to_end(&mut bytes)
                .map_err(|error| error.to_string())?;
            if bytes.len() > 65536 {
                return Ok(false);
            }
            let answer = acknowledge(
                &bytes,
                request,
                target,
                running,
                instance,
                running_generation,
                target_generation,
            );
            if matches!(answer, Ok(false)) {
                return Ok(false);
            }
            file.sync_all()
                .map_err(|error| format!("Cannot persist retirement acknowledgement: {error}"))?;
            nessa_local_storage::sync_directory(directory)
                .map_err(|error| format!("Cannot persist retirement fence directory: {error}"))?;
            answer
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.to_string().into()),
    }
}
pub(super) struct Retirement<'a> {
    pub service: &'a str,
    pub target: &'a str,
    pub running: &'a str,
    pub instance: &'a str,
    pub running_generation: &'a str,
    pub target_generation: &'a str,
}

pub(super) fn retire(
    launchctl: &dyn super::Launchctl,
    data: &Path,
    retirement: Retirement<'_>,
) -> Result<(), RetirementFailure> {
    let Retirement {
        service,
        target,
        running,
        instance,
        running_generation,
        target_generation,
    } = retirement;
    let directory = data.join("gateway-upgrade");
    nessa_local_storage::create_directory(&directory).map_err(|e| e.to_string())?;
    let output = Command::new("/usr/bin/uuidgen")
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("Could not create retirement request identity".into());
    }
    let request = String::from_utf8(output.stdout)
        .map_err(|e| e.to_string())?
        .trim()
        .to_ascii_lowercase();
    prepare_request(
        &directory,
        &request,
        target,
        instance,
        running_generation,
        target_generation,
    )?;
    match launchctl.signal(service, "SIGUSR2", &mut || {
        nessa_timer::clock::os::sleep(Duration::from_millis(10));
        true
    }) {
        LifecycleCommandResult::Accepted => {}
        LifecycleCommandResult::Rejected(message)
        | LifecycleCommandResult::Failed(message)
        | LifecycleCommandResult::Indeterminate(message) => {
            return Err(format!("launchctl kill SIGUSR2 {service}: {message}").into())
        }
    }
    let deadline = nessa_timer::clock::os::now() + Duration::from_secs(75);
    loop {
        if read_acknowledgement(
            &directory,
            &request,
            target,
            running,
            instance,
            running_generation,
            target_generation,
        )? {
            return Ok(());
        }
        if nessa_timer::clock::os::now() >= deadline {
            return Err(
                "Gateway retirement acknowledgement timed out; service was preserved".into(),
            );
        }
        nessa_timer::clock::os::sleep(Duration::from_millis(100));
    }
}
pub(super) fn health(port: u16) -> Option<Health> {
    let mut stream =
        TcpStream::connect_timeout(&super::address(port), Duration::from_millis(200)).ok()?;
    stream
        .set_read_timeout(Some(Duration::from_millis(300)))
        .ok()?;
    stream
        .set_write_timeout(Some(Duration::from_millis(300)))
        .ok()?;
    stream
        .write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .ok()?;
    let mut bytes = Vec::new();
    stream.take(8192).read_to_end(&mut bytes).ok()?;
    parse_health(&bytes)
}
fn sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}
fn canonical_uuid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_digit() || matches!(byte, b'a'..=b'f')
            }
        })
}
fn parse_health(bytes: &[u8]) -> Option<Health> {
    let text = std::str::from_utf8(bytes).ok()?;
    let (headers, _) = text.split_once("\r\n\r\n")?;
    let mut lines = headers.split("\r\n");
    if lines.next()?.split_whitespace().nth(1)? != "200" {
        return None;
    }
    let mut fingerprint = None;
    let mut generation = None;
    let mut instance = None;
    let mut pid = None;
    for line in lines {
        let (key, value) = line.split_once(':')?;
        let slot = if key.eq_ignore_ascii_case("x-nessa-runtime-fingerprint") {
            &mut fingerprint
        } else if key.eq_ignore_ascii_case("x-nessa-service-generation") {
            &mut generation
        } else if key.eq_ignore_ascii_case("x-nessa-runtime-instance") {
            &mut instance
        } else if key.eq_ignore_ascii_case("x-nessa-process-id") {
            &mut pid
        } else {
            continue;
        };
        if slot.replace(value.trim()).is_some() {
            return None;
        }
    }
    match (fingerprint, generation, instance, pid) {
        (None, None, None, None) => Some(Health::Legacy),
        (Some(fingerprint), Some(generation), Some(instance), Some(pid))
            if sha256(fingerprint) && sha256(generation) && canonical_uuid(instance) =>
        {
            Some(Health::Managed(ManagedRuntime {
                fingerprint: fingerprint.into(),
                generation: generation.into(),
                instance: instance.into(),
                pid: parse_pid(pid)?,
            }))
        }
        _ => None,
    }
}
const READINESS_DEADLINE: Duration = Duration::from_secs(75);
const LIVENESS_INTERVAL: Duration = Duration::from_millis(500);
const DEAD_OBSERVATIONS: u32 = 3;
const READINESS_FAILURE: &str = "the gateway did not advertise the expected runtime identity owned by its launchd service before the readiness deadline";

#[derive(Debug, PartialEq, Eq)]
pub(super) enum InstallFailure {
    Reconciliation(String),
    Startup(String),
}
impl From<String> for InstallFailure {
    fn from(message: String) -> Self {
        Self::Reconciliation(message)
    }
}
impl From<&str> for InstallFailure {
    fn from(message: &str) -> Self {
        Self::Reconciliation(message.into())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Step {
    Ready(ManagedRuntime),
    Dead,
    Waiting,
}

pub(super) fn assess(
    running: Option<&Health>,
    status: &ServiceStatus,
    expected: (&str, &str),
    gave_up: Option<&RecordedFailure>,
) -> Step {
    if let Some(Health::Managed(runtime)) = running {
        if status.loaded
            && status.process_identity_known
            && status.pid == Some(runtime.pid)
            && runtime.fingerprint == expected.0
            && runtime.generation == expected.1
        {
            return Step::Ready(runtime.clone());
        }
    }
    if status.loaded
        && status.process_identity_known
        && status.pid.is_none()
        && (status.last_exit.is_failure()
            || gave_up.is_some_and(|record| record.belongs_to(expected.1)))
    {
        return Step::Dead;
    }
    Step::Waiting
}

#[derive(Default)]
pub(super) struct DeadCount(u32);
impl DeadCount {
    pub(super) fn observe(&mut self, step: &Step) -> bool {
        self.0 = if matches!(step, Step::Dead) {
            self.0 + 1
        } else {
            0
        };
        self.0 >= DEAD_OBSERVATIONS
    }
}

const POLL_INTERVAL: Duration = Duration::from_millis(100);

pub(super) trait ServiceWatch {
    fn now(&self) -> Instant;
    fn sleep(&mut self, duration: Duration);
    fn health(&mut self) -> Option<Health>;
    fn status(&mut self) -> Result<ServiceStatus, String>;
    fn gave_up(&mut self) -> Option<RecordedFailure>;
}

struct LaunchdWatch<'a> {
    launchctl: &'a dyn super::Launchctl,
    service: &'a str,
    port: u16,
    logs: &'a Path,
}
impl ServiceWatch for LaunchdWatch<'_> {
    fn gave_up(&mut self) -> Option<RecordedFailure> {
        recorded_failure(self.logs)
    }
    fn now(&self) -> Instant {
        nessa_timer::clock::os::now()
    }
    fn sleep(&mut self, duration: Duration) {
        nessa_timer::clock::os::sleep(duration);
    }
    fn health(&mut self) -> Option<Health> {
        self.launchctl.health(self.port)
    }
    fn status(&mut self) -> Result<ServiceStatus, String> {
        self.launchctl.status(self.service)
    }
}

pub(super) fn wait_fingerprint(
    launchctl: &dyn super::Launchctl,
    service: &str,
    expected: (&str, &str),
    port: u16,
    log: &Path,
) -> Result<ManagedRuntime, InstallFailure> {
    let logs = log.parent().unwrap_or(Path::new(".")).to_path_buf();
    wait_ready(
        &mut LaunchdWatch {
            launchctl,
            service,
            port,
            logs: &logs,
        },
        expected,
        port,
        log,
    )
}

pub(super) fn wait_ready(
    watch: &mut impl ServiceWatch,
    expected: (&str, &str),
    port: u16,
    log: &Path,
) -> Result<ManagedRuntime, InstallFailure> {
    let deadline = watch.now() + READINESS_DEADLINE;
    let mut next_liveness_check = watch.now();
    let mut dead = DeadCount::default();
    while watch.now() < deadline {
        let running = watch.health();
        let due = watch.now() >= next_liveness_check;
        if matches!(running, Some(Health::Managed(_))) || due {
            let status = watch.status()?;
            let gave_up = (status.pid.is_none())
                .then(|| watch.gave_up())
                .flatten()
                .filter(|record| record.belongs_to(expected.1));
            match assess(running.as_ref(), &status, expected, gave_up.as_ref()) {
                Step::Ready(runtime) => return Ok(runtime),
                step if due => {
                    next_liveness_check = watch.now() + LIVENESS_INTERVAL;
                    if dead.observe(&step) {
                        let failure = diagnose(
                            &status.last_exit,
                            gave_up.as_ref(),
                            &log_tail(log),
                            port,
                            READINESS_FAILURE,
                        );
                        crate::host_log::warn(format!("{:?}", failure.detail));
                        return Err(InstallFailure::Startup(failure.sentence));
                    }
                }
                _ => {}
            }
        }
        watch.sleep(POLL_INTERVAL);
    }
    let tail = log_tail(log);
    if !tail.is_empty() {
        crate::host_log::warn(format!("{READINESS_FAILURE}; gateway log tail: {tail:?}"));
    }
    Err(InstallFailure::Reconciliation(
        "Gateway did not advertise the expected runtime identity owned by its launchd service before the readiness deadline".into(),
    ))
}
pub(super) fn forward_recovery<T>(result: Result<T, InstallFailure>) -> Result<T, String> {
    result.map_err(|failure| match failure {
        InstallFailure::Startup(sentence) => sentence,
        InstallFailure::Reconciliation(primary) => format!("{primary}; gateway registration and any loaded process were preserved for forward recovery; retry reconciliation"),
    })
}
#[cfg(test)]
#[path = "../../../../tests/gateway/infrastructure/control.rs"]
mod tests;
