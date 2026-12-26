//! What a new Cloud Box installs: this build's own release, read from its
//! signed host manifest (docs/state/services/gateway/cloud-box-install.md).
//! The VM is handed only a URL and a sha256 that came from a manifest whose
//! signature and version were checked here.
use crate::workspaces::application::BoxFuture;
use crate::workspaces::domain::CloudBoxError;
use nessa_host_release::{
    checked_host_release, checked_sandbox_archive, host_manifest_url, release_identity,
    SandboxArchive, SANDBOX_MANIFEST,
};
use serde::Deserialize;
use std::{ffi::OsStr, num::NonZeroU32, path::Path, time::Duration};
use workspace_sdk::domain::machines::Lifetime;

/// The pinned `cloudflared` the box's app tunnel runs.
const TUNNEL_PINS: &str =
    include_str!("../../../../nessa-device-pairing/data/tunnel-releases.json");
/// The bundle a Cloud Box runs.
const BOX_TARGET: &str = "linux-x86_64";
/// The most of a manifest or signature that is read.
const MAX_ASSET_BYTES: usize = 64 * 1024;
const HOST_MANIFEST: &str = "host-manifest.json";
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
            return Err(CloudBoxError::SetupFailed(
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

    fn sandbox_archive<'a>(
        &'a self,
        _version: &'a str,
    ) -> BoxFuture<'a, Result<Option<SandboxArchive>, CloudBoxError>> {
        Box::pin(async { Ok(None) })
    }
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

fn refused(why: impl Into<String>) -> CloudBoxError {
    CloudBoxError::SetupFailed(why.into())
}

fn checked_release(
    version: Option<&str>,
    public_key: &str,
    manifest: &[u8],
    signature: &str,
) -> Result<BoxRelease, CloudBoxError> {
    let bundle = checked_host_release(version, public_key, manifest, signature, BOX_TARGET)
        .map_err(refused)?;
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

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TestBoxes {
    release: BoxRelease,
    machine_stops_after_seconds: NonZeroU32,
}

impl TestBoxes {
    pub fn of(development: bool, at: Option<&OsStr>) -> Result<Option<Self>, String> {
        match at {
            Some(at) if development => Self::read(at.as_ref()).map(Some),
            _ => Ok(None),
        }
    }

    fn read(at: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(at).map_err(|error| error.to_string())?;
        let boxes: Self = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
        if let Some(bundle) = boxes.release.bundle_url.strip_prefix("file://") {
            std::fs::File::open(bundle).map_err(|error| format!("{bundle}: {error}"))?;
        }
        Ok(boxes)
    }

    pub fn machine_stops_after(&self) -> Lifetime {
        let seconds = self.machine_stops_after_seconds.get();
        Lifetime::Hard(Duration::from_secs(seconds.into()))
    }
}

impl BoxReleases for TestBoxes {
    fn release(&self) -> BoxFuture<'_, Result<BoxRelease, CloudBoxError>> {
        Box::pin(async { Ok(self.release.clone()) })
    }
}

/// This build's release on GitHub.
pub struct GitHubBoxReleases {
    version: String,
    public_key: String,
}

impl Default for GitHubBoxReleases {
    fn default() -> Self {
        let (version, public_key) = release_identity();
        Self {
            version,
            public_key,
        }
    }
}

fn client() -> Result<reqwest::Client, CloudBoxError> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .timeout(CALL_TIMEOUT)
        .user_agent("Nessa")
        .build()
        .map_err(|_| refused("no HTTP client could be made"))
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
        let url = host_manifest_url(version, name);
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
        name: &str,
    ) -> Result<Option<(Vec<u8>, String)>, CloudBoxError> {
        let Some(manifest) = self.asset(client, version, name).await? else {
            return Ok(None);
        };
        let signature = self
            .asset(client, version, &format!("{name}.sig"))
            .await?
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or_else(|| refused(format!("{name} has no readable signature")))?;
        Ok(Some((manifest, signature)))
    }
}

