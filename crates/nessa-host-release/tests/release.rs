use base64::Engine as _;
use nessa_host_release::{
    checked_host_release, checked_sandbox_archive, host_manifest_url, release_identity, LATEST,
    RELEASES,
};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fixture {
    public_key: String,
    other_public_key: String,
    manifest: String,
    signature: String,
}

const TARGET: &str = "linux-x86_64";

fn fixture() -> Fixture {
    serde_json::from_str(include_str!("signed-manifest.json")).unwrap()
}

#[test]
fn a_signed_manifest_names_the_bundle_of_the_asked_machine() {
    let f = fixture();
    for version in [Some("9.9.9"), None] {
        let release = checked_host_release(
            version,
            &f.public_key,
            f.manifest.as_bytes(),
            &f.signature,
            TARGET,
        )
        .unwrap();
        assert_eq!(release.version, "9.9.9");
        assert_eq!(release.url, format!("{RELEASES}/v9.9.9/{}", release.file));
        assert_eq!(release.sha256, "a".repeat(64));
    }
}

#[test]
fn another_key_version_machine_or_changed_bytes_are_refused() {
    let f = fixture();
    let changed = f.manifest.replace("aaaa", "bbbb");
    for (version, key, manifest, target) in [
        ("9.9.9", &f.other_public_key, &f.manifest, TARGET),
        ("9.9.8", &f.public_key, &f.manifest, TARGET),
        ("9.9.9", &f.public_key, &changed, TARGET),
        ("9.9.9", &f.public_key, &f.manifest, "plan9-mips"),
    ] {
        assert!(checked_host_release(
            Some(version),
            key,
            manifest.as_bytes(),
            &f.signature,
            target
        )
        .is_err());
    }
}

#[test]
fn a_manifest_is_read_from_its_own_release_or_the_latest() {
    assert_eq!(
        host_manifest_url(Some("1.2.3"), "a.json"),
        format!("{RELEASES}/v1.2.3/a.json")
    );
    assert_eq!(
        host_manifest_url(None, "a.json"),
        format!("{LATEST}/a.json")
    );
}

#[test]
fn this_build_reads_its_own_version_and_key() {
    let (version, public_key) = release_identity();
    assert!(!version.is_empty());
    let key = base64::engine::general_purpose::STANDARD
        .decode(public_key)
        .unwrap();
    assert!(minisign_verify::PublicKey::decode(&String::from_utf8(key).unwrap()).is_ok());
}

fn sandbox_fixture() -> Fixture {
    serde_json::from_str(include_str!("signed-sandbox-manifest.json")).unwrap()
}

#[test]
fn spec_awsimg_006_the_signed_sandbox_manifest_names_the_archive() {
    let f = sandbox_fixture();
    let archive =
        checked_sandbox_archive("9.9.9", &f.public_key, f.manifest.as_bytes(), &f.signature)
            .unwrap();
    assert_eq!(archive.sha256, "c".repeat(64));
    assert_eq!(
        archive.url,
        format!("{RELEASES}/v9.9.9/nessa-sandbox-9.9.9-linux-aarch64.tar.gz")
    );
}

#[test]
fn spec_awsimg_006_a_sandbox_manifest_of_another_key_version_kind_or_bytes_is_refused() {
    let (f, host) = (sandbox_fixture(), fixture());
    let changed = f.manifest.replace("cccc", "dddd");
    for (version, key, manifest, signature) in [
        ("9.9.9", &f.other_public_key, &f.manifest, &f.signature),
        ("9.9.8", &f.public_key, &f.manifest, &f.signature),
        ("9.9.9", &f.public_key, &changed, &f.signature),
        ("9.9.9", &host.public_key, &host.manifest, &host.signature),
    ] {
        assert!(checked_sandbox_archive(version, key, manifest.as_bytes(), signature).is_err());
    }
}
