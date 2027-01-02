use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use nessa_local_storage::{
    create_directory, open, publish_new, sync_directory, sync_tree, OpenMode,
};

use async_trait::async_trait;

use crate::application::{ManifestPublisher, PublishedRecord};
use crate::domain::{encode_identity as encode, StoreKind};

#[derive(Debug)]
pub enum BundlePublishError {
    InvalidRoot(PathBuf),
    InvalidIdentity(String),
    AlreadyExists {
        path: PathBuf,
        source: io::Error,
    },
    Io {
        operation: &'static str,
        path: PathBuf,
        source: io::Error,
    },
    TaskJoin(String),
}

impl fmt::Display for BundlePublishError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRoot(path) => write!(f, "invalid bundle root path: {}", path.display()),
            Self::InvalidIdentity(identity) => write!(f, "invalid record identity: {identity}"),
            Self::AlreadyExists { path, source } => {
                write!(
                    f,
                    "bundle destination {} already exists: {source}",
                    path.display()
                )
            }
            Self::Io {
                operation,
                path,
                source,
            } => write!(f, "{operation} failed for {}: {source}", path.display()),
            Self::TaskJoin(message) => write!(f, "bundle publish worker failed: {message}"),
        }
    }
}

impl std::error::Error for BundlePublishError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::AlreadyExists { source, .. } | Self::Io { source, .. } => Some(source),
            Self::InvalidRoot(_) | Self::InvalidIdentity(_) | Self::TaskJoin(_) => None,
        }
    }
}

pub struct DirectoryPublisher {
    root: PathBuf,
}

impl DirectoryPublisher {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub async fn publish(
        &self,
        manifest: &str,
        records: &[PublishedRecord],
    ) -> Result<(), BundlePublishError> {
        let root = self.root.clone();
        let manifest = manifest.to_owned();
        let records = records.to_vec();
        nessa_telemetry::blocking(move || write_bundle(&root, &manifest, &records))
            .await
            .map_err(|error| BundlePublishError::TaskJoin(error.to_string()))?
    }
}

#[async_trait]
impl ManifestPublisher for DirectoryPublisher {
    async fn put(&self, manifest: &str, records: &[PublishedRecord]) -> Result<(), ()> {
        self.publish(manifest, records).await.map_err(|_| ())
    }
}

fn write_bundle(
    root: &Path,
    manifest: &str,
    records: &[PublishedRecord],
) -> Result<(), BundlePublishError> {
    let parent = root
        .parent()
        .ok_or_else(|| BundlePublishError::InvalidRoot(root.to_path_buf()))?;
    let staging = StagedDir::create(root)?;
    for record in records {
        let path = record_path(staging.path(), record.store, &record.identity)?;
        if let Some(record_parent) = path.parent() {
            create_directory(record_parent).map_err(|source| BundlePublishError::Io {
                operation: "create_directory",
                path: record_parent.to_path_buf(),
                source,
            })?;
        }
        write_synced(&path, &record.bytes)?;
    }
    write_synced(&staging.path().join("manifest.txt"), manifest.as_bytes())?;
    sync_tree(staging.path()).map_err(|source| BundlePublishError::Io {
        operation: "sync_tree",
        path: staging.path().to_path_buf(),
        source,
    })?;
    publish_new(staging.path(), root).map_err(|source| {
        if source.kind() == io::ErrorKind::AlreadyExists {
            BundlePublishError::AlreadyExists {
                path: root.to_path_buf(),
                source,
            }
        } else {
            BundlePublishError::Io {
                operation: "publish_new",
                path: root.to_path_buf(),
                source,
            }
        }
    })?;
    sync_directory(parent).map_err(|source| BundlePublishError::Io {
        operation: "sync_directory",
        path: parent.to_path_buf(),
        source,
    })
}

