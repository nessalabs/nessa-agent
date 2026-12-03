//! What a new Cloud Box installs: this build's own release, read from its
//! signed host manifest (docs/state/services/gateway/cloud-box-install.md).
//! The VM is handed only a URL and a sha256 that came from a manifest whose
//! signature and version were checked here.
use crate::workspaces::application::BoxFuture;
use crate::workspaces::domain::CloudBoxError;
use serde::Deserialize;
use std::{collections::BTreeMap, time::Duration};

/// The app's release file: its version and the updater's public key, the
/// same ones the installed app trusts.
const RELEASE_CONFIG: &str = include_str!("../../../../../src-tauri/tauri.conf.json");
/// The pinned `cloudflared` the box's app tunnel runs.
const TUNNEL_PINS: &str =
    include_str!("../../../../nessa-device-pairing/data/tunnel-releases.json");
/// Where every release's assets are downloaded from.
const RELEASES: &str = "https://github.com/nessalabs/nessa-agent/releases/download";
/// The latest published release's assets.
const LATEST: &str = "https://github.com/nessalabs/nessa-agent/releases/latest/download";
/// The bundle a Cloud Box runs.
const TARGET: &str = "linux-x86_64";
/// The most of a manifest or signature that is read.
const MAX_ASSET_BYTES: usize = 64 * 1024;
const CALL_TIMEOUT: Duration = Duration::from_secs(30);

/// One release's bundle and the pinned tunnel, as the VM's installer takes
/// them.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoxRelease {
    pub version: String,
    pub bundle_url: String,
    pub bundle_sha256: String,
    pub cloudflared_url: String,
    pub cloudflared_sha256: String,
}

impl BoxRelease {
    /// The installer's command line: every argument is checked to hold only
    /// characters that need no quoting.
    pub(crate) fn install_command(&self, installer: &str) -> Result<String, CloudBoxError> {
        let plain = |value: &str| {
            !value.is_empty()
                && value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"%+-./:=_~".contains(&b))
        };
        let arguments = [
            &self.bundle_url,
            &self.bundle_sha256,
            &self.version,
            &self.cloudflared_url,
            &self.cloudflared_sha256,
        ];
        if !arguments.iter().all(|value| plain(value)) {
            return Err(CloudBoxError::BootstrapFailed(
                "the release names an address the installer cannot be given".into(),
            ));
        }
        let mut command = format!("bash {installer}");
        for value in arguments {
            command.push(' ');
            command.push_str(value);
        }
        Ok(command)
    }
}

