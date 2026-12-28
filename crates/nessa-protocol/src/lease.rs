use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_types::leases::SandboxProfile;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{collections::BTreeMap, time::Duration};

pub const MAX_FRAME_BYTES: usize = 256 * 1024;
pub const MAX_DATA_BYTES: usize = 64 * 1024;

pub const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(15);
pub const SILENCE_LIMIT: Duration = Duration::from_secs(45);
pub const MAX_STOP_WAIT: Duration = Duration::from_secs(60);
pub const COMMAND_STOP_WAIT: Duration = Duration::from_secs(10);

pub fn stop_steps(grace: Duration, kill: Duration) -> Duration {
    grace.min(MAX_STOP_WAIT) * 2 + kill.min(MAX_STOP_WAIT) * 4
}

pub const MAX_ARTIFACT_BYTES: u64 = nessa_types::leases::MAX_PUBLISHED_FILE_BYTES;
pub const MAX_ARTIFACTS_IN_FLIGHT: usize = 4;
pub const MAX_OPEN_PUBLISHERS: usize = 16;
pub const MAX_ARTIFACT_NAME_BYTES: usize = nessa_types::leases::MAX_ARTIFACT_NAME_BYTES;
pub const MAX_ARTIFACT_PATH_BYTES: usize = nessa_types::leases::MAX_ENVIRONMENT_PATH_BYTES;
pub const MAX_FETCHES_IN_FLIGHT: usize = nessa_types::leases::MAX_ASKED_FETCHES;
pub const MAX_ARTIFACT_READS_IN_FLIGHT: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Data(pub Vec<u8>);

impl Serialize for Data {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.0.len() > MAX_DATA_BYTES {
            return Err(serde::ser::Error::custom(
                "data larger than a frame carries",
            ));
        }
        serializer.serialize_str(&STANDARD.encode(&self.0))
    }
}

impl<'de> Deserialize<'de> for Data {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let bytes = STANDARD.decode(text).map_err(serde::de::Error::custom)?;
        if bytes.len() > MAX_DATA_BYTES {
            return Err(serde::de::Error::custom("data larger than a frame carries"));
        }
        Ok(Self(bytes))
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Login(zeroize::Zeroizing<String>);

pub const MAX_LOGIN_BYTES: usize = 16_384;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidLogin;

impl Login {
    pub fn new(value: String) -> Result<Self, InvalidLogin> {
        if value.is_empty()
            || value.len() > MAX_LOGIN_BYTES
            || !value.bytes().all(|byte| byte.is_ascii_graphic())
        {
            return Err(InvalidLogin);
        }
        Ok(Self(zeroize::Zeroizing::new(value)))
    }

    #[must_use]
    pub fn expose(&self) -> &str {
        self.0.as_str()
    }
}

impl std::fmt::Debug for Login {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Login(redacted)")
    }
}

impl Serialize for Login {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.0.as_str())
    }
}

impl<'de> Deserialize<'de> for Login {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(String::deserialize(deserializer)?)
            .map_err(|_| serde::de::Error::custom("not a login"))
    }
}

#[must_use]
pub fn login_variables(agent: nessa_types::agents::AgentId) -> &'static [&'static str] {
    nessa_types::agents::vendors::compiled(agent)
        .map_or(&[], |descriptor| descriptor.launch.lease_login_variables)
}

pub const CHATGPT_TOKEN_FILE_VARIABLE: &str = "NESSA_CHATGPT_TOKEN_FILE";

#[must_use]
pub fn is_chatgpt_access_token(login: &Login) -> bool {
    let value = login.expose();
    let parts: Vec<&str> = value.split('.').collect();
    value.starts_with("eyJ")
        && parts.len() == 3
        && parts.iter().all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        })
}

#[must_use]
pub fn login_variable(agent: nessa_types::agents::AgentId, login: &Login) -> Option<&'static str> {
    let descriptor = nessa_types::agents::vendors::compiled(agent)?;
    descriptor
        .launch
        .api_key_prefix
        .filter(|prefix| login.expose().starts_with(prefix))
        .and_then(|_| {
            descriptor
                .kept_environment()
                .iter()
                .find(|(_, kind)| *kind == nessa_types::agents::AgentCredentialKind::ApiKey)
                .map(|(variable, _)| *variable)
        })
        .or_else(|| login_variables(agent).first().copied())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "camelCase", deny_unknown_fields)]
