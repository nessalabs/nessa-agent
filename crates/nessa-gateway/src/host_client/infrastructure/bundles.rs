//! [`Bundles`]: a bundle file the person named (`--bundle`), or a release's
//! bundle downloaded from the signed host manifest, cached by its sha256.
use crate::host_client::application::{Bundles, LocalBundle, Target};
use nessa_conversation::workspaces::infrastructure::{
    checked_host_release, host_manifest_url, release_identity, HostRelease,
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

/// Read the files at the bundle's root named in `wanted`, writing `nessa`
/// (when wanted) into `into` and returning `version.txt`'s text.
fn read_bundle(archive: &Path, into: Option<&Path>) -> Result<Option<String>, String> {
    let file = std::fs::File::open(archive)
        .map_err(|error| format!("{} could not be read: {error}", archive.display()))?;
    let decoder = ruzstd::decoding::StreamingDecoder::new(std::io::BufReader::new(file))
        .map_err(|error| format!("{} is not a zstd archive: {error}", archive.display()))?;
    let mut tar = tar::Archive::new(decoder);
    let mut version = None;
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
        if version.is_some() && (program || into.is_none()) {
            break;
        }
    }
    if into.is_some() && !program {
        return Err("the bundle has no nessa at its root".into());
    }
    Ok(version)
}

fn unpacked(archive: PathBuf, work: &Path) -> Result<LocalBundle, String> {
    private_directory(work)?;
    read_bundle(&archive, Some(work))?;
    Ok(LocalBundle {
        archive,
        program: work.join("nessa"),
    })
}

/// A bundle file on this laptop, as `--bundle` names it.
pub struct FileBundle {
    pub archive: PathBuf,
    /// A private directory this run may write the bundle's `nessa` into.
    pub work: PathBuf,
}

impl Bundles for FileBundle {
    fn target(&self) -> Result<Target, String> {
        let version = read_bundle(&self.archive, None)?
            .filter(|version| !version.is_empty())
            .ok_or_else(|| "the bundle has no version.txt at its root".to_owned())?;
        Ok(Target {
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

/// A published release's bundle: `version`'s, or this build's own (the
/// latest published one when this build was never published).
pub struct ReleaseBundle {
    pub version: Option<String>,
    /// Where downloaded bundles are kept, by sha256.
    pub cache: PathBuf,
    pub work: PathBuf,
    release: std::sync::OnceLock<Result<HostRelease, String>>,
}

impl ReleaseBundle {
    pub fn new(version: Option<String>, cache: PathBuf, work: PathBuf) -> Self {
        Self {
            version,
            cache,
            work,
            release: std::sync::OnceLock::new(),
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

    fn signed(
        client: &reqwest::blocking::Client,
        version: Option<&str>,
        key: &str,
    ) -> Result<Option<HostRelease>, String> {
        let Some(manifest) = Self::asset(client, version, "host-manifest.json")? else {
            return Ok(None);
        };
        let signature = Self::asset(client, version, "host-manifest.json.sig")?
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or_else(|| "the host manifest has no readable signature".to_owned())?;
        checked_host_release(version, key, &manifest, &signature).map(Some)
    }

    fn release(&self) -> Result<HostRelease, String> {
        self.release
            .get_or_init(|| {
                let client = Self::client(CALL_TIMEOUT)?;
                let (own, key) = release_identity();
                if let Some(version) = &self.version {
                    return Self::signed(&client, Some(version), &key)?
                        .ok_or_else(|| format!("release v{version} is not published"));
                }
                if let Some(release) = Self::signed(&client, Some(&own), &key)? {
                    return Ok(release);
                }
                Self::signed(&client, None, &key)?
                    .ok_or_else(|| format!("neither v{own} nor any later release is published"))
            })
            .clone()
    }
}

impl Bundles for ReleaseBundle {
    fn target(&self) -> Result<Target, String> {
        let release = self.release()?;
        Ok(Target {
            version: release.version,
            sha256: release.sha256,
            glibc: Some(release.glibc).filter(|glibc| !glibc.is_empty()),
        })
    }

    fn fetch(&self, target: &Target) -> Result<LocalBundle, String> {
        let release = self.release()?;
        private_directory(&self.cache)?;
        let archive = self.cache.join(format!("{}.tar.zst", target.sha256));
        if archive.exists() && sha256_file(&archive)? == target.sha256 {
            return unpacked(archive, &self.work);
        }
        let part = self.cache.join(format!("{}.part", target.sha256));
        let client = Self::client(DOWNLOAD_TIMEOUT)?;
        let unavailable = |why: String| format!("{} could not be downloaded: {why}", release.url);
        let response = client
            .get(&release.url)
            .send()
            .map_err(|error| unavailable(error.to_string()))?;
        if !response.status().is_success() {
            return Err(unavailable(response.status().to_string()));
        }
        {
            use std::os::unix::fs::OpenOptionsExt;
            let mut out = std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&part)
                .map_err(|error| unavailable(error.to_string()))?;
            std::io::copy(&mut response.take(MAX_BUNDLE_BYTES), &mut out)
                .and_then(|_| out.sync_all())
                .map_err(|error| unavailable(error.to_string()))?;
        }
        if sha256_file(&part)? != target.sha256 {
            let _ = std::fs::remove_file(&part);
            return Err(format!(
                "{} does not match the sha256 its signed manifest names",
                release.url
            ));
        }
        std::fs::rename(&part, &archive).map_err(|error| unavailable(error.to_string()))?;
        unpacked(archive, &self.work)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle(dir: &Path, files: &[(&str, &[u8])]) -> PathBuf {
        let mut builder = tar::Builder::new(Vec::new());
        for (name, body) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(body.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder.append_data(&mut header, name, *body).unwrap();
        }
        let tar = builder.into_inner().unwrap();
        let archive = dir.join("bundle.tar.zst");
        let compressed = ruzstd::encoding::compress_to_vec(
            tar.as_slice(),
            ruzstd::encoding::CompressionLevel::Fastest,
        );
        std::fs::write(&archive, compressed).unwrap();
        archive
    }

    #[test]
    fn a_named_bundle_is_read_for_its_version_and_its_own_nessa() {
        let dir = tempfile::tempdir().unwrap();
        let archive = bundle(
            dir.path(),
            &[
                ("./version.txt", b"0.3.1\n"),
                ("./nessa", b"#!/bin/sh\n"),
                ("./node", b"x"),
            ],
        );
        let file = FileBundle {
            archive: archive.clone(),
            work: dir.path().join("work"),
        };
        let target = file.target().unwrap();
        assert_eq!(target.version, "0.3.1");
        assert_eq!(target.sha256, sha256_file(&archive).unwrap());
        let local = file.fetch(&target).unwrap();
        assert_eq!(std::fs::read(&local.program).unwrap(), b"#!/bin/sh\n");

        let changed = Target {
            sha256: "0".repeat(64),
            ..target
        };
        assert!(file.fetch(&changed).unwrap_err().contains("changed"));
    }

    #[test]
    fn a_bundle_without_version_or_nessa_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let archive = bundle(
            dir.path(),
            &[("./sub/version.txt", b"1"), ("./sub/nessa", b"x")],
        );
        let file = FileBundle {
            archive,
            work: dir.path().join("work"),
        };
        assert!(file.target().is_err());
        let target = Target {
            version: "1".into(),
            sha256: file
                .target()
                .map(|t| t.sha256)
                .unwrap_or_else(|_| sha256_file(&dir.path().join("bundle.tar.zst")).unwrap()),
            glibc: None,
        };
        assert!(file.fetch(&target).unwrap_err().contains("no nessa"));
    }
}
