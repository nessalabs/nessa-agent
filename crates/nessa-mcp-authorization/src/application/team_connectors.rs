use async_trait::async_trait;
use nessa_auth::domain::{GroupId, OrganizationId};
use nessa_deployment::application::Revision;
use std::collections::BTreeMap;
use url::Url;

pub const MAX_TEAM_CONNECTORS: usize = 256;
pub const MAX_CONNECTOR_NAME_CHARS: usize = 80;
pub const MAX_CONNECTOR_URL_BYTES: usize = 2048;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ConnectorId(String);

impl ConnectorId {
    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        let well_formed = value.len() == 13
            && value.starts_with("cn_")
            && value[3..]
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || (b'2'..=b'7').contains(&byte));
        well_formed.then_some(Self(value))
    }

    pub fn from_entropy(bytes: [u8; 10]) -> Self {
        Self(format!("cn_{}", base32_letters(bytes)))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

pub fn base32_letters(bytes: [u8; 10]) -> String {
    const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
    bytes
        .iter()
        .map(|byte| char::from(ALPHABET[usize::from(byte & 31)]))
        .collect()
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConnectorName(String);

impl ConnectorName {
    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        let count = value.chars().count();
        let well_formed = (1..=MAX_CONNECTOR_NAME_CHARS).contains(&count)
            && value.trim() == value
            && !value.chars().any(char::is_control);
        well_formed.then_some(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

pub const GITHUB_APP_KIND: &str = "github_app";

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConnectorKind {
    RemoteMcp {
        url: Url,
    },
    GithubApp {
        app: u64,
        installation: u64,
        host: String,
    },
}

impl ConnectorKind {
    pub fn remote_mcp(url: &str) -> Option<Self> {
        if url.len() > MAX_CONNECTOR_URL_BYTES {
            return None;
        }
        let parsed = Url::parse(url).ok()?;
        let usable = parsed.scheme() == "https"
            && parsed.host_str().is_some()
            && parsed.username().is_empty()
            && parsed.password().is_none()
            && parsed.fragment().is_none();
        usable.then_some(Self::RemoteMcp { url: parsed })
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::RemoteMcp { .. } => "remote_mcp",
            Self::GithubApp { .. } => GITHUB_APP_KIND,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TeamConnector {
    pub id: ConnectorId,
    pub owner: GroupId,
    pub kind: ConnectorKind,
    pub name: ConnectorName,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConnectorSet {
    pub revision: Revision,
    pub connectors: BTreeMap<ConnectorId, TeamConnector>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConnectorChange {
    Create(TeamConnector),
    Remove(ConnectorId),
}

impl ConnectorChange {
    pub fn connector(&self) -> &ConnectorId {
        match self {
            Self::Create(connector) => &connector.id,
            Self::Remove(id) => id,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConnectorRefusal {
    NotFound,
    InUse,
    Capacity,
    IdTaken,
}

impl ConnectorRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::NotFound => "connector_not_found",
            Self::InUse => "connector_in_use",
            Self::Capacity => "connector_capacity",
            Self::IdTaken => "invalid_request",
        }
    }
}

impl ConnectorSet {
    pub fn empty() -> Self {
        Self {
            revision: Revision::new(0),
            connectors: BTreeMap::new(),
        }
    }

    pub fn apply(
        &self,
        change: &ConnectorChange,
        attached: impl Fn(&ConnectorId) -> bool,
    ) -> Result<Self, ConnectorRefusal> {
        let mut connectors = self.connectors.clone();
        match change {
            ConnectorChange::Create(connector) => {
                if connectors.contains_key(&connector.id) {
                    return Err(ConnectorRefusal::IdTaken);
                }
                if connectors.len() >= MAX_TEAM_CONNECTORS {
                    return Err(ConnectorRefusal::Capacity);
                }
                connectors.insert(connector.id.clone(), connector.clone());
            }
            ConnectorChange::Remove(id) => {
                if !connectors.contains_key(id) {
                    return Err(ConnectorRefusal::NotFound);
                }
                if attached(id) {
                    return Err(ConnectorRefusal::InUse);
                }
                connectors.remove(id);
            }
        }
        Ok(Self {
            revision: Revision::new(self.revision.get() + 1),
            connectors,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConnectorApplied {
    Committed(Revision),
    Repeated {
        revision: Revision,
        connector: ConnectorId,
    },
    Stale(Revision),
    Reused,
    Refused(ConnectorRefusal),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TeamStoreError {
    Unavailable(String),
    Deposed,
}

impl std::fmt::Display for TeamStoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(detail) => write!(formatter, "team store unavailable: {detail}"),
            Self::Deposed => formatter.write_str("a newer leader holds the team store"),
        }
    }
}

impl std::error::Error for TeamStoreError {}

#[async_trait]
pub trait TeamConnectors: Send + Sync {
    async fn read(&self, organization: &OrganizationId) -> Result<ConnectorSet, TeamStoreError>;

    async fn apply(
        &self,
        organization: &OrganizationId,
        expected: Revision,
        request: &str,
        change: ConnectorChange,
    ) -> Result<ConnectorApplied, TeamStoreError>;
}
