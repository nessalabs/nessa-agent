use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::domain::ListenRecord;

const MAX_LISTEN_RECORD_BYTES: u64 = 16 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublishedInstance {
    nonce: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Written {
    gateway_id: String,
    build_version: String,
    socket: Option<PathBuf>,
    tcp: String,
    pid: u32,
    executable: Option<PathBuf>,
    started_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    instance: Option<String>,
}

impl Written {
    fn from_record(record: &ListenRecord, instance: Option<String>) -> Self {
        Self {
            gateway_id: record.gateway_id.clone(),
            build_version: record.build_version.clone(),
            socket: record.socket.clone(),
            tcp: record.tcp.clone(),
            pid: record.pid,
            executable: record.executable.clone(),
            started_at: record.started_at,
            instance,
        }
    }

    fn into_record(self) -> ListenRecord {
        ListenRecord {
            gateway_id: self.gateway_id,
            build_version: self.build_version,
            socket: self.socket,
            tcp: self.tcp,
            pid: self.pid,
            executable: self.executable,
            started_at: self.started_at,
        }
    }
}

fn read_from(bytes: &[u8]) -> serde_json::Result<Written> {
    let mut json = serde_json::Deserializer::from_slice(bytes);
    let record = Written::deserialize(&mut json)?;
    json.end()?;
    Ok(record)
}

fn ensure_private_directory(directory: &Path) -> io::Result<()> {
    nessa_local_storage::create_directory(directory)
}

fn write_record(path: &Path, written: &Written) -> io::Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| io::Error::other("listen record has no directory"))?;
    ensure_private_directory(directory)?;
    if let Ok(metadata) = std::fs::symlink_metadata(path) {
        if metadata.file_type().is_symlink() {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "listen record path must not be a symlink",
            ));
        }
    }
    let mut file = nessa_local_storage::PrivateTempFile::new_in(directory)?;
    serde_json::to_writer(file.as_file_mut(), written)?;
    file.as_file_mut().write_all(b"\n")?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    nessa_local_storage::sync_directory(directory)
}

fn read_written(path: &Path) -> io::Result<Option<Written>> {
    let mut file =
        match nessa_local_storage::open(path, nessa_local_storage::OpenMode::ReadNonblocking) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
    let mut bytes = Vec::new();
    Read::by_ref(&mut file)
        .take(MAX_LISTEN_RECORD_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_LISTEN_RECORD_BYTES {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "listen record exceeds maximum size",
        ));
    }
    read_from(&bytes).map(Some).map_err(io::Error::other)
}

pub fn publish(path: &Path, record: &ListenRecord) -> io::Result<()> {
    write_record(path, &Written::from_record(record, None))
}

pub fn publish_instance(path: &Path, record: &ListenRecord) -> io::Result<PublishedInstance> {
    let nonce = uuid::Uuid::new_v4().to_string();
    write_record(path, &Written::from_record(record, Some(nonce.clone())))?;
    Ok(PublishedInstance { nonce })
}

pub fn read(path: &Path) -> io::Result<Option<ListenRecord>> {
    Ok(read_written(path)?.map(Written::into_record))
}

pub fn withdraw(path: &Path, pid: u32) -> io::Result<()> {
    match read_written(path) {
        Ok(Some(written)) if written.instance.is_none() && written.pid == pid => {
            remove_and_sync(path)
        }
        Ok(_) => Ok(()),
        Err(error) => Err(error),
    }
}

pub fn withdraw_instance(path: &Path, instance: &PublishedInstance) -> io::Result<()> {
    match read_written(path) {
        Ok(Some(written)) if written.instance.as_deref() == Some(instance.nonce.as_str()) => {
            remove_and_sync(path)
        }
        Ok(_) => Ok(()),
        Err(error) => Err(error),
    }
}

fn remove_and_sync(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    }
    if let Some(directory) = path.parent() {
        nessa_local_storage::sync_directory(directory)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(pid: u32) -> ListenRecord {
        ListenRecord {
            gateway_id: "gateway".into(),
            build_version: "0.2.0".into(),
            socket: Some(PathBuf::from("/run/user/1/nessa/ab/gateway.sock")),
            tcp: "127.0.0.1:41000".into(),
            pid,
            executable: Some(PathBuf::from("/home/a/.nessa/host/versions/0.2.0-ab/nessa")),
            started_at: 1,
        }
    }

    #[test]
    fn publishes_privately_and_reads_back_the_contract_fields() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("ns/run/listen.json");
        publish(&path, &record(7)).unwrap();
        assert_eq!(read(&path).unwrap(), Some(record(7)));
        let text: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let mut keys: Vec<_> = text.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "buildVersion",
                "executable",
                "gatewayId",
                "pid",
                "socket",
                "startedAt",
                "tcp"
            ]
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
            let mode = std::fs::metadata(path.parent().unwrap())
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o700);
        }
        assert_eq!(
            std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
            1
        );
    }

    #[test]
    fn only_the_publishing_process_withdraws_its_record() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("run/listen.json");
        publish(&path, &record(7)).unwrap();
        withdraw(&path, 8).unwrap();
        assert!(path.exists());
        withdraw(&path, 7).unwrap();
        assert_eq!(read(&path).unwrap(), None);
        withdraw(&path, 7).unwrap();
    }

    #[test]
    fn instance_nonce_prevents_stale_same_pid_withdraw() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("run/listen.json");
        let first = publish_instance(&path, &record(7)).unwrap();
        let second = publish_instance(&path, &record(7)).unwrap();
        assert_ne!(first, second);
        withdraw_instance(&path, &first).unwrap();
        assert_eq!(read(&path).unwrap(), Some(record(7)));
        withdraw(&path, 7).unwrap();
        assert_eq!(read(&path).unwrap(), Some(record(7)));
        withdraw_instance(&path, &second).unwrap();
        assert_eq!(read(&path).unwrap(), None);
    }

    #[test]
    fn read_rejects_oversized_listen_record() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("run");
        ensure_private_directory(&dir).unwrap();
        let path = dir.join("listen.json");
        let mut temp = nessa_local_storage::PrivateTempFile::new_in(&dir).unwrap();
        temp.as_file_mut()
            .write_all(&vec![b' '; (MAX_LISTEN_RECORD_BYTES + 1) as usize])
            .unwrap();
        temp.persist(&path).unwrap();
        let err = read(&path).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidData);
    }

    #[cfg(unix)]
    #[test]
    fn read_and_publish_refuse_symlinks() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("run");
        ensure_private_directory(&dir).unwrap();
        let target = root.path().join("elsewhere.json");
        std::fs::write(&target, b"{}").unwrap();
        let link = dir.join("listen.json");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let err = read(&link).unwrap_err();
        assert!(nessa_local_storage::is_unsafe_file(&err), "{err}");
        let err = publish(&link, &record(7)).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::PermissionDenied, "{err}");
    }
}
