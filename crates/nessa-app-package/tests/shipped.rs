use nessa_app_package::{shipped_package, shipped_version, ShippedRefusal};
use nessa_apps_core::shipped::{ShippedVersion, MAX_SHIPPED_PACKAGE_VERSION_BYTES, SHIPPED};

#[test]
fn spec_plugin_018_every_shipped_package_verifies_to_its_listed_digest() {
    assert!(!SHIPPED.is_empty());
    for version in SHIPPED {
        let package = shipped_package(version)
            .unwrap_or_else(|refusal| panic!("{} does not verify: {refusal:?}", version.app));
        assert_eq!(package.manifest().app_id().as_str(), version.app);
        assert_eq!(package.digest(), version.digest);
        assert!(package.manifest().package_version().len() <= MAX_SHIPPED_PACKAGE_VERSION_BYTES);
        assert!(package.manifest().source().is_none(), "{}", version.app);
        assert_eq!(shipped_version(version.app, version.digest), Some(version));
    }
}

#[test]
fn spec_plugin_018_a_shipped_version_at_another_digest_is_refused() {
    let listed = SHIPPED[0];
    let stale = ShippedVersion {
        digest: "0000000000000000000000000000000000000000000000000000000000000000",
        ..listed
    };
    assert_eq!(
        shipped_package(&stale).err(),
        Some(ShippedRefusal::OtherDigest)
    );
    assert_eq!(shipped_version(stale.app, stale.digest), None);
    let unbundled = ShippedVersion {
        app: "not-bundled",
        ..listed
    };
    assert_eq!(
        shipped_package(&unbundled).err(),
        Some(ShippedRefusal::NotBundled)
    );
}
