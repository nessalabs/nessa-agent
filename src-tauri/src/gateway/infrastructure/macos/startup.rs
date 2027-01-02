use nessa_local_storage::OpenMode;
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    io::{Read, Seek, SeekFrom},
    path::Path,
    sync::LazyLock,
};

const TAIL_BYTES: u64 = 16_384;
const TAIL_LINES: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::gateway::infrastructure) enum LastExit {
    Unknown,
    NeverExited,
    Code(i32),
    Signal(String),
    Reason(String),
}
impl LastExit {
    pub(super) fn is_failure(&self) -> bool {
        match self {
            Self::Code(code) => *code != 0,
            Self::Signal(_) | Self::Reason(_) => true,
            Self::Unknown | Self::NeverExited => false,
        }
    }
    fn describe(&self) -> String {
        match self {
            Self::Unknown => "unknown".into(),
            Self::NeverExited => "never exited".into(),
            Self::Code(code) => format!("exit code {code}"),
            Self::Signal(signal) => format!("terminating signal {signal}"),
            Self::Reason(reason) => format!("exit reason {reason}"),
        }
    }
}

pub(super) fn parse_last_exit(text: &str) -> LastExit {
    let mut exit: Option<LastExit> = None;
    let mut signal: Option<LastExit> = None;
    for line in text.lines().map(str::trim) {
        let (slot, parsed) = if let Some(value) = line.strip_prefix("last exit code =") {
            (&mut exit, parse_exit_value(value.trim(), false))
        } else if let Some(value) = line.strip_prefix("last exit status =") {
            (&mut exit, parse_exit_value(value.trim(), true))
        } else if let Some(value) = line.strip_prefix("last terminating signal =") {
            (
                &mut signal,
                parse_label(value.trim()).map_or(LastExit::Unknown, LastExit::Signal),
            )
        } else if let Some(value) = line.strip_prefix("last exit reason =") {
            (
                &mut exit,
                parse_label(value.trim()).map_or(LastExit::Unknown, LastExit::Reason),
            )
        } else {
            continue;
        };
        if slot.get_or_insert_with(|| parsed.clone()) != &parsed {
            *slot = Some(LastExit::Unknown);
        }
    }
    match signal {
        Some(LastExit::Unknown) => LastExit::Unknown,
        Some(signal) => signal,
        None => exit.unwrap_or(LastExit::Unknown),
    }
}
fn parse_label(value: &str) -> Option<String> {
    (!value.is_empty() && value.len() <= 128).then(|| value.to_owned())
}
fn parse_exit_value(value: &str, wait_encoded: bool) -> LastExit {
    if value == "(never exited)" {
        return LastExit::NeverExited;
    }
    let digits = value
        .split_once(':')
        .map_or(value, |(number, _)| number)
        .trim();
    let Ok(raw) = digits.parse::<i32>() else {
        return LastExit::Unknown;
    };
    if wait_encoded && raw >= 256 {
        LastExit::Code(raw >> 8)
    } else {
        LastExit::Code(raw)
    }
}

