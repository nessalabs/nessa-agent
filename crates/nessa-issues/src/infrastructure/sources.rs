//! Projects' issue sources and mirror links (`project_sources`,
//! `issue_links` in `issues.sql`). Every sync write checks, in its own
//! transaction, that the project still takes its issues from the armed
//! GitHub source at the version the run read; once that moved on, nothing
//! of the write is kept (`docs/state/services/gateway/issue-source-sync.md`).
use super::store::{begin, commit_in, failed, insert_issue, read_id, unreadable, LocalIssueStore};
use crate::application::{
    Fenced, GithubSource, IssueFuture, MirrorLink, NewIssue, Scan, Seeing, SourceKind, SourceRow,
    SourceStale, SourceState, SourceStore, StoreError, SyncOutcome,
};
use crate::domain::{
    Change, Entry, ExternalIssue, GithubRepo, Issue, LinkRole, Owner, ProjectId, Seen,
};
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_local_database::rusqlite::{params, Connection, OptionalExtension, Row, Transaction};

const SOURCE_COLUMNS: &str =
    "kind, state, repo_id, repo_name, source_version, watermark, read_count, \
     synced_at, outcome, attempted_at, swept_at, sweep_after, pending_since, \
     scan_on, scan_since, scan_began, scan_offset, scan_floor, scan_last";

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
        watermark: row.get(5)?,
        read: row.get(6)?,
        synced_at: row.get(7)?,
        outcome: row.get(8)?,
        attempted_at: row.get(9)?,
        swept_at: row.get(10)?,
        sweep_after: row.get(11)?,
        pending_since: row.get(12)?,
        scan_on: row.get(13)?,
        scan_since: row.get(14)?,
        scan_began: row.get(15)?,
        scan_offset: row.get(16)?,
        scan_floor: row.get(17)?,
        scan_last: row.get(18)?,
    })
}

struct SourceParts {
    kind: String,
    state: String,
    repo_id: Option<i64>,
    repo_name: Option<String>,
    version: i64,
    watermark: Option<i64>,
    read: i64,
    synced_at: Option<i64>,
    outcome: Option<String>,
    attempted_at: Option<i64>,
    swept_at: Option<i64>,
    sweep_after: i64,
    pending_since: Option<i64>,
    scan_on: i64,
    scan_since: Option<i64>,
    scan_began: Option<i64>,
    scan_offset: i64,
    scan_floor: Option<i64>,
    scan_last: Option<i64>,
}

fn source_from(parts: SourceParts) -> Result<SourceRow, StoreError> {
    let kind = match (parts.kind.as_str(), parts.repo_id, parts.repo_name) {
        ("nessa", _, _) => SourceKind::Nessa,
        ("github", Some(id), Some(name)) => SourceKind::Github(GithubSource {
            repo_id: count(id)?,
            name: GithubRepo::parse(&name).map_err(|_| unreadable("repository"))?,
        }),
        _ => return Err(unreadable("source kind")),
    };
    Ok(SourceRow {
        kind,
        state: match parts.state.as_str() {
            "pending" => SourceState::Pending,
            "armed" => SourceState::Armed,
            _ => return Err(unreadable("source state")),
        },
        version: count(parts.version)?,
        watermark: parts.watermark,
        read: count(parts.read)?,
        synced_at: parts.synced_at,
        outcome: parts
            .outcome
            .as_deref()
            .map(|outcome| SyncOutcome::parse(outcome).ok_or_else(|| unreadable("outcome")))
            .transpose()?,
        attempted_at: parts.attempted_at,
        swept_at: parts.swept_at,
        sweep_after: count(parts.sweep_after)?,
        pending_since: parts.pending_since,
        scan: match (parts.scan_on, parts.scan_began) {
            (0, _) => None,
            (_, Some(began)) => Some(Scan {
                since: parts.scan_since,
                began,
                offset: u32::try_from(parts.scan_offset).map_err(|_| unreadable("scan offset"))?,
                last: parts
                    .scan_last
                    .map(|last| u64::try_from(last).map_err(|_| unreadable("scan last")))
                    .transpose()?,
                floor: parts.scan_floor,
            }),
            _ => return Err(unreadable("scan")),
        },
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
                 WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3"
            ),
            params![
                owner.organization().as_str(),
                owner.principal().as_str(),
                project.as_str()
            ],
            source_row,
        )
        .optional()
        .map_err(failed)?
        .map(source_from)
        .transpose()
}

