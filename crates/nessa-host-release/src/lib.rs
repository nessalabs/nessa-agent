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
    #[allow(dead_code)]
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

pub fn checked_host_release(
    version: Option<&str>,
    public_key: &str,
    manifest: &[u8],
    signature: &str,
    target: &str,
) -> Result<HostRelease, String> {
    signed(public_key, manifest, signature, "host manifest")?;
    let manifest: HostManifest =
        serde_json::from_slice(manifest).map_err(|_| "the host manifest is not one".to_owned())?;
    if manifest.schema != 1 || version.is_some_and(|version| manifest.version != version) {
        return Err(format!(
            "the host manifest describes {}, not this build's {}",
            manifest.version,
            version.unwrap_or_default()
        ));
    }
    let version = manifest.version.as_str();
    let bundle = manifest
        .bundles
        .get(target)
        .filter(|bundle| is_sha256(&bundle.sha256))
        .ok_or_else(|| format!("the release has no {target} bundle"))?;
    Ok(HostRelease {
        version: version.to_owned(),
        file: bundle.file.clone(),
        sha256: bundle.sha256.clone(),
        glibc: bundle.glibc.clone(),
        url: format!("{RELEASES}/v{version}/{}", bundle.file),
    })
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
    #[allow(dead_code)]
    size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SandboxArchive {
    pub url: String,
    pub sha256: String,
}

pub fn checked_sandbox_archive(
    version: &str,
    public_key: &str,
    manifest: &[u8],
    signature: &str,
) -> Result<SandboxArchive, String> {
    signed(public_key, manifest, signature, "sandbox manifest")?;
    let manifest: SandboxManifest = serde_json::from_slice(manifest)
        .map_err(|_| "the sandbox manifest is not one".to_owned())?;
    if manifest.schema != 1 || manifest.version != version {
        return Err(format!(
            "the sandbox manifest describes {}, not {version}",
            manifest.version
        ));
    }
    if !is_sha256(&manifest.archive.sha256) {
        return Err("the sandbox manifest names no sha256".to_owned());
    }
    Ok(SandboxArchive {
        url: format!("{RELEASES}/v{version}/{}", manifest.archive.file),
        sha256: manifest.archive.sha256,
    })
}
