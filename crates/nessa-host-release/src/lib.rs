#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use serde::Deserialize;
use std::collections::BTreeMap;

const RELEASE_CONFIG: &str = include_str!("../../../src-tauri/tauri.conf.json");
pub const RELEASES: &str = "https://github.com/nessalabs/nessa-agent/releases/download";
pub const LATEST: &str = "https://github.com/nessalabs/nessa-agent/releases/latest/download";

#[derive(Deserialize)]
struct ReleaseConfig {
    version: String,
    plugins: Plugins,
}
#[derive(Deserialize)]
struct Plugins {
    updater: Updater,
}
#[derive(Deserialize)]
struct Updater {
    pubkey: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HostManifest {
    schema: u32,
    version: String,
    bundles: BTreeMap<String, HostBundle>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HostBundle {
    file: String,
    sha256: String,
    size: u64,
    glibc: String,
    #[allow(dead_code)]
    libraries: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostRelease {
    pub version: String,
    pub file: String,
    pub sha256: String,
    pub size: u64,
    pub glibc: String,
    pub url: String,
}

pub fn release_identity() -> (String, String) {
    let config: ReleaseConfig =
        serde_json::from_str(RELEASE_CONFIG).expect("tauri.conf.json parses");
    (config.version, config.plugins.updater.pubkey)
}

pub fn host_manifest_url(version: Option<&str>, name: &str) -> String {
    match version {
        Some(version) => format!("{RELEASES}/v{version}/{name}"),
        None => format!("{LATEST}/{name}"),
    }
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_safe_filename(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 255
        && !value.starts_with('.')
        && !value.contains("..")
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ParsedVersion<'a> {
    major: u64,
    minor: u64,
    patch: u64,
    prerelease: Option<&'a str>,
}

fn parse_version(value: &str) -> Option<ParsedVersion<'_>> {
    if value.is_empty()
        || value.len() > 128
        || value.contains("..")
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
    {
        return None;
    }
    let (core, prerelease) = match value.split_once('-') {
        Some((core, pre)) => {
            if pre.is_empty() || pre.split('.').any(|part| part.is_empty()) {
                return None;
            }
            (core, Some(pre))
        }
        None => (value, None),
    };
    let mut parts = core.split('.');
    let major = parse_numeric_part(parts.next()?)?;
    let minor = parse_numeric_part(parts.next()?)?;
    let patch = parse_numeric_part(parts.next()?)?;
    if parts.next().is_some() {
        return None;
    }
    Some(ParsedVersion {
        major,
        minor,
        patch,
        prerelease,
    })
}

fn parse_numeric_part(part: &str) -> Option<u64> {
    if part.is_empty() || (part.len() > 1 && part.starts_with('0')) {
        return None;
    }
    if !part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

fn compare_prerelease(left: &str, right: &str) -> std::cmp::Ordering {
    let mut left_parts = left.split('.');
    let mut right_parts = right.split('.');
    loop {
        match (left_parts.next(), right_parts.next()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(a), Some(b)) => {
                let ord = match (parse_numeric_part(a), parse_numeric_part(b)) {
                    (Some(an), Some(bn)) => an.cmp(&bn),
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    (None, None) => a.cmp(b),
                };
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

impl Ord for ParsedVersion<'_> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.prerelease, other.prerelease) {
                (None, None) => std::cmp::Ordering::Equal,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (Some(_), None) => std::cmp::Ordering::Less,
                (Some(left), Some(right)) => compare_prerelease(left, right),
            })
    }
}

impl PartialOrd for ParsedVersion<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

pub fn version_at_least(candidate: &str, minimum: &str) -> bool {
    match (parse_version(candidate), parse_version(minimum)) {
        (Some(candidate), Some(minimum)) => candidate >= minimum,
        _ => false,
    }
}

fn signed(public_key: &str, manifest: &[u8], signature: &str, what: &str) -> Result<(), String> {
    use base64::Engine as _;
    let text = |encoded: &str, what: &str| {
        base64::engine::general_purpose::STANDARD
            .decode(encoded.trim())
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or_else(|| format!("the {what} is not base64 text"))
    };
    let key = minisign_verify::PublicKey::decode(&text(public_key, "updater key")?)
        .map_err(|_| "the updater key is not a minisign key".to_owned())?;
    let signature = minisign_verify::Signature::decode(&text(signature, "manifest signature")?)
        .map_err(|_| format!("the {what} signature is not a minisign signature"))?;
    key.verify(manifest, &signature, false)
        .map_err(|_| format!("the {what} is not signed with the updater key"))
}

fn parse_host_release(
    version: Option<&str>,
    minimum_version: Option<&str>,
    manifest: &[u8],
    target: &str,
) -> Result<HostRelease, String> {
    let manifest: HostManifest =
        serde_json::from_slice(manifest).map_err(|_| "the host manifest is not one".to_owned())?;
    if manifest.schema != 1 || version.is_some_and(|version| manifest.version != version) {
        return Err(format!(
            "the host manifest describes {}, not this build's {}",
            manifest.version,
            version.unwrap_or_default()
        ));
    }
    let parsed_version = parse_version(&manifest.version).ok_or_else(|| {
        format!(
            "the host manifest names an invalid version {}",
            manifest.version
        )
    })?;
    if let Some(floor) = minimum_version {
        let parsed_floor = parse_version(floor)
            .ok_or_else(|| format!("minimum version floor {floor} is invalid"))?;
        if parsed_version < parsed_floor {
            return Err(format!(
                "the host manifest version {} is older than the minimum allowed {floor}",
                manifest.version
            ));
        }
    }
    let version = manifest.version.as_str();
    let bundle = manifest
        .bundles
        .get(target)
        .filter(|bundle| is_sha256(&bundle.sha256))
        .ok_or_else(|| format!("the release has no {target} bundle"))?;
    if !is_safe_filename(&bundle.file) {
        return Err(format!(
            "the host manifest names an invalid bundle file {}",
            bundle.file
        ));
    }
    if bundle.size == 0 {
        return Err("the host manifest names an empty bundle".to_owned());
    }
    Ok(HostRelease {
        version: version.to_owned(),
        file: bundle.file.clone(),
        sha256: bundle.sha256.clone(),
        size: bundle.size,
        glibc: bundle.glibc.clone(),
        url: format!("{RELEASES}/v{version}/{}", bundle.file),
    })
}

pub fn checked_host_release(
    version: Option<&str>,
    public_key: &str,
    manifest: &[u8],
    signature: &str,
    target: &str,
) -> Result<HostRelease, String> {
    signed(public_key, manifest, signature, "host manifest")?;
    parse_host_release(version, None, manifest, target)
}

pub fn checked_host_release_at_least(
    minimum_version: &str,
    public_key: &str,
    manifest: &[u8],
    signature: &str,
    target: &str,
) -> Result<HostRelease, String> {
    signed(public_key, manifest, signature, "host manifest")?;
    parse_host_release(None, Some(minimum_version), manifest, target)
}

pub const SANDBOX_MANIFEST: &str = "sandbox-manifest.json";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SandboxManifest {
    schema: u32,
    version: String,
    archive: SandboxFile,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SandboxFile {
    file: String,
    sha256: String,
    size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SandboxArchive {
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

fn parse_sandbox_archive(version: &str, manifest: &[u8]) -> Result<SandboxArchive, String> {
    let manifest: SandboxManifest = serde_json::from_slice(manifest)
        .map_err(|_| "the sandbox manifest is not one".to_owned())?;
    if manifest.schema != 1 || manifest.version != version {
        return Err(format!(
            "the sandbox manifest describes {}, not {version}",
            manifest.version
        ));
    }
    if parse_version(&manifest.version).is_none() {
        return Err(format!(
            "the sandbox manifest names an invalid version {}",
            manifest.version
        ));
    }
    if !is_sha256(&manifest.archive.sha256) {
        return Err("the sandbox manifest names no sha256".to_owned());
    }
    if !is_safe_filename(&manifest.archive.file) {
        return Err(format!(
            "the sandbox manifest names an invalid archive file {}",
            manifest.archive.file
        ));
    }
    if manifest.archive.size == 0 {
        return Err("the sandbox manifest names an empty archive".to_owned());
    }
    Ok(SandboxArchive {
        url: format!("{RELEASES}/v{version}/{}", manifest.archive.file),
        sha256: manifest.archive.sha256,
        size: manifest.archive.size,
    })
}

pub fn checked_sandbox_archive(
    version: &str,
    public_key: &str,
    manifest: &[u8],
    signature: &str,
) -> Result<SandboxArchive, String> {
    signed(public_key, manifest, signature, "sandbox manifest")?;
    parse_sandbox_archive(version, manifest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host_json(version: &str, file: &str, size: u64) -> Vec<u8> {
        serde_json::json!({
            "schema": 1,
            "version": version,
            "bundles": {
                "linux-x86_64": {
                    "file": file,
                    "sha256": "a".repeat(64),
                    "size": size,
                    "glibc": "2.28",
                    "libraries": []
                }
            }
        })
        .to_string()
        .into_bytes()
    }

    fn sandbox_json(version: &str, file: &str, size: u64) -> Vec<u8> {
        serde_json::json!({
            "schema": 1,
            "version": version,
            "archive": {
                "file": file,
                "sha256": "c".repeat(64),
                "size": size
            }
        })
        .to_string()
        .into_bytes()
    }

    #[test]
    fn rejects_path_traversal_query_fragment_and_control_chars_in_tokens() {
        for bad_file in [
            "",
            ".",
            "..",
            ".hidden",
            "../evil.tar.zst",
            "sub/evil.tar.zst",
            "evil.tar.zst?x=1",
            "evil.tar.zst#frag",
            "evil\n.tar.zst",
            "evil\0.tar.zst",
            "evil%2f.tar.zst",
        ] {
            let host = host_json("1.2.3", bad_file, 100);
            assert!(
                parse_host_release(Some("1.2.3"), None, &host, "linux-x86_64").is_err(),
                "host file {bad_file:?} must be rejected"
            );
            let sandbox = sandbox_json("1.2.3", bad_file, 100);
            assert!(
                parse_sandbox_archive("1.2.3", &sandbox).is_err(),
                "sandbox file {bad_file:?} must be rejected"
            );
        }

        for bad_version in [
            "",
            "../1.0.0",
            "1.0.0/evil",
            "1.0.0?x=1",
            "1.0.0#frag",
            "1.0.0\r\n",
            "1.0",
            "not-a-version",
        ] {
            let host = host_json(bad_version, "nessa.tar.zst", 100);
            assert!(
                parse_host_release(None, None, &host, "linux-x86_64").is_err(),
                "host version {bad_version:?} must be rejected"
            );
            let sandbox = sandbox_json(bad_version, "sandbox.tar.gz", 100);
            assert!(
                parse_sandbox_archive(bad_version, &sandbox).is_err(),
                "sandbox version {bad_version:?} must be rejected"
            );
        }
    }

    #[test]
    fn rejects_zero_size_archives() {
        let host = host_json("1.2.3", "nessa.tar.zst", 0);
        assert!(parse_host_release(Some("1.2.3"), None, &host, "linux-x86_64").is_err());
        let sandbox = sandbox_json("1.2.3", "sandbox.tar.gz", 0);
        assert!(parse_sandbox_archive("1.2.3", &sandbox).is_err());
    }

    #[test]
    fn monotonic_version_floor_blocks_downgrades() {
        assert!(version_at_least("1.2.3", "1.2.3"));
        assert!(version_at_least("1.2.4", "1.2.3"));
        assert!(version_at_least("1.10.0", "1.2.9"));
        assert!(version_at_least("1.2.3", "1.2.3-rc.1"));
        assert!(version_at_least("1.2.3-rc.2", "1.2.3-rc.1"));
        assert!(!version_at_least("1.2.2", "1.2.3"));
        assert!(!version_at_least("1.2.3-rc.1", "1.2.3"));

        let older = host_json("1.2.2", "nessa-1.2.2.tar.zst", 1234);
        assert!(parse_host_release(None, Some("1.2.3"), &older, "linux-x86_64").is_err());
        let newer = host_json("1.2.3", "nessa-1.2.3.tar.zst", 1234);
        let release = parse_host_release(None, Some("1.2.3"), &newer, "linux-x86_64").unwrap();
        assert_eq!(release.size, 1234);
    }
}
