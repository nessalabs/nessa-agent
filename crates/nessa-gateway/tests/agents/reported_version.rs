use super::{BandVersion, VerifiedVersion};
use nessa_catalog::domain::{Band, BandAdapter, CliVersion, Detection, PlatformPaths};
use nessa_sdk::application::agent_execution::providers::{ReportedVersion, VersionFit};
use nessa_types::agents::runtimes::RuntimeRefusal;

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

fn in_band(enforce_max_tested: bool) -> BandVersion {
    BandVersion {
        band: band(enforce_max_tested),
        detection: detection(),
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

#[test]
fn spec_hostrt_020_direct_version_is_the_verified_one() {
    let verified = VerifiedVersion {
        version: version("1.2.5"),
        band: band(true),
        detection: detection(),
    };
    for same in ["1.2.5", "1.2.5-nightly", "1.2.5+abc", "opencode 1.2.5"] {
        assert_eq!(verified.check(same), Ok(VersionFit::Tested), "{same}");
    }
    for other in ["1.2.6", "1.4.0", "1.2", ""] {
        assert_eq!(
            verified.check(other),
            Err(RuntimeRefusal::Changed),
            "{other}"
        );
    }
}

#[test]
fn spec_hostrt_021_above_unenforced_max_runs() {
    let verified = VerifiedVersion {
        version: version("1.5.0"),
        band: band(false),
        detection: detection(),
    };
    assert_eq!(
        verified.check("1.5.0-nightly"),
        Ok(VersionFit::AboveTested {
            version: "1.5.0".into(),
            max_tested: "1.4.0".into()
        })
    );
}

#[test]
fn spec_hostrt_020_direct_version_in_band() {
    let enforced = in_band(true);
    assert_eq!(enforced.check("1.2.0"), Ok(VersionFit::Tested));
    assert_eq!(enforced.check("1.4.0"), Ok(VersionFit::Tested));
    assert_eq!(enforced.check("1.1.9"), Err(RuntimeRefusal::Outdated));
    assert_eq!(enforced.check("1.3.0"), Err(RuntimeRefusal::Blocked));
    assert_eq!(enforced.check("1.4.1"), Err(RuntimeRefusal::Blocked));
    assert_eq!(enforced.check("latest"), Err(RuntimeRefusal::Invalid));
    let unenforced = in_band(false);
    assert_eq!(
        unenforced.check("2.0.0"),
        Ok(VersionFit::AboveTested {
            version: "2.0.0".into(),
            max_tested: "1.4.0".into()
        })
    );
    assert_eq!(unenforced.check("1.3.0"), Err(RuntimeRefusal::Blocked));
}