/// Whether the project still takes its issues from an armed GitHub source
/// at `version`, read in the transaction that writes.
fn fence(
    transaction: &Transaction<'_>,
    owner: &Owner,
    project: &ProjectId,
    version: u64,
) -> Result<bool, StoreError> {
    transaction
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM project_sources \
             WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3 \
             AND kind = 'github' AND state = 'armed' AND source_version = ?4)",
            params![
                owner.organization().as_str(),
                owner.principal().as_str(),
                project.as_str(),
                int(version)?
            ],
            |row| row.get(0),
        )
        .map_err(failed)
}

/// Open a mirror's link, naming its outside issue as `reference`.
fn open_link(
    transaction: &Transaction<'_>,
    owner: &Owner,
    project: &ProjectId,
    issue: &str,
    reference: &str,
    seeing: &Seeing,
) -> Result<usize, StoreError> {
    transaction
        .execute(
            "INSERT INTO issue_links (organization_id, owner_id, project, repo_id, number, issue, \
             role, seen, seen_updated_at, body_hash, reference) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                owner.organization().as_str(),
                owner.principal().as_str(),
                project.as_str(),
                int(seeing.repo_id)?,
                int(seeing.number)?,
                issue,
                LinkRole::Mirror.as_str(),
                seeing.seen.as_str(),
                seeing.updated_at,
                seeing.body_hash,
                reference,
            ],
        )
        .map_err(failed)
}

/// What the sync saw of a mirror's outside issue, on its link.
fn record_seen(
    transaction: &Transaction<'_>,
    owner: &Owner,
    project: &ProjectId,
    issue: &str,
    seeing: &Seeing,
) -> Result<usize, StoreError> {
    transaction
        .execute(
            "UPDATE issue_links SET seen = ?7, seen_updated_at = ?8, body_hash = ?9 \
             WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3 \
             AND repo_id = ?4 AND number = ?5 AND issue = ?6 AND role = 'mirror'",
            params![
                owner.organization().as_str(),
                owner.principal().as_str(),
                project.as_str(),
                int(seeing.repo_id)?,
                int(seeing.number)?,
                issue,
                seeing.seen.as_str(),
                seeing.updated_at,
                seeing.body_hash,
            ],
        )
        .map_err(failed)
}

