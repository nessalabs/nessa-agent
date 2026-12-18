use super::store::{begin, failed, owner_from, unreadable, LocalIssueStore};
use crate::application::provider::{Binding, Checkpoint, ShareablePage};
use crate::application::{
    GithubSource, IssueFuture, SourceKind, SourceRow, SourceStale, SourceState, SourceStore,
    StoreError, SyncOutcome,
};
use crate::domain::{GithubRepo, ProjectId};
use nessa_auth::domain::Owner;
use nessa_local_database::rusqlite::{params, Connection, OptionalExtension, Row, Transaction};

const SOURCE_COLUMNS: &str =
    "kind, state, repo_id, repo_name, source_version, synced_at, outcome, attempted_at, \
     pending_since, provider_registration, json_extract(provider_checkpoint, '$.revision')";

fn int(value: u64) -> Result<i64, StoreError> {
    i64::try_from(value).map_err(|_| StoreError::Unavailable)
}

fn count(value: i64) -> Result<u64, StoreError> {
    u64::try_from(value).map_err(|_| unreadable("count"))
}

fn source_row(row: &Row<'_>) -> nessa_local_database::rusqlite::Result<SourceParts> {
    Ok(SourceParts {
        kind: row.get(0)?,
        state: row.get(1)?,
        repo_id: row.get(2)?,
        repo_name: row.get(3)?,
        version: row.get(4)?,
        synced_at: row.get(5)?,
        outcome: row.get(6)?,
        attempted_at: row.get(7)?,
        pending_since: row.get(8)?,
        registration: row.get(9)?,
        provider_revision: row.get(10)?,
    })
}

struct SourceParts {
    kind: String,
    state: String,
    repo_id: Option<i64>,
    repo_name: Option<String>,
    version: i64,
    synced_at: Option<i64>,
    outcome: Option<String>,
    attempted_at: Option<i64>,
    pending_since: Option<i64>,
    registration: Option<String>,
    provider_revision: Option<i64>,
}

fn source_from(parts: SourceParts) -> Result<SourceRow, StoreError> {
    let kind = match (
        parts.kind.as_str(),
        parts.repo_id,
        parts.repo_name,
        parts.registration,
    ) {
        ("nessa", None, None, None) => SourceKind::Nessa,
        ("nessa", None, None, Some(id)) if parts.state == "armed" => {
            let registration =
                uuid::Uuid::parse_str(&id).map_err(|_| unreadable("provider registration"))?;
            if registration.is_nil() || registration.to_string() != id {
                return Err(unreadable("provider registration"));
            }
            SourceKind::Provider(registration)
        }
        ("github", Some(id), Some(name), None) => SourceKind::Github(GithubSource {
            repo_id: count(id)?,
            name: GithubRepo::parse(&name).map_err(|_| unreadable("repository"))?,
        }),
        _ => return Err(unreadable("source kind")),
    };
    Ok(SourceRow {
        provider_revision: parts.provider_revision.map(count).transpose()?,
        kind,
        state: match parts.state.as_str() {
            "pending" => SourceState::Pending,
            "armed" => SourceState::Armed,
            _ => return Err(unreadable("source state")),
        },
        version: count(parts.version)?,
        synced_at: parts.synced_at,
        outcome: parts
            .outcome
            .as_deref()
            .map(|outcome| SyncOutcome::parse(outcome).ok_or_else(|| unreadable("outcome")))
            .transpose()?,
        attempted_at: parts.attempted_at,
        pending_since: parts.pending_since,
    })
}

fn read_source(
    connection: &Connection,
    owner: &Owner,
    project: &ProjectId,
) -> Result<Option<SourceRow>, StoreError> {
    connection
        .query_row(
            &format!(
                "SELECT {SOURCE_COLUMNS} FROM project_sources \
                 WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4"
            ),
            params![
                owner.organization().as_str(),
                owner.subject().kind(),
                owner.subject().id(),
                project.as_str()
            ],
            source_row,
        )
        .optional()
        .map_err(failed)?
        .map(source_from)
        .transpose()
}