impl BoxReleases for GitHubBoxReleases {
    fn release(&self) -> BoxFuture<'_, Result<BoxRelease, CloudBoxError>> {
        Box::pin(async move {
            let client = client()?;
            // This build's own release when it was published; otherwise (a
            // local or unreleased build) the latest published one.
            let own = Some(self.version.as_str());
            if let Some((manifest, signature)) = self.signed(&client, own, HOST_MANIFEST).await? {
                return checked_release(own, &self.public_key, &manifest, &signature);
            }
            let (manifest, signature) = self
                .signed(&client, None, HOST_MANIFEST)
                .await?
                .ok_or_else(|| {
                    refused(format!(
                        "neither v{} nor any later release is published",
                        self.version
                    ))
                })?;
            checked_release(None, &self.public_key, &manifest, &signature)
        })
    }

    fn sandbox_archive<'a>(
        &'a self,
        version: &'a str,
    ) -> BoxFuture<'a, Result<Option<SandboxArchive>, CloudBoxError>> {
        Box::pin(async move {
            self.signed(&client()?, Some(version), SANDBOX_MANIFEST)
                .await?
                .map(|(manifest, signature)| {
                    checked_sandbox_archive(version, &self.public_key, &manifest, &signature)
                        .map_err(refused)
                })
                .transpose()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_host_release::{LATEST, RELEASES};

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Fixture {
        public_key: String,
        other_public_key: String,
        manifest: String,
        signature: String,
    }

    fn fixture() -> Fixture {
        serde_json::from_str(include_str!(
            "../../../../nessa-host-release/tests/signed-manifest.json"
        ))
        .unwrap()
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
        assert_eq!(release.cloudflared_sha256.len(), 64);
        assert!(release
            .cloudflared_sha256
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));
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
            host_manifest_url(None, "host-manifest.json"),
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

    fn test_file(ends: &str) -> (tempfile::NamedTempFile, tempfile::NamedTempFile) {
        let (bundle, file) = (
            tempfile::NamedTempFile::new().unwrap(),
            tempfile::NamedTempFile::new().unwrap(),
        );
        let release = serde_json::json!({
            "version": "0",
            "bundleUrl": format!("file://{}", bundle.path().display()),
            "bundleSha256": "a",
            "cloudflaredUrl": "https://c",
            "cloudflaredSha256": "d",
        });
        let content = format!(r#"{{"release":{release}{ends}}}"#);
        std::fs::write(file.path(), content).unwrap();
        (bundle, file)
    }

    #[test]
    fn spec_boxmachine_015_a_test_file_names_the_release_and_the_age() {
        let written = |ends: &str| {
            let (_bundle, file) = test_file(ends);
            TestBoxes::read(file.path())
        };
        let boxes = written(r#","machineStopsAfterSeconds":3600"#).unwrap();
        let hour = Lifetime::Hard(Duration::from_secs(3600));
        assert_eq!(boxes.machine_stops_after(), hour);
        for without_an_age in ["", r#","machineStopsAfterSeconds":0"#] {
            assert!(written(without_an_age).is_err());
        }
        let (bundle, file) = test_file(r#","machineStopsAfterSeconds":3600"#);
        drop(bundle);
        assert!(TestBoxes::read(file.path()).is_err());
    }

    #[test]
    fn spec_boxmachine_015_only_a_development_build_reads_the_test_file() {
        let (_bundle, file) = test_file(r#","machineStopsAfterSeconds":3600"#);
        let good = Some(file.path().as_os_str());
        let missing = Some(OsStr::new("/no/such/file"));
        assert!(TestBoxes::of(true, good).unwrap().is_some());
        assert!(TestBoxes::of(true, missing).is_err());
        assert_eq!(TestBoxes::of(true, None), Ok(None));
        for named in [good, missing, None] {
            assert_eq!(TestBoxes::of(false, named), Ok(None));
        }
    }
}