fn mirror_link(
    connection: &Connection,
    owner: &Owner,
    project: &ProjectId,
    repo_id: u64,
    number: u64,
) -> Result<Option<MirrorLink>, StoreError> {
    let row: Option<(String, String, i64, String)> = connection
        .query_row(
            "SELECT issue, seen, seen_updated_at, body_hash FROM issue_links \
             WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3 \
             AND repo_id = ?4 AND number = ?5 AND role = 'mirror'",
            params![
                owner.organization().as_str(),
                owner.principal().as_str(),
                project.as_str(),
                int(repo_id)?,
                int(number)?
            ],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()
        .map_err(failed)?;
    row.map(|(issue, seen, seen_updated_at, body_hash)| {
        Ok(MirrorLink {
            issue: crate::domain::IssueId::new(&issue).map_err(|_| unreadable("link issue"))?,
            seen: Seen::parse(&seen).ok_or_else(|| unreadable("seen"))?,
            seen_updated_at,
            body_hash,
        })
    })
    .transpose()
}

/// One fenced write: refused whole once the source moved on.
fn fenced<T>(
    connection: &mut Connection,
    owner: &Owner,
    project: &ProjectId,
    version: u64,
    write: impl FnOnce(&Transaction<'_>) -> Result<Result<T, Fenced>, StoreError>,
) -> Result<Result<T, Fenced>, StoreError> {
    let transaction = begin(connection)?;
    if !fence(&transaction, owner, project, version)? {
        return Ok(Err(Fenced::SourceMoved));
    }
    let written = write(&transaction)?;
    if written.is_ok() {
        transaction.commit().map_err(failed)?;
    }
    Ok(written)
}

/// Store `kind` as the project's source in `state`, the version moved on
/// from `current`, every sync field started over.
fn write_source(
    transaction: &Transaction<'_>,
    owner: &Owner,
    project: &ProjectId,
    kind: &SourceKind,
    state: SourceState,
    current: u64,
    at: i64,
) -> Result<SourceRow, StoreError> {
    let (kind_text, repo_id, repo_name) = match kind {
        SourceKind::Nessa => ("nessa", None, None),
        SourceKind::Github(github) => (
            "github",
            Some(int(github.repo_id)?),
            Some(github.name.to_string()),
        ),
    };
    let (state_text, pending_since) = match state {
        SourceState::Pending => ("pending", Some(at)),
        SourceState::Armed => ("armed", None),
    };
    let [organization, principal, project_id] = key(owner, project);
    transaction
        .execute(
            "INSERT INTO project_sources (organization_id, owner_id, project, kind, state, \
             repo_id, repo_name, source_version, pending_since) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) \
             ON CONFLICT (organization_id, owner_id, project) DO UPDATE SET \
             kind = excluded.kind, state = excluded.state, repo_id = excluded.repo_id, \
             repo_name = excluded.repo_name, source_version = excluded.source_version, \
             pending_since = excluded.pending_since, watermark = NULL, read_count = 0, \
             scan_on = 0, scan_since = NULL, scan_began = NULL, scan_offset = 0, \
             scan_floor = NULL, scan_last = NULL, synced_at = NULL, outcome = NULL, attempted_at = NULL, \
             swept_at = NULL, sweep_after = 0",
            params![
                organization,
                principal,
                project_id,
                kind_text,
                state_text,
                repo_id,
                repo_name,
                int(current + 1)?,
                pending_since
            ],
        )
        .map_err(failed)?;
    read_source(transaction, owner, project)?.ok_or(StoreError::Unavailable)
}

fn key(owner: &Owner, project: &ProjectId) -> [String; 3] {
    [
        owner.organization().as_str().to_owned(),
        owner.principal().as_str().to_owned(),
        project.as_str().to_owned(),
    ]
}

impl SourceStore for LocalIssueStore {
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
            // Whether the project is made yet is the store's own fact,
            // read here, never an earlier look passed in.
            let state = stored.as_ref().map_or(SourceState::Armed, |row| row.state);
            if expected.is_some_and(|expected| expected != current) {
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
                // Another create under the request, refused, put its own
                // source in place: the one that made the project decides.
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
                    let [organization, principal, project_id] = key(&owner, &project);
                    transaction
                        .execute(
                            "UPDATE project_sources SET state = 'armed', pending_since = NULL \
                             WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3",
                            params![organization, principal, project_id],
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
            let [organization, principal, project_id] = key(&owner, &project);
            connection
                .execute(
                    "DELETE FROM project_sources WHERE organization_id = ?1 AND owner_id = ?2 \
                     AND project = ?3 AND state = 'pending'",
                    params![organization, principal, project_id],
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
                    "SELECT organization_id, owner_id, project, repo_id FROM project_sources \
                     WHERE kind = 'github' AND state = 'armed' ORDER BY repo_id, project",
                )
                .map_err(failed)?;
            let rows = statement
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, i64>(3)?,
                    ))
                })
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            rows.into_iter()
                .map(|(organization, principal, project, repo_id)| {
                    Ok((
                        Owner::new(
                            OrganizationId::new(organization).map_err(|_| unreadable("owner"))?,
                            PrincipalId::new(principal).map_err(|_| unreadable("owner"))?,
                        ),
                        ProjectId::new(&project).map_err(|_| unreadable("project"))?,
                        count(repo_id)?,
                    ))
                })
                .collect()
        })
    }

    fn mirror(
        &self,
        owner: Owner,
        project: ProjectId,
        repo_id: u64,
        number: u64,
    ) -> IssueFuture<'_, Option<MirrorLink>> {
        self.run(move |connection| mirror_link(connection, &owner, &project, repo_id, number))
    }

    fn open_mirror(
        &self,
        owner: Owner,
        project: ProjectId,
        version: u64,
        new: NewIssue,
        seeing: Seeing,
    ) -> IssueFuture<'_, Result<Issue, Fenced>> {
        self.run(move |connection| {
            fenced(connection, &owner, &project, version, |transaction| {
                if mirror_link(transaction, &owner, &project, seeing.repo_id, seeing.number)?
                    .is_some()
                {
                    return Ok(Err(Fenced::Taken));
                }
                let Some(reference) = new.issue.mirror_of.as_ref().map(ExternalIssue::reference)
                else {
                    return Ok(Err(Fenced::Stale));
                };
                let id = match insert_issue(transaction, &owner, new)? {
                    Ok(issue) => issue.id,
                    Err(_) => return Ok(Err(Fenced::Stale)),
                };
                open_link(
                    transaction,
                    &owner,
                    &project,
                    id.as_str(),
                    &reference,
                    &seeing,
                )?;
                // Read again: the link just written makes it a mirror.
                read_id(transaction, &owner, &id)?
                    .map(Ok)
                    .ok_or(StoreError::Unavailable)
            })
        })
    }

    fn follow(
        &self,
        owner: Owner,
        project: ProjectId,
        version: u64,
        change: Option<(u64, Change, Vec<Entry>)>,
        seeing: Seeing,
    ) -> IssueFuture<'_, Result<Option<Issue>, Fenced>> {
        self.run(move |connection| {
            fenced(connection, &owner, &project, version, |transaction| {
                let Some(link) =
                    mirror_link(transaction, &owner, &project, seeing.repo_id, seeing.number)?
                else {
                    return Ok(Err(Fenced::Stale));
                };
                let committed = match change {
                    None => None,
                    Some((base, change, entries)) => {
                        if change.issue.id != link.issue {
                            return Ok(Err(Fenced::Stale));
                        }
                        match commit_in(transaction, &owner, base, change, entries)? {
                            Ok(issue) => Some(issue),
                            Err(_) => return Ok(Err(Fenced::Stale)),
                        }
                    }
                };
                record_seen(transaction, &owner, &project, link.issue.as_str(), &seeing)?;
                Ok(Ok(committed))
            })
        })
    }

    fn advance(
        &self,
        owner: Owner,
        project: ProjectId,
        version: u64,
        watermark: Option<i64>,
        scan: Option<Scan>,
        read: u64,
    ) -> IssueFuture<'_, Result<(), Fenced>> {
        self.run(move |connection| {
            fenced(connection, &owner, &project, version, |transaction| {
                let [organization, principal, project_id] = key(&owner, &project);
                transaction
                    .execute(
                        "UPDATE project_sources SET watermark = ?4, read_count = ?5, \
                         scan_on = ?6, scan_since = ?7, scan_began = ?8, scan_offset = ?9, \
                         scan_floor = ?10, scan_last = ?11 \
                         WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3",
                        params![
                            organization,
                            principal,
                            project_id,
                            watermark,
                            int(read)?,
                            i64::from(scan.is_some()),
                            scan.and_then(|scan| scan.since),
                            scan.map(|scan| scan.began),
                            scan.map_or(0, |scan| i64::from(scan.offset)),
                            scan.and_then(|scan| scan.floor),
                            scan.and_then(|scan| scan.last).map(int).transpose()?
                        ],
                    )
                    .map_err(failed)?;
                Ok(Ok(()))
            })
        })
    }

    fn finish(
        &self,
        owner: Owner,
        project: ProjectId,
        version: u64,
        outcome: SyncOutcome,
        at: i64,
        synced: bool,
    ) -> IssueFuture<'_, Result<(), Fenced>> {
        self.run(move |connection| {
            fenced(connection, &owner, &project, version, |transaction| {
                let [organization, principal, project_id] = key(&owner, &project);
                transaction
                    .execute(
                        "UPDATE project_sources SET outcome = ?4, attempted_at = ?5, \
                         synced_at = CASE WHEN ?6 THEN ?5 ELSE synced_at END \
                         WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3",
                        params![
                            organization,
                            principal,
                            project_id,
                            outcome.as_str(),
                            at,
                            synced
                        ],
                    )
                    .map_err(failed)?;
                Ok(Ok(()))
            })
        })
    }

    fn rename(
        &self,
        owner: Owner,
        project: ProjectId,
        version: u64,
        name: GithubRepo,
    ) -> IssueFuture<'_, Result<(), Fenced>> {
        self.run(move |connection| {
            fenced(connection, &owner, &project, version, |transaction| {
                let [organization, principal, project_id] = key(&owner, &project);
                transaction
                    .execute(
                        "UPDATE project_sources SET repo_name = ?4 \
                         WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3",
                        params![organization, principal, project_id, name.to_string()],
                    )
                    .map_err(failed)?;
                Ok(Ok(()))
            })
        })
    }

    fn sweep_page(
        &self,
        owner: Owner,
        project: ProjectId,
        repo_id: u64,
        after: u64,
        limit: usize,
    ) -> IssueFuture<'_, Vec<(u64, Issue)>> {
        self.run(move |connection| {
            let mut statement = connection
                .prepare(
                    "SELECT l.number, l.issue FROM issue_links l JOIN issues i ON i.id = l.issue \
                     WHERE l.organization_id = ?1 AND l.owner_id = ?2 AND l.project = ?3 \
                     AND l.repo_id = ?4 AND l.role = 'mirror' AND l.seen != 'gone' \
                     AND l.number > ?5 AND i.status NOT IN ('done', 'canceled') \
                     ORDER BY l.number LIMIT ?6",
                )
                .map_err(failed)?;
            let [organization, principal, project_id] = key(&owner, &project);
            let rows = statement
                .query_map(
                    params![
                        organization,
                        principal,
                        project_id,
                        int(repo_id)?,
                        int(after)?,
                        i64::try_from(limit).unwrap_or(i64::MAX)
                    ],
                    |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
                )
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            drop(statement);
            let mut page = Vec::with_capacity(rows.len());
            for (number, id) in rows {
                let id = crate::domain::IssueId::new(&id).map_err(|_| unreadable("link issue"))?;
                if let Some(issue) = read_id(connection, &owner, &id)? {
                    page.push((count(number)?, issue));
                }
            }
            Ok(page)
        })
    }

    fn swept(
        &self,
        owner: Owner,
        project: ProjectId,
        version: u64,
        at: i64,
        after: u64,
    ) -> IssueFuture<'_, Result<(), Fenced>> {
        self.run(move |connection| {
            fenced(connection, &owner, &project, version, |transaction| {
                let [organization, principal, project_id] = key(&owner, &project);
                transaction
                    .execute(
                        "UPDATE project_sources SET swept_at = ?4, sweep_after = ?5 \
                         WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3",
                        params![organization, principal, project_id, at, int(after)?],
                    )
                    .map_err(failed)?;
                Ok(Ok(()))
            })
        })
    }
}

#[cfg(test)]
#[path = "../../tests/infrastructure/sources.rs"]
mod tests;
