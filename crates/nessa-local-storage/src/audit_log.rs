use crate::{
    create_directory, is_private_temporary_name, retained_directory::validate_name, sync_directory,
    sync_directory_beneath, PrivateTempFile,
};
use serde::Serialize;
use std::{
    ffi::{OsStr, OsString},
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuditWriteMode {
    PublishNew,
    Replace,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PublishOutcome {
    Published,
    AlreadyExists,
}

#[derive(Clone, Debug)]
pub struct PrivateAuditDir {
    directory: PathBuf,
    create_on_write: bool,
}

impl PrivateAuditDir {
    pub fn new(directory: PathBuf) -> Self {
        Self {
            directory,
            create_on_write: true,
        }
    }

    pub fn open(directory: PathBuf) -> io::Result<Self> {
        create_directory(&directory)?;
        Ok(Self {
            directory,
            create_on_write: false,
        })
    }

    pub fn record_path(&self, record_id: &str) -> io::Result<PathBuf> {
        Ok(self.directory.join(record_file_name(record_id)?))
    }

    pub fn publish_json<T: Serialize>(&self, record_id: &str, value: &T) -> io::Result<PathBuf> {
        self.write_json(record_id, value, AuditWriteMode::PublishNew)
    }

    pub fn replace_json<T: Serialize>(&self, record_id: &str, value: &T) -> io::Result<PathBuf> {
        self.write_json(record_id, value, AuditWriteMode::Replace)
    }

    pub fn publish_json_unsynced<T: Serialize>(
        &self,
        record_id: &str,
        value: &T,
    ) -> io::Result<PublishOutcome> {
        if self.create_on_write {
            create_directory(&self.directory)?;
        }
        let destination = self.record_path(record_id)?;
        publish_json_line_unsynced(&self.directory, &destination, value)
    }

    pub fn sync(&self) -> io::Result<()> {
        sync_directory(&self.directory)
    }

    fn write_json<T: Serialize>(
        &self,
        record_id: &str,
        value: &T,
        mode: AuditWriteMode,
    ) -> io::Result<PathBuf> {
        if self.create_on_write {
            create_directory(&self.directory)?;
        }
        write_json_record(&self.directory, record_id, value, mode)
    }
}

pub fn write_private_bytes(
    directory: &Path,
    destination: &Path,
    bytes: &[u8],
    mode: AuditWriteMode,
) -> io::Result<()> {
    validate_destination(directory, destination)?;
    let file = stage_bytes(directory, bytes)?;
    commit_temp(file, destination, mode)?;
    sync_directory(directory)
}

pub fn publish_private_bytes_unsynced(
    directory: &Path,
    destination: &Path,
    bytes: &[u8],
) -> io::Result<PublishOutcome> {
    validate_destination(directory, destination)?;
    let file = stage_bytes(directory, bytes)?;
    publish_outcome(file, destination)
}

pub fn publish_json_line_unsynced<T: Serialize>(
    directory: &Path,
    destination: &Path,
    value: &T,
) -> io::Result<PublishOutcome> {
    validate_destination(directory, destination)?;
    let file = stage_json_line(directory, value)?;
    publish_outcome(file, destination)
}

pub fn write_json_record<T: Serialize>(
    directory: &Path,
    record_id: &str,
    value: &T,
    mode: AuditWriteMode,
) -> io::Result<PathBuf> {
    let destination = directory.join(record_file_name(record_id)?);
    let file = stage_json_line(directory, value)?;
    commit_temp(file, &destination, mode)?;
    sync_directory(directory)?;
    Ok(destination)
}

pub fn write_json_record_beneath<T: Serialize>(
    root: &Path,
    directory: &Path,
    record_id: &str,
    value: &T,
) -> io::Result<PathBuf> {
    let relative = directory.join(record_file_name(record_id)?);
    let mut file = PrivateTempFile::new_beneath(root, directory)?;
    serde_json::to_writer(file.as_file_mut(), value)?;
    file.as_file_mut().write_all(b"\n")?;
    file.as_file().sync_all()?;
    file.publish_new_beneath(&relative)?;
    sync_directory_beneath(root, directory)?;
    Ok(root.join(relative))
}

fn stage_bytes(directory: &Path, bytes: &[u8]) -> io::Result<PrivateTempFile> {
    let mut file = PrivateTempFile::new_in(directory)?;
    file.as_file_mut().write_all(bytes)?;
    file.as_file().sync_all()?;
    Ok(file)
}

fn stage_json_line<T: Serialize>(directory: &Path, value: &T) -> io::Result<PrivateTempFile> {
    let mut file = PrivateTempFile::new_in(directory)?;
    serde_json::to_writer(file.as_file_mut(), value)?;
    file.as_file_mut().write_all(b"\n")?;
    file.as_file().sync_all()?;
    Ok(file)
}

fn commit_temp(file: PrivateTempFile, destination: &Path, mode: AuditWriteMode) -> io::Result<()> {
    match mode {
        AuditWriteMode::PublishNew => file.publish(destination),
        AuditWriteMode::Replace => file.persist(destination),
    }
}

fn publish_outcome(file: PrivateTempFile, destination: &Path) -> io::Result<PublishOutcome> {
    match file.publish(destination) {
        Ok(()) => Ok(PublishOutcome::Published),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(PublishOutcome::AlreadyExists),
        Err(error) => Err(error),
    }
}

fn validate_destination(directory: &Path, destination: &Path) -> io::Result<()> {
    if destination.parent() != Some(directory) {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "audit destination must be a direct child of the audit directory",
        ));
    }
    let Some(file_name) = destination.file_name() else {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "audit destination must name a file",
        ));
    };
    if is_private_temporary_name(file_name) {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "audit destination must not use a private temporary reservation name",
        ));
    }
    validate_name(file_name)
        .map_err(|_| io::Error::new(ErrorKind::InvalidInput, "invalid audit file name"))
}

