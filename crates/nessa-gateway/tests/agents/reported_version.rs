use super::{BandVersion, VerifiedVersion};
use nessa_catalog::domain::{Band, BandAdapter, CliVersion};
use nessa_sdk::application::agent_execution::providers::{ReportedVersion, VersionFit};
use nessa_types::agents::runtimes::RuntimeRefusal;

fn version(text: &str) -> CliVersion {
    CliVersion::parse(text).unwrap()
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
    };
    assert_eq!(verified.check("1.2.5"), Ok(VersionFit::Tested));
    for other in ["1.2.6", "1.4.0", "1.2.5-beta", "v1.2.5", ""] {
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
    };
    assert_eq!(
        verified.check("1.5.0"),
        Ok(VersionFit::AboveTested {
            max_tested: "1.4.0".into()
        })
    );
}

#[test]
fn spec_hostrt_020_direct_version_in_band() {
    let enforced = BandVersion(band(true));
    assert_eq!(enforced.check("1.2.0"), Ok(VersionFit::Tested));
    assert_eq!(enforced.check("1.4.0"), Ok(VersionFit::Tested));
    assert_eq!(enforced.check("1.1.9"), Err(RuntimeRefusal::Outdated));
    assert_eq!(enforced.check("1.3.0"), Err(RuntimeRefusal::Blocked));
    assert_eq!(enforced.check("1.4.1"), Err(RuntimeRefusal::Blocked));
    assert_eq!(enforced.check("latest"), Err(RuntimeRefusal::Invalid));
    let unenforced = BandVersion(band(false));
    assert_eq!(
        unenforced.check("2.0.0"),
        Ok(VersionFit::AboveTested {
            max_tested: "1.4.0".into()
        })
    );
    assert_eq!(unenforced.check("1.3.0"), Err(RuntimeRefusal::Blocked));
}
