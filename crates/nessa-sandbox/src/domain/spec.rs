use std::{collections::BTreeMap, fmt};

use nessa_deployment_core::{CellId, DeploymentId, StoreIncarnation};
use nessa_host_pattern::{HostPattern, HostShape, MAX_DNS_BYTES};
use sha2::{Digest, Sha256};

use super::{Generation, SandboxIdError};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SandboxSpec {
    pub image: ImageRef,
    pub size: SandboxSize,
    pub egress: Vec<EgressRule>,
    pub environment: BTreeMap<EnvName, EnvValue>,
    pub labels: SandboxLabels,
}

impl SandboxSpec {
    pub fn digest(&self) -> [u8; 32] {
        let mut hash = Sha256::new();
        let mut field = |bytes: &[u8]| {
            hash.update((bytes.len() as u64).to_be_bytes());
            hash.update(bytes);
        };
        field(self.image.repository.as_bytes());
        field(&self.image.digest);
        field(&self.size.vcpu_milli.to_be_bytes());
        field(&self.size.memory_mib.to_be_bytes());
        field(&self.size.disk_gib.to_be_bytes());
        field(&(self.egress.len() as u64).to_be_bytes());
        for EgressRule::Allow { host, port } in &self.egress {
            field(host.as_str().as_bytes());
            field(&port.to_be_bytes());
        }
        field(&(self.environment.len() as u64).to_be_bytes());
        for (name, value) in &self.environment {
            field(name.as_str().as_bytes());
            match value {
                EnvValue::Literal(text) => {
                    field(b"literal");
                    field(text.as_bytes());
                }
                EnvValue::Secret(secret) => {
                    field(b"secret");
                    field(secret.scope.as_bytes());
                    field(secret.name.as_bytes());
                }
            }
        }
        field(self.labels.deployment.as_str().as_bytes());
        field(self.labels.cell.as_str().as_bytes());
        field(self.labels.conversation.as_bytes());
        field(self.labels.store.as_bytes());
        field(&self.labels.generation.get().to_be_bytes());
        hash.finalize().into()
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct ImageRef {
    pub repository: String,
    pub digest: [u8; 32],
}

impl ImageRef {
    pub fn parse(text: &str) -> Option<Self> {
        let (repository, digest) = text.split_once("@sha256:")?;
        let named = !repository.is_empty()
            && repository
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"._-/:".contains(&byte));
        Some(Self {
            repository: named.then(|| repository.to_owned())?,
            digest: super::parse_hex(digest)?,
        })
    }
}

impl fmt::Display for ImageRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}@sha256:", self.repository)?;
        self.digest
            .iter()
            .try_for_each(|byte| write!(formatter, "{byte:02x}"))
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SandboxSize {
    pub vcpu_milli: u32,
    pub memory_mib: u32,
    pub disk_gib: u32,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum EgressRule {
    Allow { host: HostName, port: u16 },
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct HostName(String);

impl HostName {
    pub const MAX_BYTES: usize = MAX_DNS_BYTES;

    pub fn new(name: impl Into<String>) -> Result<Self, SandboxIdError> {
        let name = name.into();
        if name.len() > Self::MAX_BYTES {
            return Err(SandboxIdError::NotAHost);
        }
        let pattern = HostPattern::parse(&name).map_err(|_| SandboxIdError::NotAHost)?;
        let shape_ok = match pattern.shape() {
            HostShape::ExactDns(_) | HostShape::WildcardDns(_) => true,
            HostShape::ExactIp(ip) => ip.is_ipv4(),
        };
        let accepted = pattern.port().is_none() && shape_ok && pattern.to_string() == name;
        if !accepted {
            return Err(SandboxIdError::NotAHost);
        }
        Ok(Self(name))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct EnvName(String);

impl EnvName {
    pub fn new(name: impl Into<String>) -> Result<Self, SandboxIdError> {
        let name = name.into();
        let mut bytes = name.bytes();
        let first_ok = bytes
            .next()
            .is_some_and(|byte| byte.is_ascii_uppercase() || byte == b'_');
        if !first_ok
            || !bytes.all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
        {
            return Err(SandboxIdError::NotAnEnvName);
        }
        Ok(Self(name))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SecretRef {
    pub scope: String,
    pub name: String,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum EnvValue {
    Literal(String),
    Secret(SecretRef),
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct SandboxLabels {
    pub deployment: DeploymentId,
    pub cell: CellId,
    pub conversation: String,
    pub store: StoreIncarnation,
    pub generation: Generation,
}