fn record_file_name(record_id: &str) -> io::Result<OsString> {
    if record_id.is_empty()
        || record_id == "."
        || record_id == ".."
        || record_id.contains('/')
        || record_id.contains('\\')
        || record_id.contains('\0')
    {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "invalid audit record identifier",
        ));
    }
    let name = format!("{record_id}.json");
    validate_name(OsStr::new(&name))
        .map_err(|_| io::Error::new(ErrorKind::InvalidInput, "invalid audit record identifier"))?;
    Ok(OsString::from(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn lazy_dir_creates_private_directory_and_publishes_json_line() {
        let root = tempdir().unwrap();
        let target = root.path().join("audit");
        let log = PrivateAuditDir::new(target.clone());
        assert!(!target.exists());

        let path = log
            .publish_json("op-1-requested", &json!({"id": "op-1", "ok": true}))
            .unwrap();
        assert_eq!(path, target.join("op-1-requested.json"));
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.ends_with('\n'));
        let parsed: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed, json!({"id": "op-1", "ok": true}));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let dir_mode = fs::metadata(&target).unwrap().permissions().mode() & 0o777;
            let file_mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(dir_mode, 0o700);
            assert_eq!(file_mode, 0o600);
        }
    }

    #[test]
    fn open_creates_directory_eagerly_and_fails_when_removed() {
        let root = tempdir().unwrap();
        let target = root.path().join("audit");
        let log = PrivateAuditDir::open(target.clone()).unwrap();
        assert!(target.is_dir());

        fs::remove_dir(&target).unwrap();
        let error = log.publish_json("first", &json!({"a": 1})).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::NotFound);
    }

    #[test]
    fn publish_new_refuses_overwrite_and_replace_updates_atomically() {
        let root = tempdir().unwrap();
        let log = PrivateAuditDir::open(root.path().join("audit")).unwrap();

        let path = log.publish_json("same", &json!({"version": 1})).unwrap();
        let error = log
            .publish_json("same", &json!({"version": 2}))
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::AlreadyExists);
        let unchanged: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(unchanged, json!({"version": 1}));

        log.replace_json("same", &json!({"version": 2})).unwrap();
        let updated: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(updated, json!({"version": 2}));
    }

    #[test]
    fn publish_unsynced_distinguishes_collision_from_directory_errors() {
        let root = tempdir().unwrap();
        let log = PrivateAuditDir::new(root.path().join("audit"));

        assert_eq!(
            log.publish_json_unsynced("dup", &json!({"v": 1})).unwrap(),
            PublishOutcome::Published
        );
        log.sync().unwrap();
        assert_eq!(
            log.publish_json_unsynced("dup", &json!({"v": 2})).unwrap(),
            PublishOutcome::AlreadyExists
        );

        let occupied = root.path().join("occupied");
        fs::write(&occupied, b"file").unwrap();
        let blocked = PrivateAuditDir::new(occupied);
        assert!(blocked.publish_json_unsynced("rec", &json!({})).is_err());
    }

    #[test]
    fn write_json_record_beneath_publishes_and_rejects_duplicate() {
        let root = tempdir().unwrap();
        let base = root.path().join("root");
        create_directory(&base).unwrap();
        let sub = Path::new("refusals");
        crate::create_directory_beneath(&base, sub).unwrap();

        let path =
            write_json_record_beneath(&base, sub, "rec-1", &json!({"fault": "denied"})).unwrap();
        assert_eq!(path, base.join("refusals/rec-1.json"));
        let parsed: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(parsed, json!({"fault": "denied"}));

        let duplicate =
            write_json_record_beneath(&base, sub, "rec-1", &json!({"fault": "other"})).unwrap_err();
        assert_eq!(duplicate.kind(), ErrorKind::AlreadyExists);
    }

    #[test]
    fn write_private_bytes_and_publish_bytes_enforce_destination_containment() {
        let root = tempdir().unwrap();
        let dir = root.path().join("vault-audit");
        let sibling = root.path().join("other");
        create_directory(&dir).unwrap();
        create_directory(&sibling).unwrap();

        let path = dir.join("events.json");
        write_private_bytes(&dir, &path, b"[{\"seq\":1}]", AuditWriteMode::Replace).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"[{\"seq\":1}]");

        let receipt = dir.join("decision.json");
        assert_eq!(
            publish_private_bytes_unsynced(&dir, &receipt, b"{}\n").unwrap(),
            PublishOutcome::Published
        );
        assert_eq!(
            publish_private_bytes_unsynced(&dir, &receipt, b"{}\n").unwrap(),
            PublishOutcome::AlreadyExists
        );

        let escaped = dir.join("../other/escape.json");
        assert_eq!(
            write_private_bytes(&dir, &escaped, b"{}", AuditWriteMode::Replace)
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidInput
        );
        let cross_dir = sibling.join("elsewhere.json");
        assert_eq!(
            publish_private_bytes_unsynced(&dir, &cross_dir, b"{}")
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidInput
        );
        let nested = dir.join("sub/nested.json");
        assert_eq!(
            publish_json_line_unsynced(&dir, &nested, &json!({}))
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidInput
        );
        let temp_name = dir.join(".nessa-0123456789abcdef0123456789abcdef.tmp");
        assert_eq!(
            write_private_bytes(&dir, &temp_name, b"{}", AuditWriteMode::Replace)
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidInput
        );
    }

    #[test]
    fn invalid_record_ids_and_non_directory_target_fail_closed() {
        let root = tempdir().unwrap();
        let log = PrivateAuditDir::open(root.path().join("audit")).unwrap();
        for bad in ["", ".", "..", "a/b", "a\\b", "../escape", "bad\0id"] {
            let error = log.publish_json(bad, &json!({})).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidInput, "for id {bad:?}");
        }

        let file_path = root.path().join("not-a-dir");
        fs::write(&file_path, b"occupied").unwrap();
        let blocked = PrivateAuditDir::new(file_path);
        let error = blocked.publish_json("rec", &json!({})).unwrap_err();
        assert!(matches!(
            error.kind(),
            ErrorKind::AlreadyExists | ErrorKind::PermissionDenied | ErrorKind::NotADirectory
        ));
    }
}
