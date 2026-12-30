use crate::host_client::application::{Bundles, LocalBundle, Target};
use nessa_host_core::client::{bundle_target_of_elf, Platform};
use nessa_host_release::{
    checked_host_release, checked_host_release_at_least, host_manifest_url, release_identity,
    HostRelease,
};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

const MAX_ASSET_BYTES: u64 = 64 * 1024;
const MAX_BUNDLE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const CALL_TIMEOUT: Duration = Duration::from_secs(30);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30 * 60);

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path)
        .map_err(|error| format!("{} could not be read: {error}", path.display()))?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher)
        .map_err(|error| format!("{} could not be read: {error}", path.display()))?;
    Ok(hex::encode(hasher.finalize()))
}

fn private_directory(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .and_then(|()| std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)))
        .map_err(|error| format!("{} could not be made: {error}", path.display()))
}

fn at_root(path: &Path, name: &str) -> bool {
    let parts: Vec<_> = path
        .components()
        .filter(|component| !matches!(component, Component::CurDir))
        .collect();
    matches!(parts.as_slice(), [Component::Normal(only)] if *only == name)
}

struct BundleFacts {
    version: Option<String>,
    machine: Option<u16>,
}

fn elf_machine(head: &[u8]) -> Option<u16> {
    (head.len() >= 20 && head.starts_with(b"\x7fELF") && head[5] == 1)
        .then(|| u16::from_le_bytes([head[18], head[19]]))
}

fn bundle_target_of(machine: Option<u16>) -> Result<&'static str, String> {
    match machine {
        Some(code) => bundle_target_of_elf(code)
            .ok_or_else(|| format!("the bundle's nessa is built for ELF machine {code:#x}")),
        None => Err("the bundle's nessa is not a little-endian ELF program".into()),
    }
}

fn read_bundle(archive: &Path, into: Option<&Path>) -> Result<BundleFacts, String> {
    let file = std::fs::File::open(archive)
        .map_err(|error| format!("{} could not be read: {error}", archive.display()))?;
    let decoder = ruzstd::decoding::StreamingDecoder::new(std::io::BufReader::new(file))
        .map_err(|error| format!("{} is not a zstd archive: {error}", archive.display()))?;
    let mut tar = tar::Archive::new(decoder);
    let mut version = None;
    let mut machine = None;
    let mut program = false;
    for entry in tar
        .entries()
        .map_err(|error| format!("{} is not a tar archive: {error}", archive.display()))?
    {
        let mut entry = entry.map_err(|error| format!("unreadable bundle entry: {error}"))?;
        if entry.header().entry_type() != tar::EntryType::Regular {
            continue;
        }
        let path = entry
            .path()
            .map_err(|error| format!("unreadable bundle path: {error}"))?
            .into_owned();
        if at_root(&path, "version.txt") {
            let mut text = String::new();
            entry
                .by_ref()
                .take(256)
                .read_to_string(&mut text)
                .map_err(|_| "the bundle's version.txt is not text".to_owned())?;
            version = Some(text.trim().to_owned());
        } else if let (true, None) = (at_root(&path, "nessa"), into) {
            let mut head = Vec::with_capacity(20);
            entry
                .by_ref()
                .take(20)
                .read_to_end(&mut head)
                .map_err(|error| format!("unreadable bundle entry: {error}"))?;
            machine = elf_machine(&head);
            program = true;
        } else if let (true, Some(into)) = (at_root(&path, "nessa"), into) {
            use std::os::unix::fs::OpenOptionsExt;
            let target = into.join("nessa");
            let mut out = std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o700)
                .open(&target)
                .map_err(|error| format!("{} could not be written: {error}", target.display()))?;
            std::io::copy(&mut entry, &mut out)
                .and_then(|_| out.flush())
                .map_err(|error| format!("{} could not be written: {error}", target.display()))?;
            program = true;
        }
        if version.is_some() && program {
            break;
        }
    }
    if !program {
        return Err("the bundle has no nessa at its root".into());
    }
    Ok(BundleFacts { version, machine })
}

fn unpacked(archive: PathBuf, work: &Path) -> Result<LocalBundle, String> {
    private_directory(work)?;
    read_bundle(&archive, Some(work))?;
    Ok(LocalBundle {
        archive,
        program: work.join("nessa"),
    })
}

pub struct FileBundle {
    pub archive: PathBuf,
    pub work: PathBuf,
}

impl Bundles for FileBundle {
    fn target(&self, _: &Platform) -> Result<Target, String> {
        let facts = read_bundle(&self.archive, None)?;
        let version = facts
            .version
            .filter(|version| !version.is_empty())
            .ok_or_else(|| "the bundle has no version.txt at its root".to_owned())?;
        Ok(Target {
            bundle: bundle_target_of(facts.machine)?.to_owned(),
            version,
            sha256: sha256_file(&self.archive)?,
            glibc: None,
        })
    }