fn write_source(
    transaction: &Transaction<'_>,
    owner: &Owner,
    project: &ProjectId,
    kind: &SourceKind,
    state: SourceState,
    current: u64,
    at: i64,
) -> Result<SourceRow, StoreError> {
    let (kind_text, repo_id, repo_name, registration) = match kind {
        SourceKind::Nessa => ("nessa", None, None, None),
        SourceKind::Provider(id) => ("nessa", None, None, Some(id.to_string())),
        SourceKind::Github(github) => (
            "github",
            Some(int(github.repo_id)?),
            Some(github.name.to_string()),
            None,
        ),
    };
    let (state_text, pending_since) = match state {
        SourceState::Pending => ("pending", Some(at)),
        SourceState::Armed => ("armed", None),
    };
    let [organization, kind, id, project_id] = key(owner, project);
    transaction
        .execute(
            "INSERT INTO project_sources (organization_id, owner_kind, owner_id, project, kind, \
             state, repo_id, repo_name, source_version, pending_since, provider_registration) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) \
             ON CONFLICT (organization_id, owner_kind, owner_id, project) DO UPDATE SET \
             provider_registration = excluded.provider_registration, provider_checkpoint=NULL, \
             kind = excluded.kind, state = excluded.state, repo_id = excluded.repo_id, \
             repo_name = excluded.repo_name, source_version = excluded.source_version, \
             pending_since = excluded.pending_since, watermark = NULL, read_count = 0, \
             scan_on = 0, scan_since = NULL, scan_began = NULL, scan_offset = 0, \
             scan_floor = NULL, scan_last = NULL, synced_at = NULL, outcome = NULL, attempted_at = NULL, \
             swept_at = NULL, sweep_after = 0",
            params![
                organization,
                kind,
                id,
                project_id,
                kind_text,
                state_text,
                repo_id,
                repo_name,
                int(current + 1)?,
                pending_since,
                registration
            ],
        )
        .map_err(failed)?;
    read_source(transaction, owner, project)?.ok_or(StoreError::Unavailable)
}

fn key(owner: &Owner, project: &ProjectId) -> [String; 4] {
    [
        owner.organization().as_str().to_owned(),
        owner.subject().kind().to_owned(),
        owner.subject().id().to_owned(),
        project.as_str().to_owned(),
    ]
}

fn checkpoint(db: &Connection, binding: &Binding) -> Result<Checkpoint, StoreError> {
    let [org, kind, id, project] = key(&binding.owner, &binding.project);
    let saved: Option<String> = db.query_row(
        "SELECT provider_checkpoint FROM project_sources
         WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4
         AND source_version = ?5 AND provider_registration = ?6 AND state = 'armed' AND kind = 'nessa'",
        params![org, kind, id, project, int(binding.version)?, binding.registration.to_string()],
        |row| row.get(0),
    ).map_err(failed)?;
    match saved {
        Some(text) => serde_json::from_str(&text).map_err(|_| unreadable("provider checkpoint")),
        None => Ok(Checkpoint::default()),
    }
}

fn persist_page(
    tx: &Transaction<'_>,
    binding: &Binding,
    mut before: Checkpoint,
    page: ShareablePage,
) -> Result<(), StoreError> {
    let operation = page.operation.to_string();
    let credential = page.credential_id.clone();
    before.advance(page)?;
    let text = serde_json::to_string(&before).map_err(|_| StoreError::Unavailable)?;
    if text.len() > 1 << 20 {
        return Err(StoreError::Unavailable);
    }
    let [org, kind, id, project] = key(&binding.owner, &binding.project);
    let outcome = if before.more {
        SyncOutcome::Paging
    } else {
        SyncOutcome::Complete
    };
    let changed = tx
        .execute(
            "UPDATE project_sources SET provider_checkpoint = ?5, outcome = ?6
                 WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4",
            params![org, kind, id, project, text, outcome.as_str()],
        )
        .map_err(failed)?;
    if changed != 1 {
        return Err(StoreError::Unavailable);
    }
    tx.execute(
        "INSERT INTO provider_receipts
                 (operation, registration, source_version, revision, credential_id)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            operation,
            binding.registration.to_string(),
            int(binding.version)?,
            int(before.revision)?,
            credential
        ],
    )
    .map_err(failed)?;
    Ok(())
}

