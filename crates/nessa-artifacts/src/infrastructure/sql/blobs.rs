use super::rows;
use crate::application::RecordsError;
use crate::domain::BlobName;
use nessa_data::{params, Tx};
use std::collections::HashSet;

pub(super) fn named(tx: &mut dyn Tx) -> Result<HashSet<BlobName>, RecordsError> {
    tx.query("SELECT blob FROM versions", params![])?
        .iter()
        .map(|row| rows::blob(&row.get::<String>(0)?))
        .collect()
}

pub(super) fn removed(tx: &mut dyn Tx) -> Result<Vec<BlobName>, RecordsError> {
    tx.query("SELECT blob FROM removed_blobs", params![])?
        .iter()
        .map(|row| rows::blob(&row.get::<String>(0)?))
        .collect()
}

pub(super) fn forget(tx: &mut dyn Tx, blobs: &[BlobName]) -> Result<(), RecordsError> {
    for blob in blobs {
        tx.execute(
            "DELETE FROM removed_blobs WHERE blob = ?",
            params![blob.to_string()],
        )?;
    }
    Ok(())
}
