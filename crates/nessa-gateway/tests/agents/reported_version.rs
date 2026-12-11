use super::{BandVersion, VerifiedVersion};
use nessa_catalog::domain::{Band, BandAdapter, CliVersion, Detection, PlatformPaths};
use nessa_sdk::application::agent_execution::providers::{ReportedVersion, VersionFit};
use nessa_types::agents::runtimes::RuntimeRefusal;
use nessa_types::agents::AgentId;

fn version(text: &str) -> CliVersion {
    CliVersion::parse(text).unwrap()
}

fn detection() -> Detection {
    Detection {
        names: vec!["opencode".into()],
        fallback_paths: PlatformPaths {
            linux: Vec::new(),
            macos: Vec::new(),
        },
        version_arguments: vec!["--version".into()],
        version_pattern: regex::Regex::new(r"([0-9]+\.[0-9]+\.[0-9]+)").unwrap(),
    }
}

fn band(enforce_max_tested: bool) -> Band {
    Band {
        adapter: BandAdapter::Direct,
        min_cli_version: version("1.2.0"),
        max_tested_cli_version: version("1.4.0"),
        enforce_max_tested,
        blocked_cli_versions: vec![version("1.3.0")],
    }
}

fn verified(at: &str, enforce_max_tested: bool) -> VerifiedVersion {
    VerifiedVersion {
        agent: AgentId::OPENCODE,
        version: version(at),
        band: band(enforce_max_tested),
        detection: detection(),
    }
}

fn in_band(enforce_max_tested: bool) -> BandVersion {
    BandVersion {
        agent: AgentId::OPENCODE,
        band: band(enforce_max_tested),
        detection: detection(),
    }
}

fn above(version: &str) -> VersionFit {
    VersionFit::AboveTested {
        agent: "opencode".into(),
        version: version.into(),
        max_tested: "1.4.0".into(),
    }
}

#[test]
fn spec_hostrt_020_direct_version_is_the_verified_one() {
    let verified = verified("1.2.5", true);
    for same in ["1.2.5", "1.2.5-nightly", "1.2.5+abc", "opencode 1.2.5"] {
        assert_eq!(verified.check(Some(same)), Ok(VersionFit::Tested), "{same}");
    }
    for other in ["1.2.6", "1.4.0", "1.2", ""] {
        assert_eq!(
            verified.check(Some(other)),
            Err(RuntimeRefusal::Changed),
            "{other}"
        );
    }
}

#[test]
fn spec_hostrt_021_above_unenforced_max_runs() {
    assert_eq!(
        verified("1.5.0", false).check(Some("1.5.0-nightly")),
        Ok(above("1.5.0"))
    );
}

#[test]
fn spec_hostrt_021_wrapped_cli_above_tested_audited() {
    assert_eq!(verified("1.5.0", false).check(None), Ok(above("1.5.0")));
    assert_eq!(verified("1.2.5", false).check(None), Ok(VersionFit::Tested));
}

#[test]
fn spec_hostrt_020_direct_version_in_band() {
    let enforced = in_band(true);
    assert_eq!(enforced.check(Some("1.2.0")), Ok(VersionFit::Tested));
    assert_eq!(enforced.check(Some("1.4.0")), Ok(VersionFit::Tested));
    assert_eq!(enforced.check(Some("1.1.9")), Err(RuntimeRefusal::Outdated));
    assert_eq!(enforced.check(Some("1.3.0")), Err(RuntimeRefusal::Blocked));
    assert_eq!(enforced.check(Some("1.4.1")), Err(RuntimeRefusal::Blocked));
    assert_eq!(enforced.check(Some("latest")), Err(RuntimeRefusal::Invalid));
    assert_eq!(enforced.check(None), Err(RuntimeRefusal::Invalid));
    let unenforced = in_band(false);
    assert_eq!(unenforced.check(Some("2.0.0")), Ok(above("2.0.0")));
    assert_eq!(
        unenforced.check(Some("1.3.0")),
        Err(RuntimeRefusal::Blocked)
    );
}