impl SourceStore for LocalIssueStore {
    fn checkpoint(&self, binding: Binding) -> IssueFuture<'_, Checkpoint> {
        self.run(move |db| checkpoint(db, &binding))
    }

    fn apply_page(
        &self,
        binding: Binding,
        before: Checkpoint,
        page: ShareablePage,
    ) -> IssueFuture<'_, ()> {
        self.run(move |db| {
            let tx = begin(db)?;
            if checkpoint(&tx, &binding)? != before {
                return Err(StoreError::Unavailable);
            }
            persist_page(&tx, &binding, before, page)?;
            tx.commit().map_err(failed)
        })
    }

    fn source(&self, owner: Owner, project: ProjectId) -> IssueFuture<'_, Option<SourceRow>> {
        self.run(move |connection| read_source(connection, &owner, &project))
    }

    fn put_source(
        &self,
        owner: Owner,
        project: ProjectId,
        kind: SourceKind,
        expected: Option<u64>,
        at: i64,
    ) -> IssueFuture<'_, Result<SourceRow, SourceStale>> {
        self.run(move |connection| {
            let transaction = begin(connection)?;
            let stored = read_source(&transaction, &owner, &project)?;
            let current = stored.as_ref().map_or(0, |row| row.version);
            let state = stored.as_ref().map_or(SourceState::Armed, |row| row.state);
            let provider = matches!(kind, SourceKind::Provider(_))
                || stored
                    .as_ref()
                    .is_some_and(|row| matches!(row.kind, SourceKind::Provider(_)));
            if (provider
                && (matches!(kind, SourceKind::Github(_))
                    || stored
                        .as_ref()
                        .is_some_and(|row| matches!(row.kind, SourceKind::Github(_)))))
                || expected.is_some_and(|expected| expected != current)
                || (provider && (expected.is_none() || state != SourceState::Armed))
            {
                return Ok(Err(SourceStale));
            }
            if let Some(row) = stored.filter(|row| row.kind == kind && row.state == state) {
                return Ok(Ok(row));
            }
            let row = write_source(&transaction, &owner, &project, &kind, state, current, at)?;
            transaction.commit().map_err(failed)?;
            Ok(Ok(row))
        })
    }

    fn put_pending(
        &self,
        owner: Owner,
        project: ProjectId,
        kind: SourceKind,
        at: i64,
    ) -> IssueFuture<'_, SourceRow> {
        self.run(move |connection| {
            let transaction = begin(connection)?;
            let stored = read_source(&transaction, &owner, &project)?;
            if let Some(row) = stored
                .as_ref()
                .filter(|row| row.state == SourceState::Armed || row.kind == kind)
            {
                return Ok(row.clone());
            }
            let current = stored.as_ref().map_or(0, |row| row.version);
            let row = write_source(
                &transaction,
                &owner,
                &project,
                &kind,
                SourceState::Pending,
                current,
                at,
            )?;
            transaction.commit().map_err(failed)?;
            Ok(row)
        })
    }

    fn arm(
        &self,
        owner: Owner,
        project: ProjectId,
        made: Option<SourceKind>,
        at: i64,
    ) -> IssueFuture<'_, Option<SourceRow>> {
        self.run(move |connection| {
            let transaction = begin(connection)?;
            let row = match (read_source(&transaction, &owner, &project)?, made) {
                (Some(row), Some(kind))
                    if row.state == SourceState::Pending && row.kind != kind =>
                {
                    Some(write_source(
                        &transaction,
                        &owner,
                        &project,
                        &kind,
                        SourceState::Armed,
                        row.version,
                        at,
                    )?)
                }
                (Some(row), _) if row.state == SourceState::Pending => {
                    let [organization, kind, id, project_id] = key(&owner, &project);
                    transaction
                        .execute(
                            "UPDATE project_sources SET state = 'armed', pending_since = NULL \
                             WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4",
                            params![organization, kind, id, project_id],
                        )
                        .map_err(failed)?;
                    read_source(&transaction, &owner, &project)?
                }
                (None, Some(kind)) => Some(write_source(
                    &transaction,
                    &owner,
                    &project,
                    &kind,
                    SourceState::Armed,
                    0,
                    at,
                )?),
                _ => None,
            };
            transaction.commit().map_err(failed)?;
            Ok(row)
        })
    }

    fn drop_pending(&self, owner: Owner, project: ProjectId) -> IssueFuture<'_, ()> {
        self.run(move |connection| {
            let [organization, kind, id, project_id] = key(&owner, &project);
            connection
                .execute(
                    "DELETE FROM project_sources WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 \
                     AND project = ?4 AND state = 'pending'",
                    params![organization, kind, id, project_id],
                )
                .map_err(failed)?;
            Ok(())
        })
    }

    fn sweep_pending(&self, before: i64) -> IssueFuture<'_, usize> {
        self.run(move |connection| {
            connection
                .execute(
                    "DELETE FROM project_sources WHERE state = 'pending' AND pending_since < ?1",
                    params![before],
                )
                .map_err(failed)
        })
    }

    fn armed_github(&self) -> IssueFuture<'_, Vec<(Owner, ProjectId, u64)>> {
        self.run(move |connection| {
            let mut statement = connection
                .prepare(
                    "SELECT organization_id, owner_kind, owner_id, project, repo_id FROM project_sources \
                     WHERE kind = 'github' AND state = 'armed' ORDER BY repo_id, project",
                )
                .map_err(failed)?;
            let rows = statement
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, i64>(4)?,
                    ))
                })
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            rows.into_iter()
                .map(|(organization, kind, id, project, repo_id)| {
                    Ok((
                        owner_from(&organization, &kind, &id)?,
                        ProjectId::new(&project).map_err(|_| unreadable("project"))?,
                        count(repo_id)?,
                    ))
                })
                .collect()
        })
    }
}

#[cfg(test)]
#[path = "../../tests/infrastructure/sources.rs"]
mod tests;
