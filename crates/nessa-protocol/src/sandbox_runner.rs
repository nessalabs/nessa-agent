use std::{collections::BTreeMap, fmt};

use nessa_agent_launch::{
    protocol::{MintAnswer, MintRequest},
    spec::AgentLaunchSpec,
};
use serde::{de::Error as _, Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};

use crate::lease::CommandEnd;
pub use crate::lease::{Data, MAX_DATA_BYTES, MAX_FRAME_BYTES};

pub const SCHEMA: &str = include_str!("../../../protocol/internal/sandbox-runner.schema.json");
pub const SCHEMA_ID: &str = "nessa:internal/sandbox-runner/v1";
pub const ROUTE: &str = "/v1/sandbox-runner";

pub fn fingerprint() -> String {
    let schema: serde_json::Value =
        serde_json::from_str(SCHEMA).expect("the sandbox runner schema is JSON");
    let mut canonical = String::new();
    write_canonical(&schema, &mut canonical);
    Sha256::digest(canonical.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn write_canonical(value: &serde_json::Value, out: &mut String) {
    match value {
        serde_json::Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push('{');
            for (index, key) in keys.into_iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::Value::String(key.clone()).to_string());
                out.push(':');
                write_canonical(&map[key], out);
            }
            out.push('}');
        }
        serde_json::Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_canonical(item, out);
            }
            out.push(']');
        }
        scalar => out.push_str(&scalar.to_string()),
    }
}

fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(deserializer)
}

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret(pub String);

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("<secret>")
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunKind {
    Turn,
    Task,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HelloRun {
    pub run: String,
    pub cmd_epoch: u64,
    pub kind: RunKind,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Hello {
    pub protocol: String,
    pub build: String,
    pub sandbox: String,
    pub store_incarnation: String,
    pub generation: u64,
    pub instance: String,
    pub credential: Secret,
    #[serde(deserialize_with = "present")]
    pub adopted: Option<u64>,
    pub runs: Vec<HelloRun>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkloadCertificatePem {
    pub cert_pem: String,
    pub key_pem: Secret,
    pub chain_pem: String,
    pub subject: String,
    pub expires_at_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EgressHost {
    pub host: String,
    pub port: u16,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EgressPolicy {
    pub revision: u64,
    pub hosts: Vec<EgressHost>,
    pub git_hosts: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Adopt {
    pub epoch: u64,
    pub store_incarnation: String,
    pub session: Secret,
    pub proxy: String,
    pub workload_certificate: WorkloadCertificatePem,
    #[serde(with = "tagged_egress_policy")]
    pub egress_policy: EgressPolicy,
    pub idle_report_ms: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RefusedReason {
    ProtocolMismatch,
    BadCredential,
    ForeignIncarnation,
    ForeignGeneration,
    Superseded,
    NotLeading,
    Destroyed,
}

impl RefusedReason {
    pub fn is_final(self) -> bool {
        matches!(
            self,
            Self::ForeignIncarnation | Self::ForeignGeneration | Self::Superseded | Self::Destroyed
        )
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Refused {
    pub reason: RefusedReason,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Cleanup {
    pub confirmed: bool,
    pub forced: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Killed {
    pub run: String,
    pub cmd_epoch: u64,
    pub cleanup: Cleanup,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Adopted {
    pub epoch: u64,
    pub killed: Vec<Killed>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Launch {
    pub run: String,
    pub cmd_epoch: u64,
    pub conversation: String,
    pub agent: AgentLaunchSpec,
    pub binding: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunBound {
    pub run: String,
    pub cmd_epoch: u64,
    pub execution_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Started {
    pub run: String,
    pub cmd_epoch: u64,
    pub uid: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LaunchRefusal {
    StaleEpoch,
    Busy,
    AgentUnavailable,
    UserPoolExhausted,
    NativeStateCorrupt,
    LaunchSpecInvalid,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LaunchRefused {
    pub run: String,
    pub cmd_epoch: u64,
    pub reason: LaunchRefusal,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Input {
    pub run: String,
    pub cmd_epoch: u64,
    pub channel: String,
    pub seq: u64,
    pub data: Data,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InputClosed {
    pub run: String,
    pub cmd_epoch: u64,
    pub channel: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Output {
    pub run: String,
    pub cmd_epoch: u64,
    pub channel: String,
    pub seq: u64,
    pub data: Data,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OutputClosed {
    pub run: String,
    pub cmd_epoch: u64,
    pub channel: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ack {
    pub run: String,
    pub cmd_epoch: u64,
    pub channel: String,
    pub seq: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpOpened {
    pub run: String,
    pub cmd_epoch: u64,
    pub channel: String,
    pub server: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EgressConnection {
    pub run: String,
    pub cmd_epoch: u64,
    pub host: String,
    pub port: u16,
    pub allowed: bool,
    pub policy_revision: u64,
    pub bytes_up: u64,
    pub bytes_down: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GitCredentialMint {
    pub request: String,
    #[serde(deserialize_with = "present")]
    pub run: Option<String>,
    pub cmd_epoch: u64,
    pub conversation: String,
    pub host: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GitCredentialRefusal {
    HostNotConnected,
    NoProfileConnector,
    RunNotLive,
    EpochMismatch,
    GithubUnavailable,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum GitCredentialAnswer {
    #[serde(rename = "gitCredential.issued", rename_all = "camelCase")]
    Issued {
        request: String,
        username: String,
        password: Secret,
        expires_at_ms: u64,
    },
    #[serde(rename = "gitCredential.refused")]
    Refused {
        request: String,
        reason: GitCredentialRefusal,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Stop {
    pub run: String,
    pub cmd_epoch: u64,
    pub grace_ms: u64,
    pub kill_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Exited {
    pub run: String,
    pub cmd_epoch: u64,
    pub cleanup: Cleanup,
    pub workspace_changed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Account {
    pub run: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Accounted {
    pub run: String,
    pub held: bool,
    #[serde(deserialize_with = "present")]
    pub cleanup: Option<Cleanup>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SnapshotUpload {
    pub url: Secret,
    pub expires_at_ms: u64,
    pub max_bytes: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Snapshot {
    pub request: String,
    pub cmd_epoch: u64,
    #[serde(deserialize_with = "present")]
    pub upload: Option<SnapshotUpload>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Snapshotted {
    pub request: String,
    pub cmd_epoch: u64,
    pub bytes: u64,
    pub sha256: String,
    #[serde(deserialize_with = "present")]
    pub head: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SnapshotFailure {
    Busy,
    TooLarge,
    UploadFailed,
    StaleEpoch,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SnapshotFailed {
    pub request: String,
    pub cmd_epoch: u64,
    pub reason: SnapshotFailure,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StartTask {
    pub run: String,
    pub cmd_epoch: u64,
    pub argv: Vec<String>,
    pub cwd: String,
    pub timeout_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TaskEnded {
    pub run: String,
    pub cmd_epoch: u64,
    pub end: CommandEnd,
    pub stdout: Data,
    pub stderr: Data,
    pub cleanup: Cleanup,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Activity {
    pub runs: u32,
    pub tasks: u32,
    pub disk_bytes: u64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draining {}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keepalive {}

#[derive(Debug)]
pub enum FrameError {
    TooLarge { bytes: usize },
    Malformed(serde_json::Error),
    UnknownType(String),
}

impl fmt::Display for FrameError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { bytes } => {
                write!(
                    formatter,
                    "frame of {bytes} bytes is over {MAX_FRAME_BYTES}"
                )
            }
            Self::Malformed(error) => write!(formatter, "malformed sandbox runner frame: {error}"),
            Self::UnknownType(kind) => write!(formatter, "no sandbox runner frame of type {kind}"),
        }
    }
}

impl std::error::Error for FrameError {}

mod tagged_egress_policy {
    use serde::{de::Error as _, ser::Error as _, Deserialize, Deserializer, Serializer};

    use super::EgressPolicy;

    const TAG: &str = "egressPolicy";

    pub fn serialize<S: Serializer>(
        policy: &EgressPolicy,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let value = super::with_tag(policy, TAG).map_err(S::Error::custom)?;
        serde::Serialize::serialize(&value, serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<EgressPolicy, D::Error> {
        let mut value = serde_json::Value::deserialize(deserializer)?;
        match value.as_object_mut().and_then(|map| map.remove("type")) {
            Some(serde_json::Value::String(tag)) if tag == TAG => {
                serde_json::from_value(value).map_err(D::Error::custom)
            }
            _ => Err(D::Error::custom(
                "an egress policy carries type egressPolicy",
            )),
        }
    }
}

fn with_tag<T: Serialize>(body: &T, tag: &str) -> Result<serde_json::Value, serde_json::Error> {
    let mut value = serde_json::to_value(body)?;
    let map = value.as_object_mut().ok_or_else(|| {
        <serde_json::Error as serde::ser::Error>::custom("a frame body is an object")
    })?;
    map.insert("type".to_owned(), serde_json::Value::String(tag.to_owned()));
    Ok(value)
}

macro_rules! frames {
    (
        $name:ident {
            $($variant:ident($inner:ty) = $tag:literal,)*
        }
        $(tagged by body {
            $($own:ident($own_inner:ty) = [$($own_tag:literal),+],)*
        })?
    ) => {
        #[derive(Clone, Debug, Eq, PartialEq)]
        pub enum $name {
            $($variant($inner),)*
            $($($own($own_inner),)*)?
        }

        impl $name {
            pub const TYPES: &'static [&'static str] = &[$($tag,)* $($($($own_tag,)+)*)?];

            pub fn encode(&self) -> Result<Vec<u8>, FrameError> {
                let bytes = serde_json::to_vec(self).map_err(FrameError::Malformed)?;
                if bytes.len() > MAX_FRAME_BYTES {
                    return Err(FrameError::TooLarge { bytes: bytes.len() });
                }
                Ok(bytes)
            }

            pub fn decode(bytes: &[u8]) -> Result<Self, FrameError> {
                if bytes.len() > MAX_FRAME_BYTES {
                    return Err(FrameError::TooLarge { bytes: bytes.len() });
                }
                let value: serde_json::Value =
                    serde_json::from_slice(bytes).map_err(FrameError::Malformed)?;
                Self::from_value(value)
            }

            fn from_value(mut value: serde_json::Value) -> Result<Self, FrameError> {
                let kind = value
                    .get("type")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned)
                    .unwrap_or_default();
                match kind.as_str() {
                    $($tag => {
                        if let Some(map) = value.as_object_mut() {
                            map.remove("type");
                        }
                        serde_json::from_value(value)
                            .map(Self::$variant)
                            .map_err(FrameError::Malformed)
                    })*
                    $($($($own_tag)|+ => serde_json::from_value(value)
                        .map(Self::$own)
                        .map_err(FrameError::Malformed),)*)?
                    _ => Err(FrameError::UnknownType(kind)),
                }
            }
        }

        impl Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                use serde::ser::Error as _;
                match self {
                    $(Self::$variant(body) => with_tag(body, $tag)
                        .map_err(S::Error::custom)?
                        .serialize(serializer),)*
                    $($(Self::$own(body) => body.serialize(serializer),)*)?
                }
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let value = serde_json::Value::deserialize(deserializer)?;
                Self::from_value(value).map_err(D::Error::custom)
            }
        }
    };
}

frames!(RunnerFrame {
    Hello(Hello) = "hello",
    Adopted(Adopted) = "adopted",
    Started(Started) = "started",
    LaunchRefused(LaunchRefused) = "launchRefused",
    Output(Output) = "output",
    OutputClosed(OutputClosed) = "outputClosed",
    Ack(Ack) = "ack",
    McpOpened(McpOpened) = "mcpOpened",
    EgressConnection(EgressConnection) = "egressConnection",
    GitCredentialMint(GitCredentialMint) = "gitCredential.mint",
    TurnTokenMint(MintRequest) = "turnToken.mint",
    Exited(Exited) = "exited",
    Accounted(Accounted) = "accounted",
    Snapshotted(Snapshotted) = "snapshotted",
    SnapshotFailed(SnapshotFailed) = "snapshotFailed",
    TaskEnded(TaskEnded) = "taskEnded",
    Activity(Activity) = "activity",
    Draining(Draining) = "draining",
    Keepalive(Keepalive) = "keepalive",
});

frames!(LeaderFrame {
    Adopt(Adopt) = "adopt",
    Refused(Refused) = "refused",
    EgressPolicy(EgressPolicy) = "egressPolicy",
    Launch(Box<Launch>) = "launch",
    RunBound(RunBound) = "runBound",
    Input(Input) = "input",
    InputClosed(InputClosed) = "inputClosed",
    Ack(Ack) = "ack",
    Stop(Stop) = "stop",
    Account(Account) = "account",
    Snapshot(Snapshot) = "snapshot",
    StartTask(StartTask) = "startTask",
    Keepalive(Keepalive) = "keepalive",
} tagged by body {
    GitCredential(GitCredentialAnswer) = ["gitCredential.issued", "gitCredential.refused"],
    TurnToken(MintAnswer) = ["turnToken.issued", "turnToken.refused"],
});

pub const BOOTSTRAP_TOKEN_PREFIX: &str = "nsb1";
pub const SESSION_TOKEN_PREFIX: &str = "nss1";
pub const BOOTSTRAP_SIGNING_DOMAIN: &[u8] = b"nessa-sandbox-bootstrap/v1";
pub const SESSION_SIGNING_DOMAIN: &[u8] = b"nessa-sandbox-session/v1";

/// The signed body of a bootstrap token (schema `BootstrapClaims`).
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BootstrapClaims {
    pub deployment: String,
    pub cell: String,
    pub sandbox: String,
    pub store_incarnation: String,
    pub generation: u64,
    pub exp: u64,
}

/// The signed body of a session token (schema `SessionClaims`).
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionClaims {
    pub deployment: String,
    pub sandbox: String,
    pub store_incarnation: String,
    pub generation: u64,
    pub instance: String,
    pub exp: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RunnerTokenKind {
    Bootstrap,
    Session,
}

impl RunnerTokenKind {
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Bootstrap => BOOTSTRAP_TOKEN_PREFIX,
            Self::Session => SESSION_TOKEN_PREFIX,
        }
    }

    pub fn signing_domain(self) -> &'static [u8] {
        match self {
            Self::Bootstrap => BOOTSTRAP_SIGNING_DOMAIN,
            Self::Session => SESSION_SIGNING_DOMAIN,
        }
    }
}

/// A runner token taken apart: `<prefix>.<base64url claims>.<base64url signature>`.
/// Splitting checks only the shape; whoever trusts the claims verifies
/// [`RunnerToken::signed_bytes`] against [`RunnerToken::signature`].
#[derive(Clone, Eq, PartialEq)]
pub struct RunnerToken {
    pub kind: RunnerTokenKind,
    pub claims: Vec<u8>,
    pub signature: Vec<u8>,
}

impl fmt::Debug for RunnerToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RunnerToken")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

#[derive(Debug)]
pub enum RunnerTokenError {
    Shape,
    UnknownPrefix,
    Encoding,
    Claims(serde_json::Error),
    WrongKind { expected: RunnerTokenKind },
}

impl fmt::Display for RunnerTokenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Shape => formatter.write_str("a runner token is prefix.claims.signature"),
            Self::UnknownPrefix => formatter.write_str("a runner token starts nsb1 or nss1"),
            Self::Encoding => formatter.write_str("a runner token part is not base64url"),
            Self::Claims(error) => write!(formatter, "runner token claims: {error}"),
            Self::WrongKind { expected } => {
                write!(formatter, "expected a {} token", expected.prefix())
            }
        }
    }
}

impl std::error::Error for RunnerTokenError {}

impl RunnerToken {
    pub fn split(text: &str) -> Result<Self, RunnerTokenError> {
        use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
        let mut parts = text.split('.');
        let (Some(prefix), Some(claims), Some(signature), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(RunnerTokenError::Shape);
        };
        let kind = match prefix {
            BOOTSTRAP_TOKEN_PREFIX => RunnerTokenKind::Bootstrap,
            SESSION_TOKEN_PREFIX => RunnerTokenKind::Session,
            _ => return Err(RunnerTokenError::UnknownPrefix),
        };
        let decode = |part: &str| {
            URL_SAFE_NO_PAD
                .decode(part)
                .map_err(|_| RunnerTokenError::Encoding)
        };
        Ok(Self {
            kind,
            claims: decode(claims)?,
            signature: decode(signature)?,
        })
    }

    pub fn encode(&self) -> String {
        use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
        format!(
            "{}.{}.{}",
            self.kind.prefix(),
            URL_SAFE_NO_PAD.encode(&self.claims),
            URL_SAFE_NO_PAD.encode(&self.signature)
        )
    }

    /// What the signature covers: the kind's domain, then the claims bytes as sent.
    pub fn signed_bytes(&self) -> Vec<u8> {
        let mut bytes = self.kind.signing_domain().to_vec();
        bytes.extend_from_slice(&self.claims);
        bytes
    }

    pub fn bootstrap_claims(&self) -> Result<BootstrapClaims, RunnerTokenError> {
        self.claims_of(RunnerTokenKind::Bootstrap)
    }

    pub fn session_claims(&self) -> Result<SessionClaims, RunnerTokenError> {
        self.claims_of(RunnerTokenKind::Session)
    }

    fn claims_of<T: for<'de> Deserialize<'de>>(
        &self,
        expected: RunnerTokenKind,
    ) -> Result<T, RunnerTokenError> {
        if self.kind != expected {
            return Err(RunnerTokenError::WrongKind { expected });
        }
        serde_json::from_slice(&self.claims).map_err(RunnerTokenError::Claims)
    }
}

/// The runner's read of its own bootstrap token: it trusts the environment it
/// was started with and never verifies; the leader verifies on the first hello.
pub fn read_bootstrap_claims_unverified(text: &str) -> Result<BootstrapClaims, RunnerTokenError> {
    RunnerToken::split(text)?.bootstrap_claims()
}