fn write_synced(path: &Path, bytes: &[u8]) -> Result<(), BundlePublishError> {
    let mut file = open(path, OpenMode::CreateNew).map_err(|source| BundlePublishError::Io {
        operation: "open",
        path: path.to_path_buf(),
        source,
    })?;
    file.write_all(bytes)
        .map_err(|source| BundlePublishError::Io {
            operation: "write_all",
            path: path.to_path_buf(),
            source,
        })?;
    file.sync_all().map_err(|source| BundlePublishError::Io {
        operation: "sync_all",
        path: path.to_path_buf(),
        source,
    })
}

struct StagedDir {
    path: PathBuf,
}

impl StagedDir {
    fn create(root: &Path) -> Result<Self, BundlePublishError> {
        let path = staging(root)?;
        let _ = fs::remove_dir_all(&path);
        create_directory(&path).map_err(|source| BundlePublishError::Io {
            operation: "create_directory",
            path: path.clone(),
            source,
        })?;
        Ok(Self { path })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for StagedDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn staging(root: &Path) -> Result<PathBuf, BundlePublishError> {
    static ATTEMPT: AtomicU64 = AtomicU64::new(1);
    let name = root
        .file_name()
        .ok_or_else(|| BundlePublishError::InvalidRoot(root.to_path_buf()))?;
    let mut staged = name.to_os_string();
    staged.push(format!(
        ".partial-{}-{}",
        std::process::id(),
        ATTEMPT.fetch_add(1, Ordering::Relaxed)
    ));
    Ok(root.with_file_name(staged))
}

fn record_path(
    root: &Path,
    store: StoreKind,
    identity: &str,
) -> Result<PathBuf, BundlePublishError> {
    let name = encode(identity);
    if name.is_empty() || name.contains('/') || name.contains('\\') {
        return Err(BundlePublishError::InvalidIdentity(identity.to_owned()));
    }
    Ok(root.join("records").join(store.as_str()).join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_publish_attempt_has_its_own_staging_directory() {
        let root = Path::new("/tmp/export-cut");
        let first = staging(root).unwrap();
        let second = staging(root).unwrap();
        assert_ne!(first, second);
        assert_eq!(first.parent(), root.parent());
        let first_name = first.file_name().unwrap().to_string_lossy();
        let second_name = second.file_name().unwrap().to_string_lossy();
        assert!(first_name.starts_with("export-cut.partial-"));
        assert!(second_name.starts_with("export-cut.partial-"));
        assert_ne!(first_name, "export-cut.partial");
    }

    #[cfg(unix)]
    #[test]
    fn a_published_bundle_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;

        use crate::application::PublishedRecord;

        let root = tempfile::tempdir().unwrap();
        let published = root.path().join("cut");
        let records = vec![PublishedRecord {
            store: StoreKind::ConversationAudit,
            identity: "creation/note.json".to_owned(),
            bytes: b"audit".to_vec(),
        }];
        write_bundle(&published, "manifest-line\n", &records).unwrap();
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&published), 0o700);
        assert_eq!(mode(&published.join("manifest.txt")), 0o600);
        assert_eq!(mode(&published.join("records")), 0o700);
        assert_eq!(mode(&published.join("records/conversation-audit")), 0o700);
        let file = published
            .join("records/conversation-audit")
            .join(encode("creation/note.json"));
        assert_eq!(mode(&file), 0o600);
        assert_eq!(fs::read(file).unwrap(), b"audit");
        assert_eq!(
            fs::read(published.join("manifest.txt")).unwrap(),
            b"manifest-line\n"
        );
    }

    #[test]
    fn publishing_over_existing_bundle_returns_typed_already_exists_without_clobbering() {
        let root = tempfile::tempdir().unwrap();
        let published = root.path().join("cut");
        write_bundle(&published, "original\n", &[]).unwrap();
        let err = write_bundle(&published, "replacement\n", &[]).unwrap_err();
        assert!(
            matches!(err, BundlePublishError::AlreadyExists { .. }),
            "expected AlreadyExists, got {err:?}"
        );
        assert_eq!(
            fs::read(published.join("manifest.txt")).unwrap(),
            b"original\n"
        );
    }
}
