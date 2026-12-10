use crate::agents::domain::runtime_resolution::Fit;
use nessa_catalog::domain::{Band, CliVersion};
use nessa_sdk::application::agent_execution::providers::{ReportedVersion, VersionFit};
use nessa_types::agents::runtimes::RuntimeRefusal;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedVersion {
    pub version: CliVersion,
    pub band: Band,
}

impl ReportedVersion for VerifiedVersion {
    fn check(&self, reported: &str) -> Result<VersionFit, RuntimeRefusal> {
        if CliVersion::parse(reported).as_ref() != Some(&self.version) {
            return Err(RuntimeRefusal::Changed);
        }
        fit(&self.band, &self.version)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BandVersion(pub Band);

impl ReportedVersion for BandVersion {
    fn check(&self, reported: &str) -> Result<VersionFit, RuntimeRefusal> {
        let version = CliVersion::parse(reported).ok_or(RuntimeRefusal::Invalid)?;
        fit(&self.0, &version)
    }
}

fn fit(band: &Band, version: &CliVersion) -> Result<VersionFit, RuntimeRefusal> {
    match Fit::of(band, version) {
        Fit::InBand => Ok(VersionFit::Tested),
        Fit::AboveTested => Ok(VersionFit::AboveTested {
            max_tested: band.max_tested_cli_version.to_string(),
        }),
        Fit::Below => Err(RuntimeRefusal::Outdated),
        Fit::Blocked | Fit::AboveEnforced => Err(RuntimeRefusal::Blocked),
    }
}

#[cfg(test)]
#[path = "../../../tests/agents/reported_version.rs"]
mod tests;
