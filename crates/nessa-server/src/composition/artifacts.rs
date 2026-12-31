#[cfg(unix)]
use super::aws;
use super::leader::{Leader, ARTIFACTS};
#[cfg(unix)]
use crate::core::RunError;
use nessa_artifacts::infrastructure::SqlArtifactRecords;
#[cfg(unix)]
use nessa_artifacts::{
    application::{ArtifactBytes, ArtifactStore},
    infrastructure::ArtifactFiles,
};
#[cfg(unix)]
use nessa_artifacts_s3::S3ArtifactBytes;
use nessa_auth::application::group_admin::WorkStore;
#[cfg(unix)]
use nessa_aws::s3::S3Bucket;
#[cfg(unix)]
use nessa_gateway_host::env::BlobSettings;
use std::sync::Arc;
#[cfg(unix)]
use std::{path::Path, time::Duration};

#[cfg(unix)]
const S3_CALL_TIMEOUT: Duration = Duration::from_secs(30);
#[cfg(unix)]
const SWEEP_EVERY: Duration = Duration::from_secs(3600);

#[cfg(unix)]
pub(super) fn open(
    leader: &Leader,
    directory: &Path,
    blobs: Option<&BlobSettings>,
) -> Result<Option<ArtifactStore>, RunError> {
    let Some(records) = records(leader) else {
        return Ok(None);
    };
    let bytes: Arc<dyn ArtifactBytes> = match blobs {
        Some(settings) => {
            let keys = aws::credentials()
                .map_err(|none| RunError::Agent(format!("{}: {}", none.what, none.why)))?;
            let bucket = S3Bucket::new(
                &settings.bucket,
                &settings.region,
                settings.endpoint.as_deref(),
                keys,
                S3_CALL_TIMEOUT,
            )
            .map_err(|error| RunError::Agent(format!("artifact s3 bucket: {error}")))?;
            Arc::new(
                S3ArtifactBytes::try_with_prefix(Arc::new(bucket), &settings.prefix)
                    .map_err(|error| RunError::Agent(format!("artifact s3 prefix: {error}")))?,
            )
        }
        None => {
            let root = directory
                .parent()
                .ok_or_else(|| RunError::Agent("invalid namespace directory".into()))?
                .join("artifacts");
            let files = ArtifactFiles::open(root)
                .map_err(|error| RunError::Agent(format!("artifact files: {error}")))?;
            Arc::new(files)
        }
    };
    let store = ArtifactStore::new(Arc::new(records), bytes);
    let sweeping = store.clone();
    leader.scheduler().spawn(
        "artifact_sweep",
        Box::pin(async move {
            loop {
                match sweeping.sweep().await {
                    Ok(0) => {}
                    Ok(left) => {
                        tracing::warn!(left, "artifact files no version names could not be removed")
                    }
                    Err(error) => tracing::warn!(%error, "artifact files were not swept"),
                }
                nessa_timer::clock::sleep(SWEEP_EVERY).await;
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
        let store = open(&leader, &directory.path().join("conversations"), None)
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
        assert!(open(&leader, &directory.path().join("conversations"), None).is_err());
    }

    #[tokio::test]
    async fn a_gateway_whose_artifact_s3_config_is_invalid_does_not_start() {
        let directory = tempfile::tempdir().unwrap();
        let leader = leader(directory.path()).await;
        let bad = BlobSettings {
            region: "us-east-1".to_owned(),
            bucket: "nessa-artifacts".to_owned(),
            prefix: "blobs".to_owned(),
            endpoint: Some("not-a-url".to_owned()),
        };
        assert!(open(&leader, &directory.path().join("conversations"), Some(&bad)).is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn a_gateway_periodically_sweeps_orphan_artifact_files_after_startup() {
        let directory = tempfile::tempdir().unwrap();
        let leader = leader(directory.path()).await;
        let files = ArtifactFiles::open(directory.path().join("artifacts")).unwrap();
        let store = open(&leader, &directory.path().join("conversations"), None)
            .unwrap()
            .unwrap();
        tokio::task::yield_now().await;
        files
            .put(BlobName::fresh(), b"orphan created after startup".to_vec())
            .await
            .unwrap();
        assert_eq!(files.list().await.unwrap().len(), 1);
        tokio::time::advance(SWEEP_EVERY).await;
        tokio::time::timeout(Duration::from_secs(10), async {
            while !files.list().await.unwrap().is_empty() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert_eq!(store.sweep().await.unwrap(), 0);
    }
}