/// Where a new box's release comes from.
pub trait BoxReleases: Send + Sync {
    fn release(&self) -> BoxFuture<'_, Result<BoxRelease, CloudBoxError>>;
}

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
#[serde(rename_all = "camelCase")]
struct TunnelPins {
    builds: Vec<TunnelBuild>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TunnelBuild {
    operating_system: String,
    architecture: String,
    url: String,
    packaging: String,
    program_digest: String,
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

/// One release's Linux bundle, from a host manifest whose signature and
/// version were checked: what a Cloud Box and `nessa host add` both install.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostRelease {
    pub version: String,
    pub file: String,
    pub sha256: String,
    /// The oldest glibc the bundle runs on.
    pub glibc: String,
    /// Where the bundle is downloaded from.
    pub url: String,
}

/// This build's version and the updater key its releases are signed with.
pub fn release_identity() -> (String, String) {
    let config: ReleaseConfig =
        serde_json::from_str(RELEASE_CONFIG).expect("tauri.conf.json parses");
    (config.version, config.plugins.updater.pubkey)
}

/// Where a release's host manifest (`name` is it or its signature) is read:
/// `version`'s own, or the latest published one.
pub fn host_manifest_url(version: Option<&str>, name: &str) -> String {
    manifest_url(version, name)
}

fn refused(why: impl Into<String>) -> CloudBoxError {
    CloudBoxError::BootstrapFailed(why.into())
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The release `manifest` describes, once `signature` verifies it with
/// `public_key` (both base64 minisign files, as Tauri writes them) and it
/// names a Linux bundle and `version`, or any version when `version` is
/// `None` (a build with no release of its own takes the latest one).
pub fn checked_host_release(
    version: Option<&str>,
    public_key: &str,
    manifest: &[u8],
    signature: &str,
) -> Result<HostRelease, String> {
    verified_bundle(version, public_key, manifest, signature).map_err(|error| match error {
        CloudBoxError::BootstrapFailed(why) => why,
        other => other.to_string(),
    })
}

fn verified_bundle(
    version: Option<&str>,
    public_key: &str,
    manifest: &[u8],
    signature: &str,
) -> Result<HostRelease, CloudBoxError> {
    use base64::Engine as _;
    let text = |encoded: &str, what: &str| {
        base64::engine::general_purpose::STANDARD
            .decode(encoded.trim())
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or_else(|| refused(format!("the {what} is not base64 text")))
    };
    let key = minisign_verify::PublicKey::decode(&text(public_key, "updater key")?)
        .map_err(|_| refused("the updater key is not a minisign key"))?;
    let signature = minisign_verify::Signature::decode(&text(signature, "manifest signature")?)
        .map_err(|_| refused("the host manifest signature is not a minisign signature"))?;
    key.verify(manifest, &signature, false)
        .map_err(|_| refused("the host manifest is not signed with the updater key"))?;
    let manifest: HostManifest =
        serde_json::from_slice(manifest).map_err(|_| refused("the host manifest is not one"))?;
    if manifest.schema != 1 || version.is_some_and(|version| manifest.version != version) {
        return Err(refused(format!(
            "the host manifest describes {}, not this build's {}",
            manifest.version,
            version.unwrap_or_default()
        )));
    }
    let version = manifest.version.as_str();
    let bundle = manifest
        .bundles
        .get(TARGET)
        .filter(|bundle| is_sha256(&bundle.sha256))
        .ok_or_else(|| refused(format!("the release has no {TARGET} bundle")))?;
    Ok(HostRelease {
        version: version.to_owned(),
        file: bundle.file.clone(),
        sha256: bundle.sha256.clone(),
        glibc: bundle.glibc.clone(),
        url: format!("{RELEASES}/v{version}/{}", bundle.file),
    })
}

/// The box release of the host bundle `manifest` names (see
/// [`checked_host_release`]) with the pinned tunnel program beside it.
fn checked_release(
    version: Option<&str>,
    public_key: &str,
    manifest: &[u8],
    signature: &str,
) -> Result<BoxRelease, CloudBoxError> {
    let bundle = verified_bundle(version, public_key, manifest, signature)?;
    let pins: TunnelPins = serde_json::from_str(TUNNEL_PINS).expect("tunnel pins parse");
    let tunnel = pins
        .builds
        .into_iter()
        .find(|build| {
            build.operating_system == "linux"
                && build.architecture == "x86_64"
                && build.packaging == "program"
        })
        .expect("a linux x86_64 cloudflared is pinned");
    Ok(BoxRelease {
        version: bundle.version,
        bundle_url: bundle.url,
        bundle_sha256: bundle.sha256,
        cloudflared_url: tunnel.url,
        cloudflared_sha256: tunnel.program_digest,
    })
}

/// This build's release on GitHub.
pub struct GitHubBoxReleases {
    version: String,
    public_key: String,
}

impl Default for GitHubBoxReleases {
    fn default() -> Self {
        let config: ReleaseConfig =
            serde_json::from_str(RELEASE_CONFIG).expect("tauri.conf.json parses");
        Self {
            version: config.version,
            public_key: config.plugins.updater.pubkey,
        }
    }
}

/// Where a release's manifest is read from: this build's own, or the latest
/// published one.
fn manifest_url(version: Option<&str>, name: &str) -> String {
    match version {
        Some(version) => format!("{RELEASES}/v{version}/{name}"),
        None => format!("{LATEST}/{name}"),
    }
}

impl GitHubBoxReleases {
    /// `None` when the release does not exist (404): this build was never
    /// published. Any other failure is an error, never a reason to look
    /// elsewhere.
    async fn asset(
        &self,
        client: &reqwest::Client,
        version: Option<&str>,
        name: &str,
    ) -> Result<Option<Vec<u8>>, CloudBoxError> {
        let url = manifest_url(version, name);
        let unavailable = || refused(format!("{url} could not be read"));
        let mut response = client.get(&url).send().await.map_err(|_| unavailable())?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !response.status().is_success() {
            return Err(unavailable());
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| unavailable())? {
            body.extend_from_slice(&chunk);
            if body.len() > MAX_ASSET_BYTES {
                return Err(unavailable());
            }
        }
        Ok(Some(body))
    }

    /// The manifest and signature of `version`'s release, `None` when it was
    /// never published.
    async fn signed(
        &self,
        client: &reqwest::Client,
        version: Option<&str>,
    ) -> Result<Option<(Vec<u8>, String)>, CloudBoxError> {
        let Some(manifest) = self.asset(client, version, "host-manifest.json").await? else {
            return Ok(None);
        };
        let signature = self
            .asset(client, version, "host-manifest.json.sig")
            .await?
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or_else(|| refused("the host manifest has no readable signature"))?;
        Ok(Some((manifest, signature)))
    }
}

impl BoxReleases for GitHubBoxReleases {
    fn release(&self) -> BoxFuture<'_, Result<BoxRelease, CloudBoxError>> {
        Box::pin(async move {
            let _ = rustls::crypto::ring::default_provider().install_default();
            let client = reqwest::Client::builder()
                .timeout(CALL_TIMEOUT)
                .user_agent("Nessa")
                .build()
                .map_err(|_| refused("no HTTP client could be made"))?;
            // This build's own release when it was published; otherwise (a
            // local or unreleased build) the latest published one.
            let own = Some(self.version.as_str());
            if let Some((manifest, signature)) = self.signed(&client, own).await? {
                return checked_release(own, &self.public_key, &manifest, &signature);
            }
            let (manifest, signature) = self.signed(&client, None).await?.ok_or_else(|| {
                refused(format!(
                    "neither v{} nor any later release is published",
                    self.version
                ))
            })?;
            checked_release(None, &self.public_key, &manifest, &signature)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Fixture {
        public_key: String,
        other_public_key: String,
        manifest: String,
        signature: String,
    }

    fn fixture() -> Fixture {
        serde_json::from_str(include_str!("box_release_fixture.json")).unwrap()
    }

    #[test]
    fn a_signed_manifest_for_this_version_names_its_bundle_and_the_pinned_tunnel() {
        let f = fixture();
        let release = checked_release(
            Some("9.9.9"),
            &f.public_key,
            f.manifest.as_bytes(),
            &f.signature,
        )
        .unwrap();
        assert_eq!(
            release.bundle_url,
            format!("{RELEASES}/v9.9.9/nessa-host-9.9.9-linux-x86_64.tar.zst")
        );
        assert_eq!(release.bundle_sha256, "a".repeat(64));
        assert!(release.cloudflared_url.ends_with("cloudflared-linux-amd64"));
        assert!(is_sha256(&release.cloudflared_sha256));
        let command = release
            .install_command("~/.nessa-box/install-cloud-box")
            .unwrap();
        assert!(command.starts_with("bash ~/.nessa-box/install-cloud-box https://"));
    }

    #[test]
    fn another_key_another_version_or_changed_bytes_are_refused() {
        let f = fixture();
        assert!(checked_release(
            Some("9.9.9"),
            &f.other_public_key,
            f.manifest.as_bytes(),
            &f.signature
        )
        .is_err());
        assert!(checked_release(
            Some("9.9.8"),
            &f.public_key,
            f.manifest.as_bytes(),
            &f.signature
        )
        .is_err());
        let changed = f.manifest.replace("aaaa", "bbbb");
        assert!(checked_release(
            Some("9.9.9"),
            &f.public_key,
            changed.as_bytes(),
            &f.signature
        )
        .is_err());
    }

    #[test]
    fn a_build_without_its_own_release_takes_any_signed_one() {
        let f = fixture();
        let release =
            checked_release(None, &f.public_key, f.manifest.as_bytes(), &f.signature).unwrap();
        assert_eq!(release.version, "9.9.9");
        assert!(release.bundle_url.contains("/v9.9.9/"));
        assert!(checked_release(
            None,
            &f.other_public_key,
            f.manifest.as_bytes(),
            &f.signature
        )
        .is_err());
        assert_eq!(
            manifest_url(None, "host-manifest.json"),
            format!("{LATEST}/host-manifest.json")
        );
    }

    #[test]
    fn an_argument_that_would_need_quoting_is_refused() {
        let f = fixture();
        let mut release = checked_release(
            Some("9.9.9"),
            &f.public_key,
            f.manifest.as_bytes(),
            &f.signature,
        )
        .unwrap();
        release.bundle_url.push_str(" ; rm -rf ~");
        assert!(release.install_command("installer").is_err());
    }

    #[test]
    fn this_build_reads_its_own_version_and_key() {
        let config: ReleaseConfig = serde_json::from_str(RELEASE_CONFIG).unwrap();
        assert!(!config.version.is_empty());
        assert!(minisign_verify::PublicKey::decode(
            &String::from_utf8(
                base64::Engine::decode(
                    &base64::engine::general_purpose::STANDARD,
                    config.plugins.updater.pubkey
                )
                .unwrap()
            )
            .unwrap()
        )
        .is_ok());
    }
}
