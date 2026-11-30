//! Projects' issue sources and mirror links (`project_sources`,
//! `issue_links` in `issues.sql`). Every sync write checks, in its own
//! transaction, that the project still takes its issues from the armed
//! GitHub source at the version the run read; once that moved on, nothing
//! of the write is kept (`docs/state/services/gateway/issue-source-sync.md`).
use super::store::{begin, commit_in, failed, insert_issue, read_id, unreadable, LocalIssueStore};
use crate::application::{
    Fenced, GithubSource, IssueFuture, MirrorLink, NewIssue, Seeing, SourceKind, SourceRow,
    SourceStale, SourceState, SourceStore, StoreError, SyncOutcome,
};
use crate::domain::{Change, Entry, GithubRepo, Issue, LinkRole, Owner, ProjectId, Seen};
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_local_database::rusqlite::{params, Connection, OptionalExtension, Row, Transaction};

const SOURCE_COLUMNS: &str =
    "kind, state, repo_id, repo_name, source_version, cursor, read_count, \
     synced_at, outcome, attempted_at, swept_at, sweep_after, pending_since, next_page";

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
        cursor: row.get(5)?,
        read: row.get(6)?,
        synced_at: row.get(7)?,
        outcome: row.get(8)?,
        attempted_at: row.get(9)?,
        swept_at: row.get(10)?,
        sweep_after: row.get(11)?,
        pending_since: row.get(12)?,
        next_page: row.get(13)?,
    })
}

struct SourceParts {
    kind: String,
    state: String,
    repo_id: Option<i64>,
    repo_name: Option<String>,
    version: i64,
    cursor: Option<i64>,
    read: i64,
    synced_at: Option<i64>,
    outcome: Option<String>,
    attempted_at: Option<i64>,
    swept_at: Option<i64>,
    sweep_after: i64,
    pending_since: Option<i64>,
    next_page: i64,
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
        cursor: parts.cursor,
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
        next_page: u32::try_from(parts.next_page)
            .ok()
            .filter(|page| *page >= 1)
            .ok_or_else(|| unreadable("next page"))?,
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

fn write_link(
    transaction: &Transaction<'_>,
    owner: &Owner,
    project: &ProjectId,
    issue: &str,
    seeing: &Seeing,
) -> Result<usize, StoreError> {
    transaction
        .execute(
            "INSERT INTO issue_links (organization_id, owner_id, project, repo_id, number, issue, \
             role, seen, seen_updated_at, body_hash) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) \
             ON CONFLICT (organization_id, owner_id, project, repo_id, number) WHERE role = 'mirror' \
             DO UPDATE SET seen = excluded.seen, seen_updated_at = excluded.seen_updated_at, \
             body_hash = excluded.body_hash WHERE issue_links.issue = excluded.issue",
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
        state: SourceState,
        expected: Option<u64>,
        at: i64,
    ) -> IssueFuture<'_, Result<SourceRow, SourceStale>> {
        self.run(move |connection| {
            let transaction = begin(connection)?;
            let stored = read_source(&transaction, &owner, &project)?;
            let current = stored.as_ref().map_or(0, |row| row.version);
            if expected.is_some_and(|expected| expected != current) {
                return Ok(Err(SourceStale));
            }
            if let Some(row) = stored.filter(|row| row.kind == kind && row.state == state) {
                return Ok(Ok(row));
            }
            let (kind_text, repo_id, repo_name) = match &kind {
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
            let [organization, principal, project_id] = key(&owner, &project);
            transaction
                .execute(
                    "INSERT INTO project_sources (organization_id, owner_id, project, kind, state, \
                     repo_id, repo_name, source_version, pending_since) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) \
                     ON CONFLICT (organization_id, owner_id, project) DO UPDATE SET \
                     kind = excluded.kind, state = excluded.state, repo_id = excluded.repo_id, \
                     repo_name = excluded.repo_name, source_version = excluded.source_version, \
                     pending_since = excluded.pending_since, cursor = NULL, read_count = 0, next_page = 1, \
                     synced_at = NULL, outcome = NULL, attempted_at = NULL, swept_at = NULL, \
                     sweep_after = 0",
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
            let row =
                read_source(&transaction, &owner, &project)?.ok_or(StoreError::Unavailable)?;
            transaction.commit().map_err(failed)?;
            Ok(Ok(row))
        })
    }

    fn arm(&self, owner: Owner, project: ProjectId) -> IssueFuture<'_, Option<SourceRow>> {
        self.run(move |connection| {
            let [organization, principal, project_id] = key(&owner, &project);
            let armed = connection
                .execute(
                    "UPDATE project_sources SET state = 'armed', pending_since = NULL \
                     WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3 \
                     AND state = 'pending'",
                    params![organization, principal, project_id],
                )
                .map_err(failed)?;
            if armed == 0 {
                return Ok(None);
            }
            read_source(connection, &owner, &project)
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
                let issue = match insert_issue(transaction, &owner, new)? {
                    Ok(issue) => issue,
                    Err(_) => return Ok(Err(Fenced::Stale)),
                };
                write_link(transaction, &owner, &project, issue.id.as_str(), &seeing)?;
                Ok(Ok(issue))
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
                write_link(transaction, &owner, &project, link.issue.as_str(), &seeing)?;
                Ok(Ok(committed))
            })
        })
    }

    fn advance(
        &self,
        owner: Owner,
        project: ProjectId,
        version: u64,
        cursor: Option<i64>,
        read: u64,
        next_page: u32,
    ) -> IssueFuture<'_, Result<(), Fenced>> {
        self.run(move |connection| {
            fenced(connection, &owner, &project, version, |transaction| {
                let [organization, principal, project_id] = key(&owner, &project);
                transaction
                    .execute(
                        "UPDATE project_sources SET cursor = ?4, read_count = ?5, next_page = ?6 \
                         WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3",
                        params![
                            organization,
                            principal,
                            project_id,
                            cursor,
                            int(read)?,
                            next_page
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
