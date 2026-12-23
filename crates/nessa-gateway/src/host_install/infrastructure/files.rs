#![allow(clippy::disallowed_types)]
use super::unpack;
use crate::env::{MissingNamespace, NamespaceLock, NamespaceLockError};
use crate::host_install::application::{
    Held, HostAudit, HostDisk, HostFailure, LockRefusal, StageFailure,
};
use fs2::FileExt;
use nessa_host_core::install::{Data, HostState, VersionName};
use serde_json::Value;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

const MARKER: &str = "host-version";
const BEFORE: &str = "data.before";
const FAILED: &str = "data.failed-";

#[derive(Debug, Clone)]
pub struct HostPaths {
    pub root: PathBuf,
    pub data: PathBuf,
    pub machine_id: PathBuf,
    pub desktop_units: PathBuf,
}

impl HostPaths {
    pub fn for_home(home: &Path) -> Self {
        Self {
            root: crate::env::host_install_root(home),
            data: crate::env::host_data_root(home),
            machine_id: PathBuf::from("/etc/machine-id"),
            desktop_units: home.join(".config/systemd/user"),
        }
    }

    fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }

    fn current(&self) -> PathBuf {
        self.root.join("current")
    }

    fn state(&self) -> PathBuf {
        self.root.join("state.json")
    }

    fn receipts(&self) -> PathBuf {
        self.root.join("receipts")
    }

    fn sibling(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }
}

pub struct FileHostDisk {
    paths: HostPaths,
}

struct HeldFile(File);
impl Drop for HeldFile {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}
impl Held for HeldFile {}
struct HeldNamespace(#[allow(dead_code)] NamespaceLock);
impl Held for HeldNamespace {}

fn private_dir(path: &Path) -> std::io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
}

fn sync_dir(path: &Path) -> std::io::Result<()> {
    nessa_local_storage::sync_directory(path)
}

fn publish_tree(temporary: &Path, destination: &Path) -> std::io::Result<()> {
    let parent = destination
        .parent()
        .ok_or_else(|| std::io::Error::other("no parent"))?;
    nessa_local_storage::sync_tree(temporary)?;
    fs::rename(temporary, destination)?;
    sync_dir(parent)
}

