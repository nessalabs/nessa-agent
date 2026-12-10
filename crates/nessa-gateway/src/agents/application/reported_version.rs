use crate::agents::domain::runtime_resolution::Fit;
use nessa_catalog::domain::{Band, CliVersion, Detection};
use nessa_sdk::application::agent_execution::providers::{ReportedVersion, VersionFit};
use nessa_types::agents::runtimes::RuntimeRefusal;
use nessa_types::agents::AgentId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedVersion {
    pub agent: AgentId,
    pub version: CliVersion,
    pub band: Band,
    pub detection: Detection,
}

impl ReportedVersion for VerifiedVersion {
    fn check(&self, reported: Option<&str>) -> Result<VersionFit, RuntimeRefusal> {
        if let Some(reported) = reported {
            if self.detection.version(reported).as_ref() != Some(&self.version) {
                return Err(RuntimeRefusal::Changed);
            }
        }
        fit(self.agent, &self.band, &self.version)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BandVersion {
    pub agent: AgentId,
    pub band: Band,
    pub detection: Detection,
}

impl ReportedVersion for BandVersion {
    fn check(&self, reported: Option<&str>) -> Result<VersionFit, RuntimeRefusal> {
        let version = reported
            .and_then(|reported| self.detection.version(reported))
            .ok_or(RuntimeRefusal::Invalid)?;
        fit(self.agent, &self.band, &version)
    }
}

fn fit(agent: AgentId, band: &Band, version: &CliVersion) -> Result<VersionFit, RuntimeRefusal> {
    let fit = Fit::of(band, version);
    match fit.state().refusal() {
        Some(refusal) => Err(refusal),
        None if fit == Fit::AboveTested => Ok(VersionFit::AboveTested {
            agent: agent.name().to_owned(),
            version: version.to_string(),
            max_tested: band.max_tested_cli_version.to_string(),
        }),
        None => Ok(VersionFit::Tested),
    }
}

#[cfg(test)]
#[path = "../../../tests/agents/reported_version.rs"]
mod tests;
