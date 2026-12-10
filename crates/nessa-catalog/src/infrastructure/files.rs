use super::MAX_OVERRIDE_BYTES;
use crate::application::{
    AcceptedOverrideStore, CatalogAudit, CatalogAuditFailed, CatalogAuditRecord, FileIdentity,
    OverrideFile, OverrideRead,
};
use nessa_local_storage::{
    create_private_directory_tree_beneath, sync_directory, PrivateTempFile,
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const CATALOG: &str = "catalog";
const OVERRIDE: &str = "override.json";
const ACCEPTED: &str = "accepted-override.json";

pub struct FileOverride {
    path: PathBuf,
}

impl FileOverride {
    pub fn in_namespace(namespace: &Path) -> Self {
        Self {
            path: namespace.join(CATALOG).join(OVERRIDE),
        }
    }
}

fn identity(metadata: &std::fs::Metadata) -> FileIdentity {
    let modified_ns = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_nanos() as i128);
    #[cfg(unix)]
    let (device, inode) = {
        use std::os::unix::fs::MetadataExt;
        (metadata.dev(), metadata.ino())
    };
    #[cfg(not(unix))]
    let (device, inode) = (0, 0);
    FileIdentity {
        device,
        inode,
        size: metadata.len(),
        modified_ns,
    }
}

impl OverrideFile for FileOverride {
    fn identity(&self) -> Result<Option<FileIdentity>, String> {
        match std::fs::metadata(&self.path) {
            Ok(metadata) => Ok(Some(identity(&metadata))),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    fn read(&self) -> OverrideRead {
        let file = match std::fs::File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return OverrideRead::Missing,
            Err(error) => return OverrideRead::Unreadable(error.to_string()),
        };
        let metadata = match file.metadata() {
            Ok(metadata) if metadata.is_file() => metadata,
            Ok(_) => return OverrideRead::Unreadable("it is not a file".into()),
            Err(error) => return OverrideRead::Unreadable(error.to_string()),
        };
        let mut bytes = Vec::new();
        if let Err(error) = file
            .take(MAX_OVERRIDE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
        {
            return OverrideRead::Unreadable(error.to_string());
        }
        OverrideRead::Present {
            bytes,
            identity: identity(&metadata),
        }
    }
}

pub struct FileAcceptedOverride {
    namespace: PathBuf,
}

impl FileAcceptedOverride {
    pub fn in_namespace(namespace: &Path) -> Self {
        Self {
            namespace: namespace.to_path_buf(),
        }
    }

    fn path(&self) -> PathBuf {
        self.namespace.join(CATALOG).join(ACCEPTED)
    }
}

impl AcceptedOverrideStore for FileAcceptedOverride {
    fn load(&self) -> Result<Option<Vec<u8>>, String> {
        match std::fs::read(self.path()) {
            Ok(bytes) if bytes.len() <= MAX_OVERRIDE_BYTES => Ok(Some(bytes)),
            Ok(_) => Err("it is larger than an override may be".into()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    fn save(&self, bytes: Option<&[u8]>) -> Result<(), String> {
        let directory = Path::new(CATALOG);
        create_private_directory_tree_beneath(&self.namespace, directory)
            .map_err(|error| error.to_string())?;
        match bytes {
            Some(bytes) => {
                let mut file = PrivateTempFile::new_beneath(&self.namespace, directory)
                    .map_err(|error| error.to_string())?;
                file.as_file_mut()
                    .write_all(bytes)
                    .and_then(|()| file.as_file().sync_all())
                    .map_err(|error| error.to_string())?;
                file.persist_beneath(&directory.join(ACCEPTED))
                    .map_err(|error| error.to_string())?;
            }
            None => match std::fs::remove_file(self.path()) {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error.to_string()),
            },
        }
        sync_directory(&self.namespace.join(CATALOG)).map_err(|error| error.to_string())
    }
}

pub struct DurableCatalogAudit {
    namespace: PathBuf,
}

impl DurableCatalogAudit {
    pub fn in_namespace(namespace: &Path) -> Self {
        Self {
            namespace: namespace.to_path_buf(),
        }
    }
}

impl CatalogAudit for DurableCatalogAudit {
    fn record(&self, record: &CatalogAuditRecord) -> Result<(), CatalogAuditFailed> {
        let directory = Path::new("audit").join(CATALOG);
        create_private_directory_tree_beneath(&self.namespace, &directory)
            .map_err(|_| CatalogAuditFailed)?;
        let observed_at_ms = nessa_timer::clock::wall_now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as u64);
        let body = json!({
            "kind": "catalog_override",
            "target": { "catalog": "override.json" },
            "transition": {
                "before": record.before_sha256,
                "requested": record.override_sha256,
                "outcome": record.outcome.name(),
                "snapshotBefore": record.snapshot_before.map(|id| id.get()),
                "snapshotAfter": record.snapshot_after.map(|id| id.get()),
            },
            "cause": record.cause.name(),
            "initiator": { "kind": "operator_file" },
            "problem": record.problem,
            "observedAtMs": observed_at_ms,
        });
        let bytes = serde_json::to_vec(&body).map_err(|_| CatalogAuditFailed)?;
        let name = format!(
            "catalog-{observed_at_ms:013}-{:x}.json",
            Sha256::digest(&bytes)
        );
        let mut file = PrivateTempFile::new_beneath(&self.namespace, &directory)
            .map_err(|_| CatalogAuditFailed)?;
        file.as_file_mut()
            .write_all(&bytes)
            .and_then(|()| file.as_file().sync_all())
            .map_err(|_| CatalogAuditFailed)?;
        file.publish_new_beneath(&directory.join(name))
            .map_err(|_| CatalogAuditFailed)?;
        sync_directory(&self.namespace.join(directory)).map_err(|_| CatalogAuditFailed)
    }
}
