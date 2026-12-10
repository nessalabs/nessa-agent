use crate::domain::{
    AgentRuntimeRules, Band, BandAdapter, CliVersion, Detection, Display, PlatformPaths,
    PlatformText, RuntimeRules, RuntimeRulesError,
};
use nessa_types::agents::vendors::named_back;
use nessa_types::agents::AgentId;
use regex::Regex;
use serde::Deserialize;
use std::collections::BTreeMap;

const MAX_NAMES: usize = 4;
const MAX_FALLBACK_PATHS: usize = 8;
const MAX_ARGUMENTS: usize = 4;
const MAX_TEXT_BYTES: usize = 256;
const MAX_PATTERN_BYTES: usize = 128;
const MAX_BANDS: usize = 8;
use crate::domain::MAX_BLOCKED_VERSIONS as MAX_BLOCKED;

pub fn parse_runtime_rules(bytes: &[u8]) -> Result<RuntimeRules, RuntimeRulesError> {
    let file: RulesFile = serde_json::from_slice(bytes)
        .map_err(|error| RuntimeRulesError::Shape(error.to_string()))?;
    let mut agents = BTreeMap::new();
    for (name, entry) in file.agents {
        let agent = catalog_agent(&name).ok_or(RuntimeRulesError::UnknownAgent(name))?;
        agents.insert(agent.name(), entry.validate(agent)?);
    }
    RuntimeRules::new(agents)
}

pub(crate) fn catalog_agent(name: &str) -> Option<AgentId> {
    AgentId::ALL
        .iter()
        .copied()
        .find(|agent| agent.name() == name || named_back(agent.name()) == name)
}

pub(crate) fn catalog_provider(agent: AgentId) -> String {
    named_back(agent.descriptor().catalog_provider)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesFile {
    agents: BTreeMap<String, RulesEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesEntry {
    detection: DetectionEntry,
    bands: Vec<BandEntry>,
    display: DisplayEntry,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DetectionEntry {
    names: Vec<String>,
    fallback_paths: PathsEntry,
    version_arguments: Vec<String>,
    version_pattern: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PathsEntry {
    macos: Vec<String>,
    linux: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct BandEntry {
    adapter: String,
    min_cli_version: String,
    max_tested_cli_version: String,
    enforce_max_tested: bool,
    blocked_cli_versions: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DisplayEntry {
    install_command: TextEntry,
    update_command: TextEntry,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TextEntry {
    macos: String,
    linux: String,
}

impl RulesEntry {
    fn validate(self, agent: AgentId) -> Result<AgentRuntimeRules, RuntimeRulesError> {
        let name = agent.name();
        let invalid = |field| RuntimeRulesError::Invalid(name, field);
        let detection = self.detection;
        if detection.names.is_empty()
            || detection.names.len() > MAX_NAMES
            || !detection.names.iter().all(|program| is_basename(program))
        {
            return Err(invalid("detection.names"));
        }
        for paths in [
            &detection.fallback_paths.macos,
            &detection.fallback_paths.linux,
        ] {
            if paths.len() > MAX_FALLBACK_PATHS || !paths.iter().all(|path| is_fallback_path(path))
            {
                return Err(invalid("detection.fallbackPaths"));
            }
        }
        if detection.version_arguments.is_empty()
            || detection.version_arguments.len() > MAX_ARGUMENTS
            || !detection
                .version_arguments
                .iter()
                .all(|argument| is_bounded_text(argument))
        {
            return Err(invalid("detection.versionArguments"));
        }
        if detection.version_pattern.len() > MAX_PATTERN_BYTES {
            return Err(invalid("detection.versionPattern"));
        }
        let version_pattern = Regex::new(&detection.version_pattern)
            .map_err(|_| invalid("detection.versionPattern"))?;
        if version_pattern.captures_len() != 2 {
            return Err(invalid("detection.versionPattern"));
        }
        if self.bands.is_empty() || self.bands.len() > MAX_BANDS {
            return Err(invalid("bands"));
        }
        let mut bands: Vec<Band> = Vec::with_capacity(self.bands.len());
        for entry in self.bands {
            let band = entry.validate().ok_or_else(|| invalid("bands"))?;
            if bands.iter().any(|known| known.adapter == band.adapter) {
                return Err(invalid("bands"));
            }
            bands.push(band);
        }
        let display = Display {
            install_command: self
                .display
                .install_command
                .validate()
                .ok_or_else(|| invalid("display.installCommand"))?,
            update_command: self
                .display
                .update_command
                .validate()
                .ok_or_else(|| invalid("display.updateCommand"))?,
        };
        Ok(AgentRuntimeRules {
            detection: Detection {
                names: detection.names,
                fallback_paths: PlatformPaths {
                    macos: detection.fallback_paths.macos,
                    linux: detection.fallback_paths.linux,
                },
                version_arguments: detection.version_arguments,
                version_pattern,
            },
            bands,
            display,
        })
    }
}

impl BandEntry {
    fn validate(self) -> Option<Band> {
        let adapter = match self.adapter.as_str() {
            "direct" => BandAdapter::Direct,
            version => BandAdapter::Bundled(CliVersion::parse(version)?),
        };
        let min_cli_version = CliVersion::parse(&self.min_cli_version)?;
        let max_tested_cli_version = CliVersion::parse(&self.max_tested_cli_version)?;
        if min_cli_version > max_tested_cli_version || self.blocked_cli_versions.len() > MAX_BLOCKED
        {
            return None;
        }
        let blocked_cli_versions = self
            .blocked_cli_versions
            .iter()
            .map(|version| CliVersion::parse(version))
            .collect::<Option<Vec<_>>>()?;
        Some(Band {
            adapter,
            min_cli_version,
            max_tested_cli_version,
            enforce_max_tested: self.enforce_max_tested,
            blocked_cli_versions,
        })
    }
}

impl TextEntry {
    fn validate(self) -> Option<PlatformText> {
        (is_bounded_text(&self.macos) && is_bounded_text(&self.linux)).then_some(PlatformText {
            macos: self.macos,
            linux: self.linux,
        })
    }
}

fn is_bounded_text(text: &str) -> bool {
    !text.is_empty() && text.len() <= MAX_TEXT_BYTES && !text.chars().any(char::is_control)
}

fn is_basename(program: &str) -> bool {
    is_bounded_text(program) && !program.contains('/') && program != "." && program != ".."
}

fn is_fallback_path(path: &str) -> bool {
    is_bounded_text(path)
        && (path.starts_with('/') || path.starts_with("~/"))
        && !path.split('/').any(|part| part == "..")
}
