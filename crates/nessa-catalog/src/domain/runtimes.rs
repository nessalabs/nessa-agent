use nessa_catalog_core::runtimes::{
    tighten_band, BandAdapterCore, BandCore, BandTightenError, RuntimeTighteningCore, UpdateTarget,
};
pub use nessa_catalog_core::runtimes::{
    Display, Platform, PlatformPaths, PlatformText, SelfUpdate, MAX_BLOCKED_VERSIONS,
};
use nessa_types::agents::{AgentId, AgentRegistry};
use regex::Regex;
use std::collections::BTreeMap;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CliVersion(semver::Version);

impl CliVersion {
    pub fn parse(text: &str) -> Option<Self> {
        semver::Version::parse(text).ok().map(Self)
    }
}

impl fmt::Display for CliVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

pub type BandAdapter = BandAdapterCore<CliVersion>;
pub type Band = BandCore<CliVersion>;

#[derive(Clone, Debug)]
pub struct Detection {
    pub names: Vec<String>,
    pub fallback_paths: PlatformPaths,
    pub version_arguments: Vec<String>,
    pub version_pattern: Regex,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentRuntimeRules {
    pub detection: Detection,
    pub bands: Vec<Band>,
    pub display: Display,
    pub update: SelfUpdate,
}

impl Detection {
    pub fn version(&self, text: &str) -> Option<CliVersion> {
        text.lines().find_map(|line| {
            let captures = self.version_pattern.captures(line.trim())?;
            let found = captures.get(1).or_else(|| captures.get(0))?;
            CliVersion::parse(found.as_str())
        })
    }
}

impl PartialEq for Detection {
    fn eq(&self, other: &Self) -> bool {
        self.names == other.names
            && self.fallback_paths == other.fallback_paths
            && self.version_arguments == other.version_arguments
            && self.version_pattern.as_str() == other.version_pattern.as_str()
    }
}

impl Eq for Detection {}

pub type RuntimeTightening = RuntimeTighteningCore<CliVersion>;

impl AgentRuntimeRules {
    pub fn band(&self, adapter: &BandAdapter) -> Option<&Band> {
        self.bands.iter().find(|band| &band.adapter == adapter)
    }

    pub fn update_arguments(
        &self,
        band: &Band,
        version: Option<&CliVersion>,
    ) -> Option<Vec<String>> {
        let latest = || self.update.arguments.clone();
        let Some(version) = version else {
            return (!band.enforce_max_tested).then(latest);
        };
        match band.update_target(self.update.takes_version, version) {
            UpdateTarget::Latest => Some(latest()),
            UpdateTarget::Exactly(version) => {
                let mut arguments = latest();
                arguments.push(version.to_string());
                Some(arguments)
            }
            UpdateTarget::Nothing => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeRules {
    agents: BTreeMap<AgentId, AgentRuntimeRules>,
}

impl RuntimeRules {
    pub fn agent(&self, agent: AgentId) -> Option<&AgentRuntimeRules> {
        self.agents.get(&agent)
    }

    pub fn new(
        agents: BTreeMap<AgentId, AgentRuntimeRules>,
        registry: &AgentRegistry,
    ) -> Result<Self, RuntimeRulesError> {
        if let Some(agent) = registry.ids().find(|agent| !agents.contains_key(agent)) {
            return Err(RuntimeRulesError::MissingAgent(agent));
        }
        Ok(Self { agents })
    }

    pub fn tightened(
        &self,
        tightenings: &BTreeMap<AgentId, RuntimeTightening>,
    ) -> Result<Self, RuntimeRulesError> {
        let mut agents = self.agents.clone();
        for (agent, tightening) in tightenings {
            let name = *agent;
            let rules = agents
                .get_mut(agent)
                .ok_or(RuntimeRulesError::MissingAgent(name))?;
            for band in &mut rules.bands {
                if let Err(error) = tighten_band(band, tightening) {
                    let field = match error {
                        BandTightenError::MinExceedsMaxTested => "minCliVersion",
                        BandTightenError::TooManyBlockedVersions => "blockedCliVersions",
                    };
                    return Err(RuntimeRulesError::Invalid(name, field));
                }
            }
        }
        Ok(Self { agents })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuntimeRulesError {
    Shape(String),
    UnknownAgent(String),
    MissingAgent(AgentId),
    Invalid(AgentId, &'static str),
}

impl fmt::Display for RuntimeRulesError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Shape(error) => write!(formatter, "runtimes.json does not parse: {error}"),
            Self::UnknownAgent(name) => {
                write!(formatter, "runtimes.json names unknown agent {name}")
            }
            Self::MissingAgent(name) => write!(formatter, "runtimes.json has no entry for {name}"),
            Self::Invalid(agent, field) => {
                write!(formatter, "runtimes.json {agent}: invalid {field}")
            }
        }
    }
}

impl std::error::Error for RuntimeRulesError {}
