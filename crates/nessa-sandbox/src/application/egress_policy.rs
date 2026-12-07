use std::{fmt, sync::Arc};

use async_trait::async_trait;

use super::audit::{EgressDecisionEvent, SandboxAudit};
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EgressVerdict {
    Allowed { policies: Vec<String> },
    Forbidden { policies: Vec<String> },
    NotPermitted,
    NoConversation,
    Unavailable,
}

impl EgressVerdict {
    pub fn allowed(&self) -> bool {
        matches!(self, Self::Allowed { .. })
    }
}

#[async_trait]
pub trait EgressHostPolicy: Send + Sync + 'static {
    async fn decide(
        &self,
        conversation: &str,
        candidate: &EgressCandidate,
    ) -> Result<EgressVerdict, EgressError>;
}

pub type EgressReading = Vec<(EgressCandidate, EgressVerdict)>;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AllowSet {
    pub hosts: Vec<EgressCandidate>,
    pub git_hosts: Vec<HostName>,
    pub read: EgressReading,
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
    audit: Arc<dyn SandboxAudit>,
}

pub const GIT_PORT: u16 = 443;

impl EgressAllowSet {
    pub fn new(
        profiles: Arc<dyn ProfileGitHosts>,
        policy: Arc<dyn EgressHostPolicy>,
        audit: Arc<dyn SandboxAudit>,
    ) -> Self {
        Self {
            profiles,
            policy,
            audit,
        }
    }

    async fn candidates(&self, conversation: &str) -> Result<Vec<EgressCandidate>, EgressError> {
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
        Ok(candidates)
    }

    pub async fn reading(&self, conversation: &str) -> Result<EgressReading, EgressError> {
        let mut read = Vec::new();
        for candidate in self.candidates(conversation).await? {
            let verdict = self.policy.decide(conversation, &candidate).await?;
            read.push((candidate, verdict));
        }
        Ok(read)
    }

    pub async fn derive(&self, conversation: &str) -> Result<AllowSet, EgressError> {
        let candidates = self.candidates(conversation).await?;
        let mut allowed = AllowSet::default();
        for candidate in candidates {
            let verdict = self.policy.decide(conversation, &candidate).await?;
            allowed.read.push((candidate.clone(), verdict.clone()));
            self.audit
                .egress(EgressDecisionEvent {
                    conversation: conversation.to_owned(),
                    candidate: candidate.clone(),
                    verdict: verdict.clone(),
                })
                .map_err(|failure| EgressError(failure.to_string()))?;
            match verdict {
                EgressVerdict::Allowed { .. } => {}
                EgressVerdict::Unavailable => {
                    return Err(EgressError(
                        "the sandbox egress policy could not decide".to_owned(),
                    ))
                }
                EgressVerdict::Forbidden { .. }
                | EgressVerdict::NotPermitted
                | EgressVerdict::NoConversation => continue,
            }
            if candidate.origin == EgressOrigin::Connector
                && !allowed.git_hosts.contains(&candidate.host)
            {
                allowed.git_hosts.push(candidate.host.clone());
            }
            if allowed
                .hosts
                .iter()
                .any(|kept| kept.host == candidate.host && kept.port == candidate.port)
            {
                continue;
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