pub(super) fn log_tail(path: &Path) -> String {
    let Ok(mut file) = nessa_local_storage::open(path, OpenMode::ReadNonblocking) else {
        return String::new();
    };
    let Ok(length) = file.metadata().map(|metadata| metadata.len()) else {
        return String::new();
    };
    let start = length.saturating_sub(TAIL_BYTES);
    if file.seek(SeekFrom::Start(start)).is_err() {
        return String::new();
    }
    let mut bytes = Vec::new();
    if file.take(TAIL_BYTES).read_to_end(&mut bytes).is_err() {
        return String::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text
        .lines()
        .skip(usize::from(start > 0))
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n")
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RecordedFailure {
    reason: String,
    exit_code: u8,
    message: String,
    service_generation: String,
    process_id: u32,
}
impl RecordedFailure {
    pub(super) fn belongs_to(&self, generation: &str) -> bool {
        self.service_generation == generation
    }
    pub(super) fn sentence(&self, port: u16) -> Option<String> {
        sentence_for(&self.reason, port)
    }
    pub(super) fn describe(&self) -> String {
        format!(
            "gateway recorded a startup failure it will not retry: {} (reason {}, code {}, pid {})",
            self.message, self.reason, self.exit_code, self.process_id
        )
    }
}

const RECORD_FILE: &str = "gateway-startup-failure.json";
const RECORD_MAX_BYTES: u64 = 65_536;

pub(super) fn recorded_failure(logs: &Path) -> Option<RecordedFailure> {
    let file =
        nessa_local_storage::open(&logs.join(RECORD_FILE), OpenMode::ReadNonblocking).ok()?;
    let mut bytes = Vec::new();
    file.take(RECORD_MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    parse_record(&bytes)
}

pub(super) fn forget_recorded_failure(logs: &Path) {
    match std::fs::remove_file(logs.join(RECORD_FILE)) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => crate::host_log::warn(format!(
            "could not clear the gateway's startup failure: {error}"
        )),
    }
}

pub(super) fn parse_record(bytes: &[u8]) -> Option<RecordedFailure> {
    if bytes.len() as u64 > RECORD_MAX_BYTES {
        return None;
    }
    let record: RecordedFailure = serde_json::from_slice(bytes).ok()?;
    match CODES.codes.get(&record.reason) {
        Some(code) if *code != record.exit_code => None,
        _ => Some(record),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct StartupFailure {
    pub sentence: String,
    pub detail: String,
}

pub(super) fn diagnose(
    last_exit: &LastExit,
    recorded: Option<&RecordedFailure>,
    tail: &str,
    port: u16,
    readiness: &str,
) -> StartupFailure {
    let cause = recognise(last_exit, recorded, port);
    let sentence = match &cause {
        Some(cause) => format!("Nessa's background service is not starting: {cause}"),
        None if tail.is_empty() => {
            "Nessa's background service is not starting, and it exited without reporting why."
                .into()
        }
        None => "Nessa's background service is not starting.".into(),
    };
    let mut detail = format!(
        "gateway did not start: launchd reports {}; reported cause: {}; {readiness}",
        last_exit.describe(),
        cause.as_deref().unwrap_or("none reported")
    );
    if let Some(recorded) = recorded {
        detail.push('\n');
        detail.push_str(&recorded.describe());
    }
    if !tail.is_empty() {
        detail.push_str("\ngateway log tail:\n");
        detail.push_str(tail);
    }
    StartupFailure { sentence, detail }
}

const UNLAUNCHABLE: &str = "its background program could not be launched.";
const EXIT_CODES_JSON: &str =
    include_str!("../../../../../protocol/defaults/gateway-exit-codes.json");

#[derive(Debug, Deserialize)]
struct GatewayExitCodes {
    codes: BTreeMap<String, u8>,
}
static CODES: LazyLock<GatewayExitCodes> = LazyLock::new(|| {
    serde_json::from_str(EXIT_CODES_JSON).expect("bundled gateway-exit-codes.json must parse")
});

fn sentence_for(reason: &str, port: u16) -> Option<String> {
    match reason {
        "credentialRegistryInvalid" => {
            Some("its credential registry is not one this version of Nessa can read.".into())
        }
        "credentialRegistry" => Some("its credential registry could not be read.".into()),
        "datasetRefused" => Some(
            "some of its saved data was written by another version of Nessa, or is damaged.".into(),
        ),
        "receiverJournalMissing" => {
            Some("its receiver access journal is missing and has to be restored.".into())
        }
        "restoreNotAccepted" => {
            Some("its restored backup has not been accepted as the authority.".into())
        }
        "alreadyRunning" => Some("another Nessa is already running for this stage.".into()),
        "portInUse" => Some(format!("port {port} is already in use.")),
        "configuration" => Some("its configuration is not one it can start with.".into()),
        "runtime" => Some(
            "the prepared runtime it was registered with is missing or is not the one it expects."
                .into(),
        ),
        "stoppedOnRequest" => Some("it was stopped, and is starting again.".into()),
        _ => None,
    }
}

const SPAWN_FAILED: i32 = 78;

fn recognise(
    last_exit: &LastExit,
    recorded: Option<&RecordedFailure>,
    port: u16,
) -> Option<String> {
    let named = |recorded: Option<&RecordedFailure>| {
        recorded.and_then(|recorded| sentence_for(&recorded.reason, port))
    };
    let code = match last_exit {
        LastExit::Code(code) => *code,
        LastExit::Signal(_) => return Some("its background program stopped abruptly.".into()),
        LastExit::Unknown | LastExit::NeverExited | LastExit::Reason(_) => return named(recorded),
    };
    if matches!(code, SPAWN_FAILED | 126 | 127) {
        return Some(UNLAUNCHABLE.into());
    }
    u8::try_from(code)
        .ok()
        .and_then(|code| CODES.codes.iter().find(|(_, value)| **value == code))
        .and_then(|(reason, _)| sentence_for(reason, port))
        .or_else(|| named(recorded))
}

#[cfg(test)]
#[path = "../../../../tests/gateway/infrastructure/startup.rs"]
mod tests;