fn remove_synced(path: &Path) -> std::io::Result<()> {
    remove_tree(path)?;
    match path.parent() {
        Some(parent) if parent.is_dir() => sync_dir(parent),
        _ => Ok(()),
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| std::io::Error::other("no parent"))?;
    private_dir(directory)?;
    let temporary = directory.join(format!(".tmp-{}", uuid::Uuid::new_v4()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temporary, path)?;
        sync_dir(directory)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn write_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| std::io::Error::other("no parent"))?;
    private_dir(directory)?;
    let temporary = directory.join(format!(".tmp-{}", uuid::Uuid::new_v4()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        nessa_local_storage::publish_new(&temporary, path)?;
        sync_dir(directory)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

const STALE_UPLOAD: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

fn remove_stale_uploads(uploads: &Path) -> std::io::Result<()> {
    let now = nessa_timer::clock::wall_now();
    for entry in fs::read_dir(uploads)? {
        let entry = entry?;
        let modified = entry.metadata()?.modified()?;
        if now
            .duration_since(modified)
            .is_ok_and(|age| age >= STALE_UPLOAD)
        {
            remove_tree(&entry.path())?;
        }
    }
    Ok(())
}

fn stamped(record: &Value) -> Result<Vec<u8>, HostFailure> {
    let mut stamped = record.clone();
    if let Some(fields) = stamped.as_object_mut() {
        let at = nessa_timer::clock::wall_now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as u64);
        fields.insert("at".into(), Value::from(at));
    }
    Ok(serde_json::to_vec(&stamped)?)
}

fn read_marker(directory: &Path) -> std::io::Result<Data> {
    if !directory.is_dir() {
        return Ok(Data::Absent);
    }
    match fs::read_to_string(directory.join(MARKER)) {
        Ok(text) => Ok(VersionName::parse(text.trim()).map_or(Data::Unmarked, Data::At)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Data::Unmarked),
        Err(error) => Err(error),
    }
}

fn tree_bytes(path: &Path) -> std::io::Result<u64> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_dir() {
        return Ok(metadata.len());
    }
    let mut total = 0;
    for entry in fs::read_dir(path)? {
        total += tree_bytes(&entry?.path())?;
    }
    Ok(total)
}

fn remove_tree(path: &Path) -> std::io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

impl FileHostDisk {
    pub fn new(paths: HostPaths) -> Self {
        Self { paths }
    }

    fn receipt(&self, nonce: &str) -> PathBuf {
        self.paths.receipts().join(format!("{nonce}.json"))
    }

    fn free_name(&self, prefix: &str, name: &str) -> PathBuf {
        let first = self.paths.sibling(&format!("{prefix}{name}"));
        if !first.exists() {
            return first;
        }
        self.paths
            .sibling(&format!("{prefix}{name}.{}", uuid::Uuid::new_v4().simple()))
    }
}

impl HostDisk for FileHostDisk {
    fn state(&self) -> Result<Option<HostState>, HostFailure> {
        match fs::read(self.paths.state()) {
            Ok(bytes) => Ok(Some(
                serde_json::from_slice::<StateFile>(&bytes)?.into_state()?,
            )),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn write_state(&self, state: &HostState) -> Result<(), HostFailure> {
        Ok(write_atomic(
            &self.paths.state(),
            &serde_json::to_vec_pretty(&StateFile::of(state))?,
        )?)
    }

    fn link(&self) -> Result<Option<VersionName>, HostFailure> {
        match fs::read_link(self.paths.current()) {
            Ok(target) => {
                let name = target
                    .file_name()
                    .and_then(|name| name.to_str())
                    .ok_or_else(|| HostFailure("current names no version".into()))?;
                Ok(Some(VersionName::parse(name)?))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn set_link(&self, target: Option<&VersionName>) -> Result<(), HostFailure> {
        let current = self.paths.current();
        match target {
            Some(version) => {
                let temporary = self
                    .paths
                    .sibling(&format!(".current-{}", uuid::Uuid::new_v4().simple()));
                std::os::unix::fs::symlink(
                    Path::new("versions").join(version.as_str()),
                    &temporary,
                )?;
                if let Err(error) = fs::rename(&temporary, &current) {
                    let _ = fs::remove_file(&temporary);
                    return Err(error.into());
                }
            }
            None => match fs::remove_file(&current) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            },
        }
        Ok(sync_dir(&self.paths.root)?)
    }

    fn is_staged(&self, version: &VersionName) -> Result<bool, HostFailure> {
        Ok(self.paths.versions().join(version.as_str()).is_dir())
    }

    fn stage(
        &self,
        archive: &Path,
        sha256: &str,
        version: &VersionName,
    ) -> Result<(), StageFailure> {
        let digest =
            unpack::sha256_file(archive).map_err(|error| StageFailure::Io(error.into()))?;
        if digest != sha256 {
            return Err(StageFailure::DigestMismatch);
        }
        let versions = self.paths.versions();
        private_dir(&versions).map_err(|error| StageFailure::Io(error.into()))?;
        let temporary = self
            .paths
            .sibling(&format!(".stage-{}", uuid::Uuid::new_v4().simple()));
        private_dir(&temporary).map_err(|error| StageFailure::Io(error.into()))?;
        let unpacked = unpack::unpack(archive, &temporary).and_then(|()| {
            publish_tree(&temporary, &versions.join(version.as_str()))
                .map_err(|error| StageFailure::Io(error.into()))
        });
        if unpacked.is_err() {
            let _ = fs::remove_dir_all(&temporary);
        } else {
            let _ = fs::remove_file(archive);
        }
        unpacked
    }

    fn versions(&self) -> Result<Vec<VersionName>, HostFailure> {
        let mut found = Vec::new();
        match fs::read_dir(self.paths.versions()) {
            Ok(entries) => {
                for entry in entries {
                    if let Some(name) = entry?.file_name().to_str() {
                        if let Ok(version) = VersionName::parse(name) {
                            found.push(version);
                        }
                    }
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        found.sort();
        Ok(found)
    }

    fn remove_version(&self, version: &VersionName) -> Result<(), HostFailure> {
        Ok(remove_synced(
            &self.paths.versions().join(version.as_str()),
        )?)
    }

    fn remove_leftovers(&self) -> Result<(), HostFailure> {
        for entry in fs::read_dir(&self.paths.root)? {
            let entry = entry?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with(".stage-")
                || name.starts_with(".copy-")
                || name.starts_with(".current-")
            {
                remove_tree(&entry.path())?;
            } else if name == "uploads" {
                remove_stale_uploads(&entry.path())?;
            }
        }
        Ok(sync_dir(&self.paths.root)?)
    }

    fn live(&self) -> Result<Data, HostFailure> {
        Ok(read_marker(&self.paths.data)?)
    }

    fn copy(&self) -> Result<Data, HostFailure> {
        let copy = self.paths.sibling(BEFORE);
        if !copy.exists() {
            return Ok(Data::Absent);
        }
        Ok(read_marker(&copy)?)
    }

    fn create_live(&self) -> Result<(), HostFailure> {
        private_dir(&self.paths.data)?;
        Ok(sync_dir(&self.paths.root)?)
    }

    fn mark_live(&self, version: &VersionName) -> Result<(), HostFailure> {
        Ok(write_atomic(
            &self.paths.data.join(MARKER),
            format!("{version}\n").as_bytes(),
        )?)
    }

    fn room_for_copy(&self) -> Result<bool, HostFailure> {
        let needed = tree_bytes(&self.paths.data)?;
        let available = fs2::available_space(&self.paths.root)?;
        Ok(available > needed.saturating_add(needed / 10).saturating_add(64 << 20))
    }

    fn copy_live(&self) -> Result<(), HostFailure> {
        let target = self.paths.sibling(BEFORE);
        let temporary = self
            .paths
            .sibling(&format!(".copy-{}", uuid::Uuid::new_v4().simple()));
        let status = std::process::Command::new("cp")
            .arg("-a")
            .arg("--reflink=auto")
            .arg("--")
            .arg(&self.paths.data)
            .arg(&temporary)
            .status()?;
        if !status.success() {
            let _ = remove_tree(&temporary);
            return Err(HostFailure(format!("cp exited with {status}")));
        }
        remove_synced(&target)?;
        Ok(publish_tree(&temporary, &target)?)
    }

    fn set_live_aside(&self, failed: &str) -> Result<(), HostFailure> {
        let aside = self.free_name(FAILED, failed);
        fs::rename(&self.paths.data, aside)?;
        Ok(sync_dir(&self.paths.root)?)
    }

    fn copy_in(&self) -> Result<(), HostFailure> {
        let before = self.paths.sibling(BEFORE);
        crate::env::write_fresh_incarnation(&before)?;
        fs::rename(before, &self.paths.data)?;
        Ok(sync_dir(&self.paths.root)?)
    }

    fn remove_install(&self) -> Result<(), HostFailure> {
        remove_synced(&self.paths.current())?;
        remove_synced(&self.paths.versions())?;
        remove_synced(&self.paths.state())?;
        self.remove_leftovers()?;
        remove_tree(&self.paths.root.join("uploads"))?;
        for entry in fs::read_dir(&self.paths.root)? {
            let entry = entry?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name == BEFORE || name.starts_with(FAILED) || name == "vault-passphrase" {
                remove_tree(&entry.path())?;
            }
        }
        Ok(remove_synced(&self.paths.data)?)
    }

    fn lock_host(&self) -> Result<Box<dyn Held>, LockRefusal> {
        private_dir(&self.paths.root).map_err(|_| LockRefusal::Failed)?;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(self.paths.root.join("host.lock"))
            .map_err(|_| LockRefusal::Failed)?;
        match file.try_lock_exclusive() {
            Ok(()) => Ok(Box::new(HeldFile(file))),
            Err(error) if error.raw_os_error() == fs2::lock_contended_error().raw_os_error() => {
                Err(LockRefusal::Held)
            }
            Err(_) => Err(LockRefusal::Failed),
        }
    }

    fn host_locked(&self) -> Result<bool, HostFailure> {
        use std::os::unix::fs::MetadataExt;
        let metadata = match fs::metadata(self.paths.root.join("host.lock")) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error.into()),
        };
        Ok(held_in_proc_locks(
            &fs::read_to_string("/proc/locks")?,
            metadata.dev(),
            metadata.ino(),
        ))
    }

    fn lock_namespace(&self, create: bool) -> Result<Box<dyn Held>, LockRefusal> {
        let missing = if create {
            MissingNamespace::Create
        } else {
            MissingNamespace::Refuse
        };
        match NamespaceLock::acquire(&self.paths.data, missing) {
            Ok(lock) => Ok(Box::new(HeldNamespace(lock))),
            Err(NamespaceLockError::InUse(_)) => Err(LockRefusal::Held),
            Err(NamespaceLockError::Missing(_)) => Err(LockRefusal::Missing),
            Err(NamespaceLockError::Io(..)) => Err(LockRefusal::Failed),
        }
    }

    fn machine_id(&self) -> Result<String, HostFailure> {
        let text = fs::read_to_string(&self.paths.machine_id)?;
        let id = text.trim();
        if id.is_empty() {
            return Err(HostFailure("machine id is empty".into()));
        }
        Ok(id.to_owned())
    }

    fn desktop_unit_present(&self) -> Result<bool, HostFailure> {
        match fs::read_dir(&self.paths.desktop_units) {
            Ok(entries) => {
                for entry in entries {
                    let name = entry?.file_name();
                    let name = name.to_string_lossy();
                    if name.starts_with("nessa-gateway-") && name.ends_with(".service") {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error.into()),
        }
    }
}

impl HostAudit for FileHostDisk {
    fn open(&self, nonce: &str, record: &Value) -> Result<(), HostFailure> {
        match write_new(&self.receipt(nonce), &stamped(record)?) {
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Err(HostFailure(
                format!("nonce {nonce} was already used; its receipt is kept as it was"),
            )),
            written => Ok(written?),
        }
    }

    fn close(&self, nonce: &str, record: &Value) -> Result<(), HostFailure> {
        Ok(write_atomic(&self.receipt(nonce), &stamped(record)?)?)
    }

    fn latest(&self) -> Result<Option<Value>, HostFailure> {
        let entries = match fs::read_dir(self.paths.receipts()) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
        for entry in entries {
            let entry = entry?;
            if entry
                .path()
                .extension()
                .is_none_or(|extension| extension != "json")
            {
                continue;
            }
            let modified = entry.metadata()?.modified()?;
            if newest.as_ref().is_none_or(|(at, _)| modified > *at) {
                newest = Some((modified, entry.path()));
            }
        }
        match newest {
            Some((_, path)) => Ok(Some(serde_json::from_slice(&fs::read(path)?)?)),
            None => Ok(None),
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StateFile {
    machine: String,
    current: Option<String>,
    previous: Option<String>,
    pending: Option<String>,
}

impl StateFile {
    fn of(state: &HostState) -> Self {
        let name = |version: &Option<VersionName>| version.as_ref().map(|v| v.as_str().to_owned());
        Self {
            machine: state.machine.clone(),
            current: name(&state.current),
            previous: name(&state.previous),
            pending: name(&state.pending),
        }
    }

    fn into_state(self) -> Result<HostState, HostFailure> {
        let parse = |name: Option<String>| name.as_deref().map(VersionName::parse).transpose();
        Ok(HostState {
            machine: self.machine,
            current: parse(self.current)?,
            previous: parse(self.previous)?,
            pending: parse(self.pending)?,
        })
    }
}

fn held_in_proc_locks(locks: &str, device: u64, inode: u64) -> bool {
    let major = ((device >> 8) & 0xfff) | ((device >> 32) & !0xfff);
    let minor = (device & 0xff) | ((device >> 12) & !0xff);
    locks.lines().any(|line| {
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.get(1) == Some(&"->") || words.get(1) != Some(&"FLOCK") {
            return false;
        }
        let Some(file) = words.get(5) else {
            return false;
        };
        let mut parts = file.split(':');
        let (Some(maj), Some(min), Some(ino)) = (parts.next(), parts.next(), parts.next()) else {
            return false;
        };
        u64::from_str_radix(maj, 16) == Ok(major)
            && u64::from_str_radix(min, 16) == Ok(minor)
            && ino.parse::<u64>() == Ok(inode)
    })
}

#[cfg(test)]
mod proc_locks_tests {
    use super::{held_in_proc_locks, FileHostDisk, HeldFile, HostDisk, HostPaths};
    use fs2::FileExt;
    use std::fs::{self, File, OpenOptions};
    use std::os::unix::fs::MetadataExt;

    #[test]
    fn a_flock_on_the_file_is_held_and_others_are_not() {
        let device = (8u64 << 8) | 2;
        let locks = "1: POSIX  ADVISORY  WRITE 9 08:02:77 0 EOF\n\
                     2: FLOCK  ADVISORY  WRITE 10 08:02:1311 0 EOF\n\
                     2: -> FLOCK  ADVISORY  WRITE 11 08:02:99 0 EOF\n";
        assert!(held_in_proc_locks(locks, device, 1311));
        assert!(!held_in_proc_locks(locks, device, 77));
        assert!(!held_in_proc_locks(locks, device, 99));
        assert!(!held_in_proc_locks(locks, (8u64 << 8) | 3, 1311));
    }

    #[test]
    fn a_lock_this_process_takes_shows_in_proc_locks() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("host.lock");
        let file = File::create(&path).unwrap();
        let metadata = fs::metadata(&path).unwrap();
        let read = || fs::read_to_string("/proc/locks").unwrap();
        assert!(!held_in_proc_locks(&read(), metadata.dev(), metadata.ino()));
        file.lock_exclusive().unwrap();
        assert!(held_in_proc_locks(&read(), metadata.dev(), metadata.ino()));
        file.unlock().unwrap();
        assert!(!held_in_proc_locks(&read(), metadata.dev(), metadata.ino()));
    }

    #[test]
    fn held_file_unlocks_on_drop_even_with_a_cloned_descriptor() {
        let dir = tempfile::tempdir().unwrap();
        let disk = FileHostDisk::new(HostPaths::for_home(dir.path()));
        let path = disk.paths.root.join("host.lock");
        fs::create_dir_all(&disk.paths.root).unwrap();
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .unwrap();
        file.try_lock_exclusive().unwrap();
        let inherited = file.try_clone().unwrap();
        let held = HeldFile(file);
        assert!(disk.lock_host().is_err());
        drop(held);
        assert!(disk.lock_host().is_ok());
        drop(inherited);
    }
}