pub enum Cleanup {
    Confirmed { forced: bool },
    NotHeld,
    Uncertain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Unavailability {
    Busy,
    NotConfigured,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GrantRefusal {
    AgentUnavailable,
    Duplicate,
    AuditUnavailable,
    CommandsUnavailable,
    InvalidCommand,
    NotGranted,
    SandboxUnavailable,
    Revoked,
    Draining,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sandbox {
    HarnessDefault,
    None,
}

impl From<SandboxProfile> for Sandbox {
    fn from(profile: SandboxProfile) -> Self {
        match profile {
            SandboxProfile::HarnessDefault => Self::HarnessDefault,
            SandboxProfile::None => Self::None,
        }
    }
}

impl From<Sandbox> for SandboxProfile {
    fn from(sandbox: Sandbox) -> Self {
        match sandbox {
            Sandbox::HarnessDefault => Self::HarnessDefault,
            Sandbox::None => Self::None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantedTerms {
    pub sandbox: Sandbox,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease_ms: Option<u64>,
    pub takes_login: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EndingCause {
    Expired,
    Drained,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum CommandEnd {
    Exited { code: i32 },
    Signalled { signal: i32 },
    TimedOut,
    Stopped,
    Drained,
    NotStarted,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StartFailure {
    NotGranted,
    SpawnFailed,
    AuditUnavailable,
    LoginNotTaken,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StagedArtifact {
    pub name: String,
    pub media_type: String,
    pub size: u64,
    pub digest: String,
    pub path: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "camelCase", deny_unknown_fields)]
pub enum Collection {
    Held,
    AlreadyHeld,
    Refused { reason: CollectionRefusal },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CollectionRefusal {
    BudgetExceeded,
    Invalid,
    ChannelUnavailable,
    Mismatch,
    NotKept,
    LeaseEnded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PublishRefusal {
    OutsideWorkspace,
    Unreadable,
    Size,
    Invalid,
    Busy,
    StagingFailed,
    AuditUnavailable,
    LeaseEnded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FetchRefusal {
    Unavailable,
    OutsideWorkspace,
    NoDirectory,
    Occupied,
    Size,
    Invalid,
    Busy,
    Mismatch,
    PlacingFailed,
    AuditUnavailable,
    LeaseEnded,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "camelCase", deny_unknown_fields)]
pub enum FetchOutcome {
    Placed { path: String },
    AlreadyPlaced { path: String },
    Refused { reason: FetchRefusal },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ArtifactReadRefusal {
    NotStaged,
    Unreadable,
    Busy,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hello {
    pub build: String,
    pub protocol: String,
    pub workspace: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ToEnvironment {
    Grant {
        lease: String,
        agent: String,
        sandbox: Sandbox,
    },
    Start {
        lease: String,
        channel: u32,
        environment: BTreeMap<String, String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        login: Option<Login>,
    },
    Input {
        lease: String,
        channel: u32,
        data: Data,
    },
    InputClosed {
        lease: String,
        channel: u32,
    },
    Stop {
        lease: String,
        channel: u32,
        grace_ms: u64,
        kill_ms: u64,
    },
    Renew {
        lease: String,
        login: Login,
    },
    End {
        lease: String,
    },
    Account {
        lease: String,
    },
    GrantCommand {
        lease: String,
        argv: Vec<String>,
        cwd: Option<String>,
        timeout_ms: u64,
    },
    Run {
        lease: String,
    },
    Keepalive,
    Revoked,
    Collected {
        lease: String,
        artifact: u32,
        outcome: Collection,
    },
    Publish {
        lease: String,
        request: String,
        path: String,
        media_type: Option<String>,
    },
    Fetch {
        lease: String,
        request: String,
        destination: String,
        digest: String,
        media_type: String,
        size: u64,
    },
    Delivered {
        lease: String,
        request: String,
    },
    Undelivered {
        lease: String,
        request: String,
    },
    ReadArtifact {
        lease: String,
        artifact: u32,
        offset: u64,
        length: u32,
    },
}

pub const MACHINE_REPORT_INTERVAL: Duration = Duration::from_secs(15);

pub const MAX_MACHINE_TEXT_BYTES: usize = 128;

pub const MAX_MACHINE_FIGURE: u64 = (1 << 53) - 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MachineReport {
    pub hostname: String,
    pub os: String,
    pub os_version: String,
    pub arch: String,
    pub cpus: u32,
    pub cpu_permille: u32,
    pub memory_total_bytes: u64,
    pub memory_used_bytes: u64,
    pub disk_total_bytes: u64,
    pub disk_used_bytes: u64,
    #[serde(default)]
    pub disks: Vec<MachineDisk>,
}

pub const MAX_MACHINE_DISKS: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MachineDisk {
    pub mount: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
}

impl MachineReport {
    pub fn bounded(text: &str) -> String {
        let mut end = text.len().min(MAX_MACHINE_TEXT_BYTES);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text[..end].to_owned()
    }

    pub fn is_bounded(&self) -> bool {
        self.hostname.len() <= MAX_MACHINE_TEXT_BYTES
            && self.os.len() <= MAX_MACHINE_TEXT_BYTES
            && self.os_version.len() <= MAX_MACHINE_TEXT_BYTES
            && self.arch.len() <= MAX_MACHINE_TEXT_BYTES
            && self.cpu_permille <= 1000
            && self.memory_total_bytes <= MAX_MACHINE_FIGURE
            && self.disk_total_bytes <= MAX_MACHINE_FIGURE
            && self.memory_used_bytes <= self.memory_total_bytes
            && self.disk_used_bytes <= self.disk_total_bytes
            && self.disks.len() <= MAX_MACHINE_DISKS
            && self.disks.iter().all(|disk| {
                disk.mount.len() <= MAX_MACHINE_TEXT_BYTES
                    && disk.total_bytes <= MAX_MACHINE_FIGURE
                    && disk.used_bytes <= disk.total_bytes
            })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum FromEnvironment {
    Hello {
        build: String,
        protocol: String,
        workspace: String,
    },
    Keepalive,
    Machine {
        report: MachineReport,
    },
    Draining,
    Unavailable {
        reason: Unavailability,
    },
    Granted {
        lease: String,
        terms: GrantedTerms,
    },
    Refused {
        lease: String,
        reason: GrantRefusal,
    },
    StartFailed {
        lease: String,
        channel: u32,
        reason: StartFailure,
    },
    Output {
        lease: String,
        channel: u32,
        data: Data,
    },
    OutputClosed {
        lease: String,
        channel: u32,
    },
    Stopped {
        lease: String,
        channel: u32,
        cleanup: Cleanup,
    },
    Ending {
        lease: String,
        cause: EndingCause,
    },
    Ended {
        lease: String,
        cleanup: Cleanup,
    },
    Accounted {
        lease: String,
        cleanup: Cleanup,
    },
    Published {
        lease: String,
        artifact: u32,
        request: Option<String>,
        file: StagedArtifact,
    },
    NotPublished {
        lease: String,
        request: String,
        reason: PublishRefusal,
    },
    FetchAccepted {
        lease: String,
        request: String,
        path: String,
    },
    FetchRefused {
        lease: String,
        request: String,
        reason: FetchRefusal,
    },
    Fetched {
        lease: String,
        request: String,
        outcome: FetchOutcome,
    },
    Ran {
        lease: String,
        end: CommandEnd,
        stdout: Data,
        stderr: Data,
        dropped_bytes: u64,
        cleanup: Cleanup,
    },
    ArtifactRead {
        lease: String,
        artifact: u32,
        offset: u64,
        data: Data,
    },
    ArtifactNotRead {
        lease: String,
        artifact: u32,
        offset: u64,
        reason: ArtifactReadRefusal,
    },
}

impl FromEnvironment {
    pub fn lease(&self) -> Option<&str> {
        match self {
            Self::Hello { .. }
            | Self::Unavailable { .. }
            | Self::Keepalive
            | Self::Draining
            | Self::Machine { .. } => None,
            Self::Granted { lease, .. }
            | Self::Refused { lease, .. }
            | Self::StartFailed { lease, .. }
            | Self::Output { lease, .. }
            | Self::OutputClosed { lease, .. }
            | Self::Stopped { lease, .. }
            | Self::Ending { lease, .. }
            | Self::Ended { lease, .. }
            | Self::Accounted { lease, .. }
            | Self::Published { lease, .. }
            | Self::NotPublished { lease, .. }
            | Self::FetchAccepted { lease, .. }
            | Self::FetchRefused { lease, .. }
            | Self::Fetched { lease, .. }
            | Self::ArtifactRead { lease, .. }
            | Self::ArtifactNotRead { lease, .. }
            | Self::Ran { lease, .. } => Some(lease),
        }
    }
}

impl ToEnvironment {
    pub fn lease(&self) -> Option<&str> {
        match self {
            Self::Keepalive | Self::Revoked => None,
            Self::Grant { lease, .. }
            | Self::Start { lease, .. }
            | Self::Input { lease, .. }
            | Self::InputClosed { lease, .. }
            | Self::Stop { lease, .. }
            | Self::Renew { lease, .. }
            | Self::End { lease }
            | Self::Account { lease }
            | Self::Collected { lease, .. }
            | Self::Publish { lease, .. }
            | Self::Fetch { lease, .. }
            | Self::Delivered { lease, .. }
            | Self::Undelivered { lease, .. }
            | Self::ReadArtifact { lease, .. }
            | Self::GrantCommand { lease, .. }
            | Self::Run { lease } => Some(lease),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameRefused(pub String);

impl std::fmt::Display for FrameRefused {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for FrameRefused {}

pub fn encode<T: Serialize>(frame: &T) -> Result<Vec<u8>, FrameRefused> {
    let body = serde_json::to_vec(frame).map_err(|error| FrameRefused(error.to_string()))?;
    crate::pairing::encode_frame(MAX_FRAME_BYTES, &body)
        .map_err(|_| FrameRefused("frame larger than the bound".into()))
}

pub fn decode<'a, T: Deserialize<'a>>(body: &'a [u8]) -> Result<T, FrameRefused> {
    serde_json::from_slice(body).map_err(|error| FrameRefused(error.to_string()))
}

pub fn read_hello(body: &[u8]) -> Option<Hello> {
    #[derive(Deserialize)]
    struct Loose {
        #[serde(rename = "type")]
        kind: String,
        build: String,
        #[serde(default)]
        protocol: String,
        #[serde(default)]
        workspace: String,
    }
    let loose: Loose = serde_json::from_slice(body).ok()?;
    (loose.kind == "hello").then_some(Hello {
        build: loose.build,
        protocol: loose.protocol,
        workspace: loose.workspace,
    })
}

pub const fn fingerprint(sources: &[&[u8]]) -> [u8; 16] {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;
    let mut hash = OFFSET;
    let mut file = 0;
    while file < sources.len() {
        let source = sources[file];
        let mut length = 0u64;
        let mut at = 0;
        while at < source.len() {
            if source[at] != b'\r' {
                length += 1;
            }
            at += 1;
        }
        let mut shift = 0;
        while shift < 64 {
            hash = (hash ^ ((length >> shift) & 0xff)).wrapping_mul(PRIME);
            shift += 8;
        }
        at = 0;
        while at < source.len() {
            if source[at] != b'\r' {
                hash = (hash ^ source[at] as u64).wrapping_mul(PRIME);
            }
            at += 1;
        }
        file += 1;
    }
    let digits = b"0123456789abcdef";
    let mut text = [0u8; 16];
    let mut place = 0;
    while place < 16 {
        text[place] = digits[((hash >> (60 - 4 * place)) & 0xf) as usize];
        place += 1;
    }
    text
}

#[cfg(test)]
#[path = "../tests/lease/frames.rs"]
mod tests;
