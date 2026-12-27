use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::domain::ListenRecord;

#[derive(Serialize, Deserialize)]
#[serde(remote = "ListenRecord", rename_all = "camelCase", deny_unknown_fields)]
struct Written {
    gateway_id: String,
    build_version: String,
    socket: Option<PathBuf>,
    tcp: String,
    pid: u32,
    executable: Option<PathBuf>,
    started_at: u64,
}

fn read_from(bytes: &[u8]) -> serde_json::Result<ListenRecord> {
    let mut json = serde_json::Deserializer::from_slice(bytes);
    let record = Written::deserialize(&mut json)?;
    json.end()?;
    Ok(record)
}

pub fn publish(path: &Path, record: &ListenRecord) -> std::io::Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| std::io::Error::other("listen record has no directory"))?;
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(directory)?;
    let temporary = directory.join(format!(".listen-{}.json", uuid::Uuid::new_v4()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let written = (|| {
        let mut file = options.open(&temporary)?;
        Written::serialize(record, &mut serde_json::Serializer::new(&mut file))?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        std::fs::rename(&temporary, path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

pub fn read(path: &Path) -> std::io::Result<Option<ListenRecord>> {
    match std::fs::read(path) {
        Ok(bytes) => read_from(&bytes).map(Some).map_err(std::io::Error::other),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn withdraw(path: &Path, pid: u32) -> std::io::Result<()> {
    match read(path) {
        Ok(Some(record)) if record.pid == pid => std::fs::remove_file(path),
        Ok(_) => Ok(()),
        Err(error) => Err(error),
    }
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
}
