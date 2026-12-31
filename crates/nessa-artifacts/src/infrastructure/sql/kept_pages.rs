use super::{lock_artifact, lock_scope, rows};
use crate::application::{Keeping, KeptPage, PageKeep, RecordsError};
use crate::domain::Refusal;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_data::{params, Tx};

pub(super) fn keep(tx: &mut dyn Tx, keep: &PageKeep) -> Result<Keeping, RecordsError> {
    let artifact = keep.artifact.to_string();
    let not_found = Err(RecordsError::Refused(Refusal::NotFound));
    if lock_artifact(tx, &keep.artifact)?.is_none() {
        return not_found;
    }
    let version = tx.query_opt(
        "SELECT number FROM versions WHERE artifact = ? AND number = ?",
        params![artifact, keep.version],
    )?;
    if version.is_none() {
        return not_found;
    }
    lock_scope(tx, &format!("kept_pages:{}", keep.person))?;
    let moved = tx.execute(
        "UPDATE kept_pages SET version = ?, title = ? WHERE person = ? AND artifact = ?",
        params![keep.version, keep.title, keep.person, artifact],
    )?;
    if moved == 1 {
        return Ok(Keeping::Kept);
    }
    let row = tx.query_one(
        "SELECT CAST(COUNT(*) AS BIGINT), CAST(COALESCE(MAX(place), 0) AS BIGINT)
         FROM kept_pages WHERE person = ?",
        params![keep.person],
    )?;
    let (held, last): (u64, u64) = (row.get(0)?, row.get(1)?);
    if held >= keep.most as u64 {
        return Ok(Keeping::Full);
    }
    tx.execute(
        "INSERT INTO kept_pages(person, artifact, version, title, place) VALUES (?, ?, ?, ?, ?)",
        params![
            keep.person,
            artifact,
            keep.version,
            keep.title,
            last.saturating_add(1)
        ],
    )?;
    Ok(Keeping::Kept)
}

pub(super) fn drop(
    tx: &mut dyn Tx,
    person: &str,
    artifact: &ArtifactId,
) -> Result<(), RecordsError> {
    tx.execute(
        "DELETE FROM kept_pages WHERE person = ? AND artifact = ?",
        params![person, artifact.to_string()],
    )?;
    Ok(())
}

pub(super) fn list(tx: &mut dyn Tx, person: &str) -> Result<Vec<KeptPage>, RecordsError> {
    tx.query(
        "SELECT versions.digest, versions.media_type, versions.size, kept_pages.artifact,
            kept_pages.version, kept_pages.title
         FROM kept_pages JOIN versions ON versions.artifact = kept_pages.artifact
            AND versions.number = kept_pages.version
         WHERE kept_pages.person = ? ORDER BY kept_pages.place",
        params![person],
    )?
    .into_iter()
    .map(|row| {
        Ok(KeptPage {
            file: rows::file(&row, 0)?,
            artifact: rows::artifact_id(&row.get::<String>(3)?)?,
            version: row.get(4)?,
            title: row.get(5)?,
        })
    })
    .collect()
}
