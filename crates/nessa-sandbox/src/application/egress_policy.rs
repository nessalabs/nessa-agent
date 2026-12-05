use std::{fmt, sync::Arc};

use async_trait::async_trait;

use crate::{
    domain::{EgressRule, HostName},
    egress::DEFAULT_HOSTS,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EgressOrigin {
    Default,
    Connector,
}

impl EgressOrigin {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Connector => "connector",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EgressCandidate {
    pub host: HostName,
    pub port: u16,
    pub origin: EgressOrigin,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EgressError(pub String);

impl fmt::Display for EgressError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "sandbox egress allow set unavailable: {}",
            self.0
        )
    }
}

impl std::error::Error for EgressError {}

#[async_trait]
pub trait ProfileGitHosts: Send + Sync + 'static {
    async fn github_hosts(&self, conversation: &str) -> Result<Vec<HostName>, EgressError>;
}

pub trait EgressHostPolicy: Send + Sync + 'static {
    fn admits(&self, conversation: &str, candidate: &EgressCandidate) -> Result<bool, EgressError>;
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AllowSet {
    pub hosts: Vec<EgressCandidate>,
    pub git_hosts: Vec<HostName>,
}

impl AllowSet {
    pub fn rules(&self) -> Vec<EgressRule> {
        self.hosts
            .iter()
            .map(|candidate| EgressRule::Allow {
                host: candidate.host.clone(),
                port: candidate.port,
            })
            .collect()
    }
}

#[derive(Clone)]
pub struct EgressAllowSet {
    profiles: Arc<dyn ProfileGitHosts>,
    policy: Arc<dyn EgressHostPolicy>,
}

pub const GIT_PORT: u16 = 443;

impl EgressAllowSet {
    pub fn new(profiles: Arc<dyn ProfileGitHosts>, policy: Arc<dyn EgressHostPolicy>) -> Self {
        Self { profiles, policy }
    }

    pub async fn derive(&self, conversation: &str) -> Result<AllowSet, EgressError> {
        let mut candidates = DEFAULT_HOSTS
            .iter()
            .map(|default| {
                Ok(EgressCandidate {
                    host: HostName::new(default.host)
                        .map_err(|error| EgressError(error.to_string()))?,
                    port: default.port,
                    origin: EgressOrigin::Default,
                })
            })
            .collect::<Result<Vec<_>, EgressError>>()?;
        for host in self.profiles.github_hosts(conversation).await? {
            candidates.push(EgressCandidate {
                host,
                port: GIT_PORT,
                origin: EgressOrigin::Connector,
            });
        }
        let mut allowed = AllowSet::default();
        for candidate in candidates {
            if !self.policy.admits(conversation, &candidate)? {
                continue;
            }
            if allowed
                .hosts
                .iter()
                .any(|kept| kept.host == candidate.host && kept.port == candidate.port)
            {
                continue;
            }
            if candidate.origin == EgressOrigin::Connector
                && !allowed.git_hosts.contains(&candidate.host)
            {
                allowed.git_hosts.push(candidate.host.clone());
            }
            allowed.hosts.push(candidate);
        }
        Ok(allowed)
    }
}

pub struct NoProfileConnectors;

#[async_trait]
impl ProfileGitHosts for NoProfileConnectors {
    async fn github_hosts(&self, _conversation: &str) -> Result<Vec<HostName>, EgressError> {
        Ok(Vec::new())
    }
}
