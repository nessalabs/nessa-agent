use std::{fmt, num::NonZeroU64};

use nessa_deployment::{DeploymentId, StoreIncarnation};

use super::SandboxIdError;

const UUID_GROUPS: [usize; 5] = [8, 4, 4, 4, 12];
const SANDBOX_PREFIX: &str = "sbx-";

fn is_uuid(text: &str) -> bool {
    let groups: Vec<&str> = text.split('-').collect();
    groups.len() == UUID_GROUPS.len()
        && groups.iter().zip(UUID_GROUPS).all(|(group, width)| {
            group.len() == width
                && group
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SandboxId(String);

impl SandboxId {
    pub const MAX_BYTES: usize = 40;

    pub fn for_conversation(conversation: &str) -> Result<Self, SandboxIdError> {
        if !is_uuid(conversation) {
            return Err(SandboxIdError::NotAConversation);
        }
        Ok(Self(format!("{SANDBOX_PREFIX}{conversation}")))
    }

    pub fn parse(text: &str) -> Result<Self, SandboxIdError> {
        text.strip_prefix(SANDBOX_PREFIX)
            .ok_or(SandboxIdError::NotASandbox)
            .and_then(|conversation| {
                Self::for_conversation(conversation).map_err(|_| SandboxIdError::NotASandbox)
            })
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn conversation(&self) -> &str {
        &self.0[SANDBOX_PREFIX.len()..]
    }
}

impl fmt::Display for SandboxId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Generation(NonZeroU64);

impl Generation {
    pub const FIRST: Self = Self(NonZeroU64::MIN);
    pub const MAX: u64 = 999_999_999_999;

    pub fn new(value: u64) -> Result<Self, SandboxIdError> {
        if value > Self::MAX {
            return Err(SandboxIdError::GenerationExhausted);
        }
        NonZeroU64::new(value)
            .map(Self)
            .ok_or(SandboxIdError::GenerationZero)
    }

    pub fn next(self) -> Result<Self, SandboxIdError> {
        Self::new(self.0.get().saturating_add(1))
    }

    pub fn get(self) -> u64 {
        self.0.get()
    }
}

impl fmt::Display for Generation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct InstanceKey {
    pub sandbox: SandboxId,
    pub store: StoreIncarnation,
    pub generation: Generation,
}

impl InstanceKey {
    pub const MAX_NAME_BYTES: usize = 63;

    pub fn name(&self) -> String {
        format!(
            "{}-{}-g{}",
            self.sandbox,
            self.store.prefix8(),
            self.generation
        )
    }

    pub fn workload_name(&self, deployment: &DeploymentId) -> String {
        format!(
            "{}.sandboxes.{}.nessa.internal",
            self.name(),
            deployment.as_str()
        )
    }

    pub fn next_generation(&self) -> Result<Self, SandboxIdError> {
        Ok(Self {
            generation: self.generation.next()?,
            ..self.clone()
        })
    }
}

impl fmt::Display for InstanceKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.name())
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct InstanceNonce(pub [u8; 16]);

impl InstanceNonce {
    pub fn parse(text: &str) -> Result<Self, SandboxIdError> {
        parse_hex(text).map(Self).ok_or(SandboxIdError::NotANonce)
    }
}

pub fn parse_hex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let digits = text.as_bytes();
    if digits.len() != N * 2 {
        return None;
    }
    let mut bytes = [0u8; N];
    for (slot, pair) in bytes.iter_mut().zip(digits.chunks_exact(2)) {
        *slot = hex_value(pair[0])? << 4 | hex_value(pair[1])?;
    }
    Some(bytes)
}

fn hex_value(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
    }
}

impl fmt::Display for InstanceNonce {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|byte| write!(formatter, "{byte:02x}"))
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct ProviderInstanceId(pub String);

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct SnapshotRef {
    pub id: String,
    pub generation: Generation,
    pub bytes: u64,
    pub sha256: [u8; 32],
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RunId(String);

impl RunId {
    pub fn new(lease: &str) -> Result<Self, SandboxIdError> {
        if !is_uuid(lease) {
            return Err(SandboxIdError::NotARun);
        }
        Ok(Self(lease.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RunId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

pub fn egress_name(deployment: &DeploymentId) -> String {
    format!("egress.{}.nessa.internal", deployment.as_str())
}