    fn fetch(&self, target: &Target) -> Result<LocalBundle, String> {
        if sha256_file(&self.archive)? != target.sha256 {
            return Err(format!("{} changed while this ran", self.archive.display()));
        }
        unpacked(self.archive.clone(), &self.work)
    }
}

#[derive(Clone)]
struct SignedManifest {
    version: Option<String>,
    minimum_version: Option<String>,
    manifest: Vec<u8>,
    signature: String,
}

impl SignedManifest {
    fn bundle(&self, key: &str, target: &str) -> Result<HostRelease, String> {
        match (&self.version, &self.minimum_version) {
            (None, Some(floor)) => checked_host_release_at_least(
                floor,
                key,
                &self.manifest,
                &self.signature,
                target,
            ),
            _ => checked_host_release(
                self.version.as_deref(),
                key,
                &self.manifest,
                &self.signature,
                target,
            ),
        }
    }
}

fn target_of(release: HostRelease, bundle: &str) -> Target {
    Target {
        bundle: bundle.to_owned(),
        version: release.version,
        sha256: release.sha256,
        glibc: Some(release.glibc).filter(|glibc| !glibc.is_empty()),
    }
}

pub struct ShippedBundles {
    pub directory: PathBuf,
    pub work: PathBuf,
    pub version: String,
    pub public_key: String,
}

impl ShippedBundles {
    pub fn beside(program: &Path, work: PathBuf) -> Option<Self> {
        let program = std::fs::canonicalize(program).ok()?;
        let directory = program.parent()?.parent()?.join("host-bundles");
        let (version, public_key) = release_identity();
        directory
            .join("host-manifest.json")
            .is_file()
            .then_some(Self {
                directory,
                work,
                version,
                public_key,
            })
    }

    fn signed(&self) -> Result<SignedManifest, String> {
        let read = |name: &str| {
            let path = self.directory.join(name);
            let file = std::fs::File::open(&path)
                .map_err(|error| format!("{} could not be read: {error}", path.display()))?;
            let mut bytes = Vec::new();
            file.take(MAX_ASSET_BYTES + 1)
                .read_to_end(&mut bytes)
                .map_err(|error| format!("{} could not be read: {error}", path.display()))?;
            if bytes.len() as u64 > MAX_ASSET_BYTES {
                return Err(format!("{} is too large", path.display()));
            }
            Ok(bytes)
        };
        let manifest = read("host-manifest.json")?;
        let signature = String::from_utf8(read("host-manifest.json.sig")?)
            .map_err(|_| "the shipped host manifest's signature is not text".to_owned())?;
        Ok(SignedManifest {
            version: Some(self.version.clone()),
            minimum_version: None,
            manifest,
            signature,
        })
    }

    fn release(&self, bundle: &str) -> Result<HostRelease, String> {
        self.signed()
            .and_then(|signed| signed.bundle(&self.public_key, bundle))
            .map_err(|why| format!("the bundles shipped with this app: {why}"))
    }
}

impl Bundles for ShippedBundles {
    fn target(&self, platform: &Platform) -> Result<Target, String> {
        let bundle = platform.bundle_target().map_err(|refusal| refusal.0)?;
        Ok(target_of(self.release(bundle)?, bundle))
    }

    fn fetch(&self, target: &Target) -> Result<LocalBundle, String> {
        let release = self.release(&target.bundle)?;
        if release.sha256 != target.sha256 {
            return Err("the shipped host manifest changed while this ran".into());
        }
        let file = Path::new(&release.file);
        if file.components().count() != 1
            || !matches!(file.components().next(), Some(Component::Normal(_)))
        {
            return Err(format!("the shipped host manifest names {}", release.file));
        }
        let archive = self.directory.join(file);
        let actual_size = std::fs::metadata(&archive)
            .map_err(|error| format!("{} could not be read: {error}", archive.display()))?
            .len();
        if actual_size != release.size {
            return Err(format!(
                "{} has size {actual_size}, expected {} from its signed manifest",
                archive.display(),
                release.size
            ));
        }
        if sha256_file(&archive)? != target.sha256 {
            return Err(format!(
                "{} does not match the sha256 its signed manifest names",
                archive.display()
            ));
        }
        unpacked(archive, &self.work)
    }
}

pub struct ReleaseBundle {
    pub version: Option<String>,
    pub cache: PathBuf,
    pub work: PathBuf,
    signed: std::sync::OnceLock<Result<SignedManifest, String>>,
}

impl ReleaseBundle {
    pub fn new(version: Option<String>, cache: PathBuf, work: PathBuf) -> Self {
        Self {
            version,
            cache,
            work,
            signed: std::sync::OnceLock::new(),
        }
    }

