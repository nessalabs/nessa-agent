use super::leader::{Leader, ARTIFACTS};
#[cfg(unix)]
use crate::core::RunError;
use nessa_artifacts::infrastructure::SqlArtifactRecords;
#[cfg(unix)]
use nessa_artifacts::{application::ArtifactStore, infrastructure::ArtifactFiles};
use nessa_auth::application::group_admin::WorkStore;
#[cfg(unix)]
use std::path::Path;
use std::sync::Arc;

#[cfg(unix)]
pub(super) fn open(leader: &Leader, directory: &Path) -> Result<Option<ArtifactStore>, RunError> {
    let Some(records) = records(leader) else {
        return Ok(None);
    };
    let root = directory
        .parent()
        .ok_or_else(|| RunError::Agent("invalid namespace directory".into()))?
        .join("artifacts");
    let files = ArtifactFiles::open(root)
        .map_err(|error| RunError::Agent(format!("artifact files: {error}")))?;
    let store = ArtifactStore::new(Arc::new(records), Arc::new(files));
    let sweeping = store.clone();
    leader.scheduler().spawn(
        "artifact_sweep",
        Box::pin(async move {
            match sweeping.sweep().await {
                Ok(0) => {}
                Ok(left) => {
                    tracing::warn!(left, "artifact files no version names could not be removed")
                }
                Err(error) => tracing::warn!(%error, "artifact files were not swept"),
            }
        }),
    );
    Ok(Some(store))
}

pub(super) fn records(leader: &Leader) -> Option<SqlArtifactRecords> {
    leader
        .sql(&ARTIFACTS)
        .map(|opened| SqlArtifactRecords::new(opened.store))
}

pub(super) fn owned_work(leader: &Leader) -> WorkStore {
    match records(leader) {
        Some(records) => WorkStore::Open(Arc::new(records)),
        None => WorkStore::NotOpened,
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::composition::leader::lead_locally;
    use nessa_artifacts::{application::ArtifactBytes, domain::BlobName};
    use std::time::Duration;

    async fn leader(at: &Path) -> Leader {
        let namespace = at.join("namespace");
        if !namespace.exists() {
            nessa_local_storage::create_directory(&namespace).unwrap();
        }
        lead_locally(
            Some(&namespace),
            Some(&at.join("auth")),
            Duration::from_secs(3600),
        )
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn spec_artstore_002_a_gateway_that_opens_the_store_sweeps_it() {
        let directory = tempfile::tempdir().unwrap();
        let leader = leader(directory.path()).await;
        let files = ArtifactFiles::open(directory.path().join("artifacts")).unwrap();
        files
            .put(BlobName::fresh(), b"no version names me".to_vec())
            .await
            .unwrap();
        let store = open(&leader, &directory.path().join("conversations"))
            .unwrap()
            .unwrap();
        tokio::time::timeout(Duration::from_secs(10), async {
            while !files.list().await.unwrap().is_empty() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert_eq!(store.sweep().await.unwrap(), 0);
    }

    #[tokio::test]
    async fn a_gateway_whose_artifact_files_cannot_open_does_not_start() {
        let directory = tempfile::tempdir().unwrap();
        let leader = leader(directory.path()).await;
        std::fs::write(directory.path().join("artifacts"), b"in the way").unwrap();
        assert!(open(&leader, &directory.path().join("conversations")).is_err());
    }
}
