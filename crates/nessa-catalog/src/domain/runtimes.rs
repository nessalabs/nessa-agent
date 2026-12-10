use nessa_types::agents::AgentId;
use regex::Regex;
use std::collections::BTreeMap;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Macos,
    Linux,
}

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BandAdapter {
    Bundled(CliVersion),
    Direct,
}

#[derive(Clone, Debug)]
pub struct Band {
    pub adapter: BandAdapter,
    pub min_cli_version: CliVersion,
    pub max_tested_cli_version: CliVersion,
    pub enforce_max_tested: bool,
    pub blocked_cli_versions: Vec<CliVersion>,
}

#[derive(Clone, Debug)]
pub struct PlatformPaths {
    pub macos: Vec<String>,
    pub linux: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct PlatformText {
    pub macos: String,
    pub linux: String,
}

impl PlatformText {
    pub fn on(&self, platform: Platform) -> &str {
        match platform {
            Platform::Macos => &self.macos,
            Platform::Linux => &self.linux,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Detection {
    pub names: Vec<String>,
    pub fallback_paths: PlatformPaths,
    pub version_arguments: Vec<String>,
    pub version_pattern: Regex,
}

#[derive(Clone, Debug)]
pub struct Display {
    pub install_command: PlatformText,
    pub update_command: PlatformText,
}

#[derive(Clone, Debug)]
pub struct AgentRuntimeRules {
    pub detection: Detection,
    pub bands: Vec<Band>,
    pub display: Display,
}

impl AgentRuntimeRules {
    pub fn band(&self, adapter: &BandAdapter) -> Option<&Band> {
        self.bands.iter().find(|band| &band.adapter == adapter)
    }
}

#[derive(Clone, Debug)]
pub struct RuntimeRules {
    agents: BTreeMap<&'static str, AgentRuntimeRules>,
}

impl RuntimeRules {
    pub fn agent(&self, agent: AgentId) -> Option<&AgentRuntimeRules> {
        self.agents.get(agent.name())
    }

    pub fn new(
        agents: BTreeMap<&'static str, AgentRuntimeRules>,
    ) -> Result<Self, RuntimeRulesError> {
        if let Some(agent) = AgentId::ALL
            .iter()
            .find(|agent| !agents.contains_key(agent.name()))
        {
            return Err(RuntimeRulesError::MissingAgent(agent.name()));
        }
        Ok(Self { agents })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuntimeRulesError {
    Shape(String),
    UnknownAgent(String),
    MissingAgent(&'static str),
    Invalid(&'static str, &'static str),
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