    fn client(timeout: Duration) -> Result<reqwest::blocking::Client, String> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        reqwest::blocking::Client::builder()
            .timeout(timeout)
            .user_agent("Nessa")
            .build()
            .map_err(|_| "no HTTP client could be made".to_owned())
    }

    fn asset(
        client: &reqwest::blocking::Client,
        version: Option<&str>,
        name: &str,
    ) -> Result<Option<Vec<u8>>, String> {
        let url = host_manifest_url(version, name);
        let unavailable = || format!("{url} could not be read");
        let response = client.get(&url).send().map_err(|_| unavailable())?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !response.status().is_success() {
            return Err(unavailable());
        }
        let mut body = Vec::new();
        response
            .take(MAX_ASSET_BYTES + 1)
            .read_to_end(&mut body)
            .map_err(|_| unavailable())?;
        if body.len() as u64 > MAX_ASSET_BYTES {
            return Err(unavailable());
        }
        Ok(Some(body))
    }

    fn published(
        client: &reqwest::blocking::Client,
        version: Option<&str>,
        minimum_version: Option<String>,
    ) -> Result<Option<SignedManifest>, String> {
        let Some(manifest) = Self::asset(client, version, "host-manifest.json")? else {
            return Ok(None);
        };
        let signature = Self::asset(client, version, "host-manifest.json.sig")?
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or_else(|| "the host manifest has no readable signature".to_owned())?;
        Ok(Some(SignedManifest {
            version: version.map(str::to_owned),
            minimum_version,
            manifest,
            signature,
        }))
    }

    fn signed(&self) -> Result<SignedManifest, String> {
        self.signed
            .get_or_init(|| {
                let client = Self::client(CALL_TIMEOUT)?;
                let (own, _) = release_identity();
                if let Some(version) = &self.version {
                    return Self::published(&client, Some(version), None)?
                        .ok_or_else(|| format!("release v{version} is not published"));
                }
                if let Some(signed) = Self::published(&client, Some(&own), None)? {
                    return Ok(signed);
                }
                Self::published(&client, None, Some(own.clone()))?
                    .ok_or_else(|| format!("neither v{own} nor any later release is published"))
            })
            .clone()
    }

    fn release(&self, bundle: &str) -> Result<HostRelease, String> {
        self.signed()?.bundle(&release_identity().1, bundle)
    }
}

impl Bundles for ReleaseBundle {
    fn target(&self, platform: &Platform) -> Result<Target, String> {
        let bundle = platform.bundle_target().map_err(|refusal| refusal.0)?;
        Ok(target_of(self.release(bundle)?, bundle))
    }

    fn fetch(&self, target: &Target) -> Result<LocalBundle, String> {
        let release = self.release(&target.bundle)?;
        if release.size > MAX_BUNDLE_BYTES {
            return Err(format!(
                "{} size {} exceeds maximum allowed bundle size",
                release.url, release.size
            ));
        }
        private_directory(&self.cache)?;
        let archive = self.cache.join(format!("{}.tar.zst", target.sha256));
        if archive.exists()
            && std::fs::metadata(&archive)
                .ok()
                .is_some_and(|meta| meta.len() == release.size)
            && sha256_file(&archive)? == target.sha256
        {
            return unpacked(archive, &self.work);
        }
        let client = Self::client(DOWNLOAD_TIMEOUT)?;
        let unavailable = |why: String| format!("{} could not be downloaded: {why}", release.url);
        let response = client
            .get(&release.url)
            .send()
            .map_err(|error| unavailable(error.to_string()))?;
        if !response.status().is_success() {
            return Err(unavailable(response.status().to_string()));
        }
        let mut part = tempfile::Builder::new()
            .prefix(".download-")
            .tempfile_in(&self.cache)
            .map_err(|error| unavailable(error.to_string()))?;
        let copied = std::io::copy(
            &mut response.take(release.size.saturating_add(1)),
            part.as_file_mut(),
        )
        .map_err(|error| unavailable(error.to_string()))?;
        part.as_file()
            .sync_all()
            .map_err(|error| unavailable(error.to_string()))?;
        if copied != release.size {
            return Err(format!(
                "{} size {copied} does not match expected size {} from its signed manifest",
                release.url, release.size
            ));
        }
        if sha256_file(part.path())? != target.sha256 {
            return Err(format!(
                "{} does not match the sha256 its signed manifest names",
                release.url
            ));
        }
        part.persist(&archive)
            .map_err(|error| unavailable(error.to_string()))?;
        unpacked(archive, &self.work)
    }
}

#[cfg(test)]
#[path = "../../../tests/host_client/bundles.rs"]
mod tests;
