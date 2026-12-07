use crate::{
    application::{RunnerArchives, SandboxError, SnapshotBlobs, SnapshotRequest},
    domain::{InstanceKey, SnapshotRef},
    infrastructure::labels::snapshot_id,
};

pub async fn snapshot(
    blobs: &dyn SnapshotBlobs,
    archives: &dyn RunnerArchives,
    key: &InstanceKey,
    request: SnapshotRequest,
    max_bytes: u64,
) -> Result<SnapshotRef, SandboxError> {
    let upload = match request.upload {
        Some(upload) => upload,
        None => blobs.upload(&snapshot_id(key)?, max_bytes).await?,
    };
    let limit = upload.max_bytes.min(max_bytes);
    let too_large = SandboxError::SnapshotTooLarge { max_bytes: limit };
    let archived = match archives.archive(key, &upload, limit).await {
        Ok(archived) if archived.bytes <= limit => archived,
        Ok(_) | Err(SandboxError::SnapshotTooLarge { .. }) => return Err(too_large),
        Err(other) => return Err(other),
    };
    Ok(SnapshotRef {
        id: upload.id,
        generation: key.generation,
        bytes: archived.bytes,
        sha256: archived.sha256,
    })
}
