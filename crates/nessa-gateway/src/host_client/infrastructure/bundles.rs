use crate::host_client::application::{Bundles, LocalBundle, Target};
use nessa_conversation::workspaces::infrastructure::{
    checked_host_release, host_manifest_url, release_identity, HostRelease,
};
use nessa_host_core::client::Platform;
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
        Some(0x3e) => Ok("linux-x86_64"),
        Some(0xb7) => Ok("linux-aarch64"),
        Some(other) => Err(format!(
            "the bundle's nessa is built for ELF machine {other:#x}"
        )),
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
    manifest: Vec<u8>,
    signature: String,
}

impl SignedManifest {
    fn bundle(&self, key: &str, target: &str) -> Result<HostRelease, String> {
        checked_host_release(
            self.version.as_deref(),
            key,
            &self.manifest,
            &self.signature,
            target,
        )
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
    ) -> Result<Option<SignedManifest>, String> {
        let Some(manifest) = Self::asset(client, version, "host-manifest.json")? else {
            return Ok(None);
        };
        let signature = Self::asset(client, version, "host-manifest.json.sig")?
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or_else(|| "the host manifest has no readable signature".to_owned())?;
        Ok(Some(SignedManifest {
            version: version.map(str::to_owned),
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
                    return Self::published(&client, Some(version))?
                        .ok_or_else(|| format!("release v{version} is not published"));
                }
                if let Some(signed) = Self::published(&client, Some(&own))? {
                    return Ok(signed);
                }
                Self::published(&client, None)?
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
        private_directory(&self.cache)?;
        let archive = self.cache.join(format!("{}.tar.zst", target.sha256));
        if archive.exists() && sha256_file(&archive)? == target.sha256 {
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
        std::io::copy(&mut response.take(MAX_BUNDLE_BYTES), part.as_file_mut())
            .and_then(|_| part.as_file().sync_all())
            .map_err(|error| unavailable(error.to_string()))?;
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
mod tests {
    use super::*;

    const ELF_X86: &[u8] = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0\x02\0\x3e\0";
    const ELF_ARM: &[u8] = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0\x02\0\xb7\0";

    fn linux(machine: &str) -> Platform {
        Platform {
            system: "Linux".into(),
            machine: machine.into(),
            libc: "glibc 2.35".into(),
        }
    }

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
                ("./nessa", ELF_ARM),
                ("./node", b"x"),
            ],
        );
        let file = FileBundle {
            archive: archive.clone(),
            work: dir.path().join("work"),
        };
        let target = file.target(&linux("x86_64")).unwrap();
        assert_eq!(target.bundle, "linux-aarch64");
        assert_eq!(target.version, "0.3.1");
        assert_eq!(target.sha256, sha256_file(&archive).unwrap());
        let local = file.fetch(&target).unwrap();
        assert_eq!(std::fs::read(&local.program).unwrap(), ELF_ARM);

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
        assert!(file.target(&linux("x86_64")).is_err());
        let target = Target {
            bundle: "linux-x86_64".into(),
            version: "1".into(),
            sha256: sha256_file(&dir.path().join("bundle.tar.zst")).unwrap(),
            glibc: None,
        };
        assert!(file.fetch(&target).unwrap_err().contains("no nessa"));
    }

    #[test]
    fn a_named_bundle_says_which_machine_its_nessa_is_built_for() {
        let dir = tempfile::tempdir().unwrap();
        for (program, expected) in [
            (ELF_X86, Ok("linux-x86_64")),
            (ELF_ARM, Ok("linux-aarch64")),
            (&b"#!/bin/sh\n"[..], Err("not a little-endian ELF")),
        ] {
            let archive = bundle(dir.path(), &[("./version.txt", b"1"), ("./nessa", program)]);
            let file = FileBundle {
                archive,
                work: dir.path().join("work"),
            };
            match (file.target(&linux("aarch64")), expected) {
                (Ok(target), Ok(bundle)) => assert_eq!(target.bundle, bundle),
                (Err(why), Err(part)) => assert!(why.contains(part), "{why}"),
                (got, want) => panic!("{:?} vs {want:?}", got.map(|t| t.bundle)),
            }
        }
    }

    fn shipped(work: &Path) -> (tempfile::TempDir, ShippedBundles) {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/host_client/shipped");
        let copy = tempfile::tempdir().unwrap();
        for entry in std::fs::read_dir(&fixtures).unwrap() {
            let entry = entry.unwrap();
            std::fs::copy(entry.path(), copy.path().join(entry.file_name())).unwrap();
        }
        let public_key = std::fs::read_to_string(fixtures.join("public-key.txt")).unwrap();
        let bundles = ShippedBundles {
            directory: copy.path().to_path_buf(),
            work: work.to_path_buf(),
            version: "0.9.0".into(),
            public_key,
        };
        (copy, bundles)
    }

    #[test]
    fn shipped_bundles_give_each_machine_its_own_signed_bundle() {
        let work = tempfile::tempdir().unwrap();
        let (_copy, bundles) = shipped(work.path());
        for (machine, bundle, code) in [
            ("x86_64", "linux-x86_64", 0x3e_u8),
            ("aarch64", "linux-aarch64", 0xb7),
        ] {
            let target = bundles.target(&linux(machine)).unwrap();
            assert_eq!(target.bundle, bundle);
            assert_eq!(target.version, "0.9.0");
            assert_eq!(target.glibc.as_deref(), Some("2.28"));
            let local = bundles.fetch(&target).unwrap();
            assert_eq!(std::fs::read(&local.program).unwrap()[18], code);
            assert_eq!(sha256_file(&local.archive).unwrap(), target.sha256);
        }
        assert!(bundles.target(&linux("riscv64")).is_err());
    }

    #[test]
    fn shipped_bundles_are_refused_unless_signed_for_this_build_and_unchanged() {
        let work = tempfile::tempdir().unwrap();
        let (_copy, mut bundles) = shipped(work.path());
        bundles.version = "0.9.1".into();
        assert!(bundles.target(&linux("x86_64")).is_err());

        let (_copy, mut bundles) = shipped(work.path());
        bundles.public_key = ELF_X86.iter().map(|_| 'A').collect();
        assert!(bundles.target(&linux("x86_64")).is_err());

        let (copy, bundles) = shipped(work.path());
        let target = bundles.target(&linux("x86_64")).unwrap();
        let archive = copy.path().join("nessa-host-0.9.0-linux-x86_64.tar.zst");
        let mut bytes = std::fs::read(&archive).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0xff;
        std::fs::write(&archive, bytes).unwrap();
        let refused = bundles.fetch(&target).unwrap_err();
        assert!(refused.contains("does not match"), "{refused}");

        let (copy, bundles) = shipped(work.path());
        let target = bundles.target(&linux("x86_64")).unwrap();
        let manifest = copy.path().join("host-manifest.json");
        let text = std::fs::read_to_string(&manifest).unwrap();
        std::fs::write(&manifest, text.replace("2.28", "2.17")).unwrap();
        assert!(bundles.fetch(&target).is_err());
    }

    #[test]
    fn shipped_bundles_are_found_only_beside_a_program_with_a_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = dir.path().join("Resources/runtime");
        std::fs::create_dir_all(&runtime).unwrap();
        std::fs::write(runtime.join("nessa"), b"x").unwrap();
        let work = dir.path().join("work");
        assert!(ShippedBundles::beside(&runtime.join("nessa"), work.clone()).is_none());
        let shipped = dir.path().join("Resources/host-bundles");
        std::fs::create_dir_all(&shipped).unwrap();
        std::fs::write(shipped.join("host-manifest.json"), b"{}").unwrap();
        let found = ShippedBundles::beside(&runtime.join("nessa"), work).unwrap();
        assert_eq!(found.directory, std::fs::canonicalize(&shipped).unwrap());
        let refused = found.target(&linux("x86_64")).unwrap_err();
        assert!(refused.contains("shipped with this app"), "{refused}");
    }
}
