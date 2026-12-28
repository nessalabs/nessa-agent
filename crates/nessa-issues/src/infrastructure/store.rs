use crate::application::{
    github_reference, Appender, CommitRefusal, Decided, DecisionRecord, IssueActivity, IssueCursor,
    IssueFilter, IssueFuture, IssuePage, IssueStore, NewIssue, NumberPage, OldClosed, Opening,
    PolicyAnswer, PolicyUnavailable, ProjectCount, StoreError, ThreadAction, ThreadFacts,
    GITHUB_REGISTRATION,
};
use crate::domain::{
    Actor, AskedFor, Assignment, AssignmentId, AssignmentRecord, Change, CommentBody, DecisionRef,
    Description, EndReason, Entry, EntryId, EntryKind, ExternalIssue, ExternalSource, Intent,
    Issue, IssueEvent, IssueId, IssueNumber, Label, Labels, OpenedValues, Priority, ProjectId,
    Role, Status, Tally, ThreadId, Title,
};
use nessa_auth_ports::domain::{OrganizationId, Owner, OwnerRef, PrincipalId};
use nessa_data::local::{
    rusqlite::{params, Connection, OptionalExtension, Row, Transaction, TransactionBehavior},
    OpenError, Schema, Upgrade,
};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

const DEFINITION: &str = concat!(
    include_str!("issues.sql"),
    include_str!("issues_from_4.sql"),
    include_str!("issues_from_5.sql"),
    include_str!("issues_from_6.sql"),
    include_str!("issues_from_7.sql"),
    include_str!("issues_from_8.sql"),
    include_str!("issues_from_9.sql")
);
const UPGRADES: [Upgrade; 6] = [
    Upgrade::new(
        4,
        concat!(
            include_str!("issues_from_4.sql"),
            "PRAGMA user_version = 5;"
        ),
    ),
    Upgrade::new(
        5,
        concat!(
            include_str!("issues_from_5.sql"),
            "PRAGMA user_version = 6;"
        ),
    ),
    Upgrade::new(
        6,
        concat!(
            include_str!("issues_from_6.sql"),
            "PRAGMA user_version = 7;"
        ),
    ),
    Upgrade::new(
        7,
        concat!(
            include_str!("issues_from_7.sql"),
            "PRAGMA user_version = 8;"
        ),
    ),
    Upgrade::new(
        8,
        concat!(
            include_str!("issues_from_8.sql"),
            "PRAGMA user_version = 9;"
        ),
    ),
    Upgrade::new(9, include_str!("issues_from_9.sql")),
];
const COLUMNS: [&str; 20] = [
    "id",
    "number",
    "project",
    "title",
    "description",
    "status",
    "priority",
    "labels",
    "parent",
    "external",
    "created_by_kind",
    "created_by",
    "created_at",
    "updated_at",
    "version",
    "change_seq",
    "description_source_bytes",
    "entry_count",
    "last_entry_at",
    "created_by_app",
];
use nessa_issues_core::tree::WALK_LIMIT;
use nessa_types::app_identity::ExtensionAppId;

fn columns(alias: &str) -> String {
    COLUMNS
        .iter()
        .map(|column| {
            if alias.is_empty() {
                (*column).to_owned()
            } else {
                format!("{alias}.{column}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub struct LocalIssueStore {
    connection: Arc<Mutex<Connection>>,
}

impl LocalIssueStore {
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        let connection = nessa_data::local::open(path, &schema()?)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    pub fn open_or_reset(path: &Path) -> Result<(Self, bool), OpenError> {
        match Self::open(path) {
            Err(OpenError::Version { found, .. }) if schema()?.starts_again(found) => {
                reset(path).map_err(OpenError::File)?;
                Ok((Self::open(path)?, true))
            }
            opened => opened.map(|store| (store, false)),
        }
    }

    pub fn renew_incarnation(path: &Path) -> Result<(), OpenError> {
        let store = Self::open(path)?;
        let connection = store
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        connection
            .execute(
                "UPDATE store_meta SET value = lower(hex(randomblob(16))) WHERE key = 'incarnation'",
                [],
            )
            .map_err(|error| OpenError::File(std::io::Error::other(error)))?;
        Ok(())
    }

    pub(crate) fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Connection) -> Result<T, StoreError> + Send + 'static,
    ) -> IssueFuture<'_, T> {
        let connection = self.connection.clone();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || {
                let mut connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
                work(&mut connection)
            })
            .await
            .map_err(|_| StoreError::Unavailable)?
        })
    }

    fn write<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Transaction<'_>) -> Result<Result<T, CommitRefusal>, StoreError>
            + Send
            + 'static,
    ) -> IssueFuture<'_, Result<T, CommitRefusal>> {
        self.run(move |connection| {
            let transaction = begin(connection)?;
            let answer = work(&transaction)?;
            if answer.is_ok() {
                transaction.commit().map_err(failed)?;
            }
            Ok(answer)
        })
    }
}

impl LocalIssueStore {
    pub fn holds_project(&self, owner: &Owner, project: &str) -> Result<bool, StoreError> {
        let (organization, kind, id) = owner_values(owner);
        let connection = self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        connection
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM issues \
                   WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 \
                   AND project = ?4) \
                 OR EXISTS (SELECT 1 FROM project_sources \
                   WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 \
                   AND project = ?4)",
                params![organization, kind, id, project],
                |row| row.get(0),
            )
            .map_err(failed)
    }

    pub fn lead_thread_for_github_ref(
        &self,
        organization_id: &str,
        principal_id: &str,
        repository: &str,
        number: u64,
    ) -> Result<Option<String>, StoreError> {
        let expected_ref = format!("{repository}#{number}");
        let connection = self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut statement = connection
            .prepare(
                "SELECT i.external, a.thread \
                   FROM issues i \
                   JOIN assignments a ON a.issue = i.id \
                  WHERE i.organization_id = ?1 \
                    AND i.owner_kind = 'person' \
                    AND i.owner_id = ?2 \
                    AND a.role = 'lead' \
                    AND a.ended_at IS NULL \
                  ORDER BY a.started_at DESC, a.assignment_id DESC",
            )
            .map_err(failed)?;
        let rows = statement
            .query_map(params![organization_id, principal_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(failed)?;
        for row in rows {
            let (external_json, thread) = row.map_err(failed)?;
            let Ok(links) = serde_json::from_str::<Vec<serde_json::Value>>(&external_json) else {
                continue;
            };
            let matched = links.iter().any(|link| {
                let source = link
                    .get("source")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("");
                let reference = link
                    .get("reference")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("");
                source.eq_ignore_ascii_case("github")
                    && reference.eq_ignore_ascii_case(&expected_ref)
            });
            if matched {
                return Ok(Some(thread));
            }
        }
        connection
            .query_row(
                "SELECT a.thread FROM provider_links l \
                   JOIN issues i ON i.id = l.issue \
                   JOIN assignments a ON a.issue = i.id \
                  WHERE l.organization_id = ?1 AND l.owner_kind = 'person' AND l.owner_id = ?2 \
                    AND l.registration = ?3 AND l.shared = 1 \
                    AND json_extract(l.native, '$.number') = ?4 \
                    AND lower(json_extract(l.native, '$.repository')) = lower(?5) \
                    AND a.role = 'lead' AND a.ended_at IS NULL \
                  ORDER BY a.started_at DESC, a.assignment_id DESC LIMIT 1",
                params![
                    organization_id,
                    principal_id,
                    GITHUB_REGISTRATION,
                    i64::try_from(number).map_err(|_| StoreError::Unavailable)?,
                    repository
                ],
                |row| row.get(0),
            )
            .optional()
            .map_err(failed)
    }
}

impl nessa_auth_ports::application::group_admin::GroupResources for LocalIssueStore {
    fn keeps(
        &self,
        owner: &Owner,
    ) -> Result<
        Option<nessa_auth_ports::domain::GroupRefusal>,
        nessa_auth_ports::application::ports::AccessError,
    > {
        let (organization, kind, id) = owner_values(owner);
        let connection = self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        connection
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM issues \
                   WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3) \
                 OR EXISTS (SELECT 1 FROM project_sources \
                   WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3)",
                params![organization, kind, id],
                |row| row.get::<_, bool>(0),
            )
            .map(|owns| owns.then_some(nessa_auth_ports::domain::GroupRefusal::OwnsResources))
            .map_err(|_| nessa_auth_ports::application::ports::AccessError::Unavailable)
    }
}

pub(crate) fn begin(connection: &mut Connection) -> Result<Transaction<'_>, StoreError> {
    connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(failed)
}

pub(crate) fn failed(error: nessa_data::local::rusqlite::Error) -> StoreError {
    tracing::warn!(%error, "the issue store did not answer");
    StoreError::Unavailable
}

pub(crate) fn unreadable(what: &str) -> StoreError {
    tracing::warn!(what, "a stored issue does not read back");
    StoreError::Unavailable
}

fn int(value: u64) -> Result<i64, StoreError> {
    i64::try_from(value).map_err(|_| StoreError::Unavailable)
}

fn actor_parts(actor: &Actor) -> (&'static str, &str) {
    match actor {
        Actor::Person(person) | Actor::App { person, .. } => ("person", person.as_str()),
        Actor::Thread(thread) => ("thread", thread.as_str()),
        Actor::Tracker(source) => ("tracker", source.as_str()),
    }
}

fn actor_app(actor: &Actor) -> Option<&str> {
    match actor {
        Actor::App { app, .. } => Some(app.as_str()),
        Actor::Person(_) | Actor::Thread(_) | Actor::Tracker(_) => None,
    }
}

fn actor_via(kind: &str, id: &str, app: Option<&str>) -> Result<Actor, StoreError> {
    match (actor(kind, id)?, app) {
        (found, None) => Ok(found),
        (Actor::Person(person), Some(app)) => ExtensionAppId::new(app)
            .map(|app| Actor::App { app, person })
            .map_err(|_| unreadable("author app")),
        (_, Some(_)) => Err(unreadable("author app")),
    }
}

fn actor(kind: &str, id: &str) -> Result<Actor, StoreError> {
    match kind {
        "person" => PrincipalId::new(id)
            .map(Actor::Person)
            .map_err(|_| unreadable("author")),
        "thread" => ThreadId::new(id)
            .map(Actor::Thread)
            .map_err(|_| unreadable("author")),
        "tracker" => ExternalSource::parse(id)
            .map(Actor::Tracker)
            .ok_or_else(|| unreadable("author")),
        _ => Err(unreadable("author kind")),
    }
}

fn external_values(external: &[ExternalIssue]) -> Value {
    Value::Array(
        external
            .iter()
            .map(|link| json!({"source": link.source().as_str(), "reference": link.reference()}))
            .collect(),
    )
}

fn persisted_external(issue: &Issue) -> Value {
    let own = issue
        .mirror_of
        .as_ref()
        .filter(|own| matches!(own, ExternalIssue::Github(_)));
    let kept: Vec<ExternalIssue> = issue
        .external
        .iter()
        .filter(|link| Some(*link) != own)
        .cloned()
        .collect();
    external_values(&kept)
}

fn external_from(value: &Value) -> Option<Vec<ExternalIssue>> {
    let links = value.as_array()?;
    if links.len() > Issue::MAX_EXTERNAL {
        return None;
    }
    links
        .iter()
        .map(|link| {
            ExternalIssue::parse(link["source"].as_str()?, link["reference"].as_str()?).ok()
        })
        .collect()
}

fn labels_json(labels: &Labels) -> String {
    label_values(labels).to_string()
}

struct Stored {
    id: String,
    number: i64,
    project: String,
    title: String,
    description: String,
    status: String,
    priority: String,
    labels: String,
    parent: Option<String>,
    external: String,
    created_by_kind: String,
    created_by: String,
    created_at: i64,
    updated_at: i64,
    version: i64,
    change_seq: i64,
    description_source_bytes: Option<i64>,
    entry_count: i64,
    last_entry_at: i64,
    created_by_app: Option<String>,
}

fn stored_at(row: &Row<'_>, at: usize) -> nessa_data::local::rusqlite::Result<Stored> {
    Ok(Stored {
        id: row.get(at)?,
        number: row.get(at + 1)?,
        project: row.get(at + 2)?,
        title: row.get(at + 3)?,
        description: row.get(at + 4)?,
        status: row.get(at + 5)?,
        priority: row.get(at + 6)?,
        labels: row.get(at + 7)?,
        parent: row.get(at + 8)?,
        external: row.get(at + 9)?,
        created_by_kind: row.get(at + 10)?,
        created_by: row.get(at + 11)?,
        created_at: row.get(at + 12)?,
        updated_at: row.get(at + 13)?,
        version: row.get(at + 14)?,
        change_seq: row.get(at + 15)?,
        description_source_bytes: row.get(at + 16)?,
        entry_count: row.get(at + 17)?,
        last_entry_at: row.get(at + 18)?,
        created_by_app: row.get(at + 19)?,
    })
}

fn stored(row: &Row<'_>) -> nessa_data::local::rusqlite::Result<Stored> {
    stored_at(row, 0)
}

fn issue(connection: &Connection, row: Stored) -> Result<Issue, StoreError> {
    let bad = |_| unreadable(&row.id);
    let labels: Vec<String> =
        serde_json::from_str(&row.labels).map_err(|_| unreadable("labels"))?;
    let labels = Labels::new(
        labels
            .iter()
            .map(|label| Label::new(label))
            .collect::<Result<_, _>>()
            .map_err(bad)?,
    )
    .map_err(bad)?;
    let external: Value =
        serde_json::from_str(&row.external).map_err(|_| unreadable("external"))?;
    let mut external = external_from(&external).ok_or_else(|| unreadable("external"))?;
    let mut statement = connection
        .prepare(
            "SELECT assignment_id, thread, role, started_at FROM assignments \
             WHERE issue = ?1 AND ended_at IS NULL ORDER BY started_at, assignment_id",
        )
        .map_err(failed)?;
    let open = statement
        .query_map(params![row.id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })
        .map_err(failed)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(failed)?;
    let mut lead = None;
    let mut helpers = Vec::new();
    for (id, thread, role, started_at) in open {
        let assignment = Assignment {
            id: Some(AssignmentId(id)),
            thread: ThreadId::new(&thread).map_err(bad)?,
            role: Role::parse(&role).ok_or_else(|| unreadable("role"))?,
            started_at,
        };
        match assignment.role {
            Role::Lead => lead = Some(assignment),
            Role::Helper => helpers.push(assignment),
        }
    }
    let (children, done_children): (i64, i64) = connection
        .prepare("SELECT count(*), coalesce(sum(status = 'done'), 0) FROM issues WHERE parent = ?1")
        .and_then(|mut statement| {
            statement.query_row(params![row.id], |r| Ok((r.get(0)?, r.get(1)?)))
        })
        .map_err(failed)?;
    let mirror_of = connection
        .query_row(
            "SELECT registration, item, native FROM provider_links WHERE issue = ?1",
            params![row.id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(failed)?
        .map(
            |(registration, item, native): (String, String, Option<String>)| match github_reference(
                &registration,
                native.as_deref(),
            ) {
                Some(reference) => (ExternalSource::Github, reference.to_string()),
                None => (ExternalSource::Provider, item),
            },
        );
    let mirror_of = match mirror_of {
        Some(found) => Some(found),
        None => connection
            .query_row(
                "SELECT item FROM provider_adoptions WHERE issue = ?1",
                params![row.id],
                |r| r.get(0),
            )
            .optional()
            .map_err(failed)?
            .map(|item: String| (ExternalSource::Github, item)),
    };
    let mirror_of = mirror_of
        .map(|(source, reference)| {
            ExternalIssue::stored(source.as_str(), &reference)
                .map_err(|_| unreadable("mirror link"))
        })
        .transpose()?;
    if let Some(own @ ExternalIssue::Github(_)) = &mirror_of {
        external.retain(|link| link != own);
        external.insert(0, own.clone());
        external.truncate(Issue::MAX_EXTERNAL);
    }
    let count = |value: i64, what: &str| u64::try_from(value).map_err(|_| unreadable(what));
    Ok(Issue {
        id: IssueId::new(&row.id).map_err(bad)?,
        number: IssueNumber::new(u32::try_from(row.number).map_err(|_| unreadable("number"))?)
            .map_err(bad)?,
        project: ProjectId::new(&row.project).map_err(bad)?,
        title: Title::new(&row.title).map_err(bad)?,
        description: Description::new(&row.description).map_err(bad)?,
        status: Status::parse(&row.status).ok_or_else(|| unreadable("status"))?,
        priority: Priority::parse(&row.priority).ok_or_else(|| unreadable("priority"))?,
        labels,
        parent: row
            .parent
            .as_deref()
            .map(IssueId::new)
            .transpose()
            .map_err(bad)?,
        external,
        mirror_of,
        created_by: actor_via(
            &row.created_by_kind,
            &row.created_by,
            row.created_by_app.as_deref(),
        )?,
        created_at: row.created_at,
        updated_at: row.updated_at,
        version: count(row.version, "version")?,
        change_seq: count(row.change_seq, "change number")?,
        description_source_bytes: row
            .description_source_bytes
            .map(|bytes| count(bytes, "description size"))
            .transpose()?,
        lead,
        helpers,
        tally: Tally {
            children: count(children, "children")?,
            done_children: count(done_children, "done children")?,
            entries: count(row.entry_count, "entry count")?,
            last_entry_at: row.last_entry_at,
        },
    })
}

fn read_where(
    connection: &Connection,
    owner: &Owner,
    clause: &str,
    value: &dyn nessa_data::local::rusqlite::ToSql,
) -> Result<Option<Issue>, StoreError> {
    let row = connection
        .query_row(
            &format!(
                "SELECT {} FROM issues \
                 WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND {clause} = ?4",
                columns("")
            ),
            params![
                owner.organization().as_str(),
                owner.subject().kind(),
                owner.subject().id(),
                value
            ],
            stored,
        )
        .optional()
        .map_err(failed)?;
    row.map(|row| issue(connection, row)).transpose()
}

pub(crate) fn read_id(
    connection: &Connection,
    owner: &Owner,
    id: &IssueId,
) -> Result<Option<Issue>, StoreError> {
    read_where(connection, owner, "id", &id.as_str())
}

fn rows(
    connection: &Connection,
    sql: &str,
    values: &[&dyn nessa_data::local::rusqlite::ToSql],
) -> Result<Vec<Issue>, StoreError> {
    let mut statement = connection.prepare(sql).map_err(failed)?;
    let found = statement
        .query_map(values, stored)
        .map_err(failed)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(failed)?;
    found
        .into_iter()
        .map(|row| issue(connection, row))
        .collect()
}

fn incarnation(connection: &Connection) -> Result<String, StoreError> {
    connection
        .query_row(
            "SELECT value FROM store_meta WHERE key = 'incarnation'",
            [],
            |row| row.get(0),
        )
        .map_err(failed)
}

fn head_in(connection: &Connection, owner: &Owner) -> Result<IssueCursor, StoreError> {
    let newest: Option<i64> = connection
        .query_row(
            "SELECT change_seq FROM issue_meta WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3",
            params![owner.organization().as_str(), owner.subject().kind(), owner.subject().id()],
            |row| row.get(0),
        )
        .optional()
        .map_err(failed)?;
    Ok(IssueCursor {
        incarnation: incarnation(connection)?,
        change_seq: u64::try_from(newest.unwrap_or(0)).map_err(|_| unreadable("head"))?,
    })
}

fn next_seq(transaction: &Transaction<'_>, owner: &Owner) -> Result<i64, StoreError> {
    transaction
        .query_row(
            "INSERT INTO issue_meta (organization_id, owner_kind, owner_id, change_seq) \
             VALUES (?1, ?2, ?3, 1) \
             ON CONFLICT (organization_id, owner_kind, owner_id) DO UPDATE SET change_seq = change_seq + 1 \
             RETURNING change_seq",
            params![owner.organization().as_str(), owner.subject().kind(), owner.subject().id()],
            |row| row.get(0),
        )
        .map_err(failed)
}

fn stamp(
    transaction: &Transaction<'_>,
    owner: &Owner,
    issue: &IssueId,
    at: i64,
) -> Result<(), StoreError> {
    let seq = next_seq(transaction, owner)?;
    transaction
        .execute(
            "UPDATE issues SET change_seq = ?2, changed_at = max(changed_at, ?3) WHERE id = ?1",
            params![issue.as_str(), seq, at],
        )
        .map_err(failed)?;
    Ok(())
}

fn add_entries(
    transaction: &Transaction<'_>,
    issue: &IssueId,
    entries: &[Entry],
) -> Result<(), StoreError> {
    let Some(newest) = entries.iter().map(|entry| entry.at).max() else {
        return Ok(());
    };
    for entry in entries {
        insert_entry(transaction, entry)?;
    }
    transaction
        .execute(
            "UPDATE issues SET entry_count = entry_count + ?2, \
             last_entry_at = max(last_entry_at, ?3) WHERE id = ?1",
            params![
                issue.as_str(),
                int(u64::try_from(entries.len()).unwrap_or(u64::MAX))?,
                newest
            ],
        )
        .map_err(failed)?;
    Ok(())
}

fn sourced(
    transaction: &Transaction<'_>,
    owner: &Owner,
    project: &ProjectId,
) -> Result<bool, StoreError> {
    transaction
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM project_sources \
             WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
             AND (kind = 'github' OR provider_registration IS NOT NULL))",
            params![
                owner.organization().as_str(),
                owner.subject().kind(),
                owner.subject().id(),
                project.as_str()
            ],
            |row| row.get(0),
        )
        .map_err(failed)
}

fn parent_refused(
    transaction: &Transaction<'_>,
    owner: &Owner,
    project: &ProjectId,
    parent: &IssueId,
    moving: Option<&IssueId>,
) -> Result<Option<CommitRefusal>, StoreError> {
    let found: Option<String> = transaction
        .query_row(
            "SELECT project FROM issues WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND id = ?4",
            params![
                owner.organization().as_str(),
                owner.subject().kind(),
                owner.subject().id(),
                parent.as_str()
            ],
            |row| row.get(0),
        )
        .optional()
        .map_err(failed)?;
    let Some(parent_project) = found else {
        return Ok(Some(CommitRefusal::Missing));
    };
    let same_project = parent_project == project.as_str();
    if !same_project {
        return Ok(Some(CommitRefusal::ParentOtherProject));
    }
    let (depth, loops): (i64, bool) = transaction
        .query_row(
            "WITH RECURSIVE up (id, parent, depth) AS ( \
               SELECT id, parent, 1 FROM issues WHERE id = ?1 \
               UNION ALL \
               SELECT i.id, i.parent, up.depth + 1 FROM issues i JOIN up ON i.id = up.parent \
               WHERE up.depth < ?3) \
             SELECT max(depth), coalesce(max(id = ?2), 0) FROM up",
            params![
                parent.as_str(),
                moving.map(IssueId::as_str),
                i64::from(WALK_LIMIT)
            ],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(failed)?;
    let height: i64 = if loops {
        0
    } else {
        match moving {
            None => 0,
            Some(moving) => transaction
                .query_row(
                    "WITH RECURSIVE down (id, height) AS ( \
                       SELECT id, 1 FROM issues WHERE parent = ?1 \
                       UNION ALL \
                       SELECT i.id, down.height + 1 FROM issues i JOIN down ON i.parent = down.id \
                       WHERE down.height < ?2) \
                     SELECT coalesce(max(height), 0) FROM down",
                    params![moving.as_str(), i64::from(WALK_LIMIT)],
                    |row| row.get(0),
                )
                .map_err(failed)?,
        }
    };
    let parent_depth = u32::try_from(depth).unwrap_or(u32::MAX);
    let subtree_height = u32::try_from(height).unwrap_or(u32::MAX);
    match nessa_issues_core::tree::check_parent_placement(
        same_project,
        loops,
        parent_depth,
        subtree_height,
    ) {
        Ok(_) => Ok(None),
        Err(nessa_issues_core::tree::ParentRefusal::OtherProject) => {
            Ok(Some(CommitRefusal::ParentOtherProject))
        }
        Err(nessa_issues_core::tree::ParentRefusal::Cycle) => Ok(Some(CommitRefusal::ParentCycle)),
        Err(nessa_issues_core::tree::ParentRefusal::TooDeep) => {
            Ok(Some(CommitRefusal::ParentTooDeep))
        }
    }
}
fn event_json(event: &IssueEvent) -> Value {
    match event {
        IssueEvent::Opened(values) => json!({
            "type": "opened",
            "title": values.title.as_str(),
            "description": values.description.as_str(),
            "status": values.status.as_str(),
            "priority": values.priority.as_str(),
            "labels": label_values(&values.labels),
            "parent": values.parent.as_ref().map(IssueId::as_str),
            "external": external_values(&values.external),
            "lead": values.lead.as_ref().map(ThreadId::as_str),
        }),
        IssueEvent::StatusChanged { from, to } => {
            json!({"type": "statusChanged", "from": from.as_str(), "to": to.as_str()})
        }
        IssueEvent::PriorityChanged { from, to } => {
            json!({"type": "priorityChanged", "from": from.as_str(), "to": to.as_str()})
        }
        IssueEvent::TitleChanged { from, to } => {
            json!({"type": "titleChanged", "from": from.as_str(), "to": to.as_str()})
        }
        IssueEvent::DescriptionChanged { from, to } => {
            json!({"type": "descriptionChanged", "from": from.as_str(), "to": to.as_str()})
        }
        IssueEvent::LabelsChanged { from, to } => {
            json!({"type": "labelsChanged", "from": label_values(from), "to": label_values(to)})
        }
        IssueEvent::ParentChanged { from, to } => json!({
            "type": "parentChanged",
            "from": from.as_ref().map(IssueId::as_str),
            "to": to.as_ref().map(IssueId::as_str),
        }),
        IssueEvent::HandedTo { thread, from } => {
            json!({"type": "handedTo", "thread": thread.as_str(), "from": from.as_ref().map(ThreadId::as_str)})
        }
        IssueEvent::LeadRemoved { thread } => {
            json!({"type": "leadRemoved", "thread": thread.as_str()})
        }
        IssueEvent::HelperAdded { thread } => {
            json!({"type": "helperAdded", "thread": thread.as_str()})
        }
        IssueEvent::HelperRemoved { thread } => {
            json!({"type": "helperRemoved", "thread": thread.as_str()})
        }
        IssueEvent::Linked { external } => {
            json!({"type": "linked", "source": external.source().as_str(), "reference": external.reference()})
        }
        IssueEvent::Unlinked { external } => {
            json!({"type": "unlinked", "source": external.source().as_str(), "reference": external.reference()})
        }
        IssueEvent::SubIssueOpened { child, number } => {
            json!({"type": "subIssueOpened", "child": child.as_str(), "number": number.get()})
        }
    }
}

fn label_values(labels: &Labels) -> Value {
    Value::Array(
        labels
            .as_slice()
            .iter()
            .map(|label| Value::String(label.as_str().to_owned()))
            .collect(),
    )
}

fn labels_from(value: &Value) -> Option<Labels> {
    Labels::new(
        value
            .as_array()?
            .iter()
            .map(|label| Label::new(label.as_str()?).ok())
            .collect::<Option<_>>()?,
    )
    .ok()
}

fn parent_from(value: &Value) -> Option<Option<IssueId>> {
    match value {
        Value::Null => Some(None),
        Value::String(id) => Some(Some(IssueId::new(id).ok()?)),
        _ => None,
    }
}

fn event(body: &Value) -> Option<IssueEvent> {
    let text = |key: &str| body[key].as_str();
    let thread = |key: &str| text(key).and_then(|value| ThreadId::new(value).ok());
    let link = || ExternalIssue::parse(text("source")?, text("reference")?).ok();
    Some(match text("type")? {
        "opened" => IssueEvent::Opened(Box::new(OpenedValues {
            title: Title::new(text("title")?).ok()?,
            description: Description::new(text("description")?).ok()?,
            status: Status::parse(text("status")?)?,
            priority: Priority::parse(text("priority")?)?,
            labels: labels_from(&body["labels"])?,
            parent: parent_from(body.get("parent")?)?,
            external: external_from(&body["external"])?,
            lead: match body.get("lead")? {
                Value::Null => None,
                _ => Some(thread("lead")?),
            },
        })),
        "statusChanged" => IssueEvent::StatusChanged {
            from: Status::parse(text("from")?)?,
            to: Status::parse(text("to")?)?,
        },
        "priorityChanged" => IssueEvent::PriorityChanged {
            from: Priority::parse(text("from")?)?,
            to: Priority::parse(text("to")?)?,
        },
        "titleChanged" => IssueEvent::TitleChanged {
            from: Title::new(text("from")?).ok()?,
            to: Title::new(text("to")?).ok()?,
        },
        "descriptionChanged" => IssueEvent::DescriptionChanged {
            from: Description::new(text("from")?).ok()?,
            to: Description::new(text("to")?).ok()?,
        },
        "labelsChanged" => IssueEvent::LabelsChanged {
            from: labels_from(&body["from"])?,
            to: labels_from(&body["to"])?,
        },
        "parentChanged" => IssueEvent::ParentChanged {
            from: parent_from(body.get("from")?)?,
            to: parent_from(body.get("to")?)?,
        },
        "handedTo" => IssueEvent::HandedTo {
            thread: thread("thread")?,
            from: match &body["from"] {
                Value::Null => None,
                _ => Some(thread("from")?),
            },
        },
        "leadRemoved" => IssueEvent::LeadRemoved {
            thread: thread("thread")?,
        },
        "helperAdded" => IssueEvent::HelperAdded {
            thread: thread("thread")?,
        },
        "helperRemoved" => IssueEvent::HelperRemoved {
            thread: thread("thread")?,
        },
        "linked" => IssueEvent::Linked { external: link()? },
        "unlinked" => IssueEvent::Unlinked { external: link()? },
        "subIssueOpened" => IssueEvent::SubIssueOpened {
            child: IssueId::new(text("child")?).ok()?,
            number: IssueNumber::new(u32::try_from(body["number"].as_u64()?).ok()?).ok()?,
        },
        _ => return None,
    })
}

fn insert_entry(transaction: &Transaction<'_>, entry: &Entry) -> Result<(), StoreError> {
    let (author_kind, author) = actor_parts(&entry.author);
    let (kind, body) = match &entry.kind {
        EntryKind::Comment {
            body,
            intent,
            decision,
        } => (
            "comment",
            json!({
                "body": body.as_str(),
                "intent": intent.as_str(),
                "decision": decision.as_ref().map(|d| json!({"thread": d.thread.as_str(), "decision": d.decision})),
            }),
        ),
        EntryKind::Event(event) => ("event", event_json(event)),
    };
    transaction
        .execute(
            "INSERT INTO entries (id, issue, at, author_kind, author, kind, body, author_app) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                entry.id.as_str(),
                entry.issue.as_str(),
                entry.at,
                author_kind,
                author,
                kind,
                body.to_string(),
                actor_app(&entry.author)
            ],
        )
        .map_err(failed)?;
    Ok(())
}

type EntryRow = (
    String,
    String,
    i64,
    String,
    String,
    String,
    String,
    Option<String>,
);

fn entry(row: &Row<'_>) -> nessa_data::local::rusqlite::Result<EntryRow> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
    ))
}

fn read_entry(
    (id, issue, at, author_kind, author, kind, body, author_app): EntryRow,
) -> Result<Entry, StoreError> {
    let body: Value = serde_json::from_str(&body).map_err(|_| unreadable("entry"))?;
    let kind = match kind.as_str() {
        "comment" => EntryKind::Comment {
            body: CommentBody::new(body["body"].as_str().unwrap_or_default())
                .map_err(|_| unreadable("comment"))?,
            intent: Intent::parse(body["intent"].as_str().unwrap_or_default())
                .ok_or_else(|| unreadable("intent"))?,
            decision: match &body["decision"] {
                Value::Null => None,
                decision => Some(DecisionRef {
                    thread: ThreadId::new(decision["thread"].as_str().unwrap_or_default())
                        .map_err(|_| unreadable("decision"))?,
                    decision: decision["decision"]
                        .as_str()
                        .ok_or_else(|| unreadable("decision"))?
                        .to_owned(),
                }),
            },
        },
        "event" => EntryKind::Event(event(&body).ok_or_else(|| unreadable("event"))?),
        _ => return Err(unreadable("entry kind")),
    };
    Ok(Entry {
        id: EntryId::new(&id).map_err(|_| unreadable("entry id"))?,
        issue: IssueId::new(&issue).map_err(|_| unreadable("entry issue"))?,
        at,
        author: actor_via(&author_kind, &author, author_app.as_deref())?,
        kind,
    })
}

fn write_issue(transaction: &Transaction<'_>, issue: &Issue) -> Result<usize, StoreError> {
    let (created_by_kind, created_by) = actor_parts(&issue.created_by);
    transaction
        .execute(
            "UPDATE issues SET project = ?2, title = ?3, description = ?4, status = ?5, \
             priority = ?6, labels = ?7, parent = ?8, external = ?9, created_by_kind = ?10, \
             created_by = ?11, updated_at = ?12, version = ?13, description_source_bytes = ?15, \
             created_by_app = ?16 \
             WHERE id = ?1 AND version = ?14",
            params![
                issue.id.as_str(),
                issue.project.as_str(),
                issue.title.as_str(),
                issue.description.as_str(),
                issue.status.as_str(),
                issue.priority.as_str(),
                labels_json(&issue.labels),
                issue.parent.as_ref().map(IssueId::as_str),
                persisted_external(issue).to_string(),
                created_by_kind,
                created_by,
                issue.updated_at,
                int(issue.version)?,
                int(issue.version.saturating_sub(1))?,
                issue.description_source_bytes.map(int).transpose()?,
                actor_app(&issue.created_by),
            ],
        )
        .map_err(failed)
}

fn opening_refused(
    transaction: &Transaction<'_>,
    owner: &Owner,
    new: &NewIssue,
) -> Result<Option<CommitRefusal>, StoreError> {
    match &new.only_if {
        Opening::Mirror => Ok(None),
        Opening::InNessaProject => Ok((new.issue.parent.is_none()
            && sourced(transaction, owner, &new.issue.project)?)
        .then_some(CommitRefusal::SourcedElsewhere)),
        Opening::Split {
            parent,
            version,
            decided,
        } => {
            let Some(stored) = read_id(transaction, owner, parent)? else {
                return Ok(Some(CommitRefusal::Missing));
            };
            Ok(
                (stored.version != *version || !decided_holds(&stored, decided))
                    .then_some(CommitRefusal::Stale),
            )
        }
    }
}

fn decided_holds(issue: &Issue, decided: &Decided) -> bool {
    ThreadFacts::of(decided.facts.action, issue, &decided.thread) == decided.facts
}

fn open_assignments(
    transaction: &Transaction<'_>,
    owner: &Owner,
    issue: &Issue,
) -> Result<(), StoreError> {
    for assignment in issue.assigned() {
        let opened = transaction
            .execute(
                "INSERT INTO assignments (issue, thread, role, started_at) \
                 SELECT ?1, ?2, ?3, ?4 WHERE NOT EXISTS (SELECT 1 FROM assignments \
                 WHERE issue = ?1 AND thread = ?2 AND ended_at IS NULL)",
                params![
                    issue.id.as_str(),
                    assignment.thread.as_str(),
                    assignment.role.as_str(),
                    assignment.started_at
                ],
            )
            .map_err(failed)?;
        if opened == 1 && assignment.role == Role::Lead {
            transaction
                .execute(
                    "INSERT INTO issue_lead_briefs (assignment_id, organization_id, owner_kind, \
                     owner_id, issue, thread, state, next_attempt_at, updated_at) \
                     VALUES (last_insert_rowid(), ?1, ?2, ?3, ?4, ?5, 'owed', ?6, ?6)",
                    params![
                        owner.organization().as_str(),
                        owner.subject().kind(),
                        owner.subject().id(),
                        issue.id.as_str(),
                        assignment.thread.as_str(),
                        assignment.started_at
                    ],
                )
                .map_err(failed)?;
        }
    }
    Ok(())
}

fn asked_for(
    connection: &Connection,
    table: &'static str,
    id: &str,
) -> Result<Option<Option<[u8; 32]>>, StoreError> {
    connection
        .query_row(
            &format!("SELECT asked FROM {table} WHERE id = ?1"),
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(failed)
}

fn keep_asked(
    transaction: &Transaction<'_>,
    table: &'static str,
    id: &str,
    asked: Option<AskedFor>,
) -> Result<(), StoreError> {
    let Some(asked) = asked else {
        return Ok(());
    };
    transaction
        .execute(
            &format!("UPDATE {table} SET asked = ?2 WHERE id = ?1"),
            params![id, asked.as_bytes()],
        )
        .map_err(failed)?;
    Ok(())
}

fn made_before(
    connection: &Connection,
    owner: &Owner,
    id: &IssueId,
    asked: &AskedFor,
) -> Result<Option<Result<Issue, CommitRefusal>>, StoreError> {
    let Some(stored) = asked_for(connection, "issues", id.as_str())? else {
        return Ok(None);
    };
    if stored.as_ref() != Some(asked.as_bytes()) {
        return Ok(Some(Err(CommitRefusal::Reused)));
    }
    let issue = read_id(connection, owner, id)?;
    Ok(Some(issue.ok_or(CommitRefusal::Reused)))
}

fn read_one_entry(
    connection: &Connection,
    owner: &Owner,
    issue: &IssueId,
    id: &EntryId,
) -> Result<Option<Entry>, StoreError> {
    connection
        .query_row(
            "SELECT e.id, e.issue, e.at, e.author_kind, e.author, e.kind, e.body, e.author_app \
             FROM entries e JOIN issues i ON i.id = e.issue \
             WHERE i.organization_id = ?1 AND i.owner_kind = ?2 AND i.owner_id = ?3 AND e.issue = ?4 AND e.id = ?5",
            params![
                owner.organization().as_str(),
                owner.subject().kind(),
                owner.subject().id(),
                issue.as_str(),
                id.as_str(),
            ],
            entry,
        )
        .optional()
        .map_err(failed)?
        .map(read_entry)
        .transpose()
}

pub(crate) fn insert_issue(
    transaction: &Transaction<'_>,
    owner: &Owner,
    new: NewIssue,
) -> Result<Result<Issue, CommitRefusal>, StoreError> {
    if let Some(asked) = &new.asked {
        if let Some(stored) = made_before(transaction, owner, &new.issue.id, asked)? {
            return Ok(stored);
        }
    }
    if let Some(refusal) = opening_refused(transaction, owner, &new)? {
        return Ok(Err(refusal));
    }
    if let Some(parent) = &new.issue.parent {
        if let Some(refusal) = parent_refused(transaction, owner, &new.issue.project, parent, None)?
        {
            return Ok(Err(refusal));
        }
    }
    let number: i64 = transaction
        .query_row(
            "SELECT COALESCE(MAX(number), 0) + 1 FROM issues \
             WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3",
            params![
                owner.organization().as_str(),
                owner.subject().kind(),
                owner.subject().id()
            ],
            |row| row.get(0),
        )
        .map_err(failed)?;
    let NewIssue {
        issue,
        opened,
        only_if: _,
        asked,
    } = new;
    let number = IssueNumber::new(u32::try_from(number).map_err(|_| StoreError::Unavailable)?)
        .map_err(|_| StoreError::Unavailable)?;
    let (created_by_kind, created_by) = actor_parts(&issue.created_by);
    let seq = next_seq(transaction, owner)?;
    transaction
        .execute(
            &format!(
                "INSERT INTO issues (organization_id, owner_kind, owner_id, {}) VALUES \
                 (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, 0, 0, ?21)",
                columns("")
            ),
            params![
                owner.organization().as_str(),
                owner.subject().kind(),
                owner.subject().id(),
                issue.id.as_str(),
                number.get(),
                issue.project.as_str(),
                issue.title.as_str(),
                issue.description.as_str(),
                issue.status.as_str(),
                issue.priority.as_str(),
                labels_json(&issue.labels),
                issue.parent.as_ref().map(IssueId::as_str),
                persisted_external(&issue).to_string(),
                created_by_kind,
                created_by,
                issue.created_at,
                issue.updated_at,
                int(issue.version)?,
                seq,
                issue.description_source_bytes.map(int).transpose()?,
                actor_app(&issue.created_by),
            ],
        )
        .map_err(failed)?;
    keep_asked(transaction, "issues", issue.id.as_str(), asked)?;
    open_assignments(transaction, owner, &issue)?;
    add_entries(transaction, &issue.id, std::slice::from_ref(&opened))?;
    if let Some(parent) = &issue.parent {
        let noted = Entry {
            id: EntryId::mint(),
            issue: parent.clone(),
            at: opened.at,
            author: opened.author.clone(),
            kind: EntryKind::Event(IssueEvent::SubIssueOpened {
                child: issue.id.clone(),
                number,
            }),
        };
        add_entries(transaction, parent, &[noted])?;
        stamp(transaction, owner, parent, opened.at)?;
    }
    read_id(transaction, owner, &issue.id)?
        .map(Ok)
        .ok_or(StoreError::Unavailable)
}

fn end_assignments(
    transaction: &Transaction<'_>,
    issue: &IssueId,
    ended: &[(Assignment, EndReason)],
    now: i64,
) -> Result<(), StoreError> {
    for (assignment, reason) in ended {
        let id: Option<i64> = transaction
            .query_row(
                "UPDATE assignments SET ended_at = ?3, end_reason = ?4 \
                 WHERE issue = ?1 AND thread = ?2 AND ended_at IS NULL RETURNING assignment_id",
                params![
                    issue.as_str(),
                    assignment.thread.as_str(),
                    now,
                    reason.as_str()
                ],
                |row| row.get(0),
            )
            .optional()
            .map_err(failed)?;
        if let Some(id) = id {
            transaction
                .execute(
                    "UPDATE issue_note_outbox SET state = 'recall', updated_at = ?2 \
                     WHERE assignment_id = ?1 AND state IN ('owed', 'left', 'dead')",
                    params![id, now],
                )
                .map_err(failed)?;
            transaction
                .execute(
                    "UPDATE issue_lead_briefs SET state = 'dropped', updated_at = ?2 \
                     WHERE assignment_id = ?1 AND state = 'owed'",
                    params![id, now],
                )
                .map_err(failed)?;
        }
    }
    Ok(())
}

pub(crate) fn commit_in(
    transaction: &Transaction<'_>,
    owner: &Owner,
    base: u64,
    change: Change,
    entries: Vec<Entry>,
) -> Result<Result<Issue, CommitRefusal>, StoreError> {
    let Some(stored) = read_id(transaction, owner, &change.issue.id)? else {
        return Ok(Err(CommitRefusal::Missing));
    };
    if stored.version != base || change.issue.version != base + 1 {
        return Ok(Err(CommitRefusal::Stale));
    }
    let moved = change.events.iter().find_map(|event| match event {
        IssueEvent::ParentChanged { from, to } => Some((from.clone(), to.clone())),
        _ => None,
    });
    if let Some((_, to)) = &moved {
        let refusal = match to {
            Some(parent) => parent_refused(
                transaction,
                owner,
                &stored.project,
                parent,
                Some(&stored.id),
            )?,
            None => (!stored.is_mirror() && sourced(transaction, owner, &stored.project)?)
                .then_some(CommitRefusal::SourcedElsewhere),
        };
        if let Some(refusal) = refusal {
            return Ok(Err(refusal));
        }
    }
    if write_issue(transaction, &change.issue)? != 1 {
        return Ok(Err(CommitRefusal::Stale));
    }
    let now = change.issue.updated_at;
    let tally_moved =
        moved.is_none() && (stored.status == Status::Done) != (change.issue.status == Status::Done);
    end_assignments(transaction, &change.issue.id, &change.ended, now)?;
    open_assignments(transaction, owner, &change.issue)?;
    add_entries(transaction, &change.issue.id, &entries)?;
    stamp(transaction, owner, &change.issue.id, now)?;
    if let Some((from, to)) = moved {
        for parent in [from, to].into_iter().flatten() {
            stamp(transaction, owner, &parent, now)?;
        }
    } else if let Some(parent) = change.issue.parent.as_ref().filter(|_| tally_moved) {
        stamp(transaction, owner, parent, now)?;
    }
    read_id(transaction, owner, &change.issue.id)?
        .map(Ok)
        .ok_or(StoreError::Unavailable)
}

fn append_in(
    transaction: &Transaction<'_>,
    owner: &Owner,
    entry: Entry,
    by: Appender,
    asked: Option<AskedFor>,
) -> Result<Result<Entry, CommitRefusal>, StoreError> {
    let Some(stored) = read_id(transaction, owner, &entry.issue)? else {
        return Ok(Err(CommitRefusal::Missing));
    };
    if let Some(asked) = &asked {
        if let Some(before) = asked_for(transaction, "entries", entry.id.as_str())? {
            let same = if before.as_ref() == Some(asked.as_bytes()) {
                read_one_entry(transaction, owner, &entry.issue, &entry.id)?
            } else {
                None
            };
            return Ok(same.ok_or(CommitRefusal::Reused));
        }
    }
    let owed = match &by {
        Appender::Thread(decided) => {
            if !decided_holds(&stored, decided) {
                return Ok(Err(CommitRefusal::Stale));
            }
            None
        }
        Appender::Person { surface } => match (&entry.author, &entry.kind) {
            (Actor::Person(person), EntryKind::Comment { .. }) => transaction
                .query_row(
                    "SELECT assignment_id, thread FROM assignments \
                     WHERE issue = ?1 AND role = 'lead' AND ended_at IS NULL",
                    params![entry.issue.as_str()],
                    |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
                )
                .optional()
                .map_err(failed)?
                .map(|(assignment, thread)| (assignment, thread, person.clone(), surface.clone())),
            _ => None,
        },
        Appender::Shared => None,
    };
    add_entries(transaction, &entry.issue, std::slice::from_ref(&entry))?;
    keep_asked(transaction, "entries", entry.id.as_str(), asked)?;
    if let Some((assignment, thread, person, surface)) = owed {
        transaction
            .execute(
                "INSERT INTO issue_note_outbox (entry_id, organization_id, owner_kind, owner_id, \
                 issue, assignment_id, thread, actor_principal, actor_surface, state, \
                 next_attempt_at, attempts, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'owed', ?10, 0, ?10)",
                params![
                    entry.id.as_str(),
                    owner.organization().as_str(),
                    owner.subject().kind(),
                    owner.subject().id(),
                    entry.issue.as_str(),
                    assignment,
                    thread,
                    person.as_str(),
                    surface,
                    entry.at,
                ],
            )
            .map_err(failed)?;
    }
    stamp(transaction, owner, &entry.issue, entry.at)?;
    Ok(Ok(entry))
}

fn owner_values(owner: &Owner) -> (String, &'static str, String) {
    (
        owner.organization().as_str().to_owned(),
        owner.subject().kind(),
        owner.subject().id().to_owned(),
    )
}

pub(crate) fn owner_from(organization: &str, kind: &str, id: &str) -> Result<Owner, StoreError> {
    let organization = OrganizationId::new(organization).map_err(|_| unreadable("owner"))?;
    let subject = OwnerRef::parse(kind, id).ok_or_else(|| unreadable("owner"))?;
    Ok(Owner::new(organization, subject))
}

fn entries_in(
    connection: &Connection,
    owner: &Owner,
    id: &IssueId,
    before: Option<&EntryId>,
    limit: usize,
) -> Result<Vec<Entry>, StoreError> {
    let mut statement = connection
        .prepare(
            "SELECT e.id, e.issue, e.at, e.author_kind, e.author, e.kind, e.body, e.author_app \
             FROM entries e JOIN issues i ON i.id = e.issue \
             WHERE i.organization_id = ?1 AND i.owner_kind = ?2 AND i.owner_id = ?3 AND e.issue = ?4 \
             AND (?5 IS NULL OR e.seq < (SELECT seq FROM entries WHERE id = ?5 AND issue = ?4)) \
             ORDER BY e.seq DESC LIMIT ?6",
        )
        .map_err(failed)?;
    let mut rows = statement
        .query_map(
            params![
                owner.organization().as_str(),
                owner.subject().kind(),
                owner.subject().id(),
                id.as_str(),
                before.map(EntryId::as_str),
                i64::try_from(limit).unwrap_or(i64::MAX),
            ],
            entry,
        )
        .map_err(failed)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(failed)?;
    rows.reverse();
    rows.into_iter().map(read_entry).collect()
}

impl IssueStore for LocalIssueStore {
    fn create(&self, owner: Owner, new: NewIssue) -> IssueFuture<'_, Result<Issue, CommitRefusal>> {
        self.write(move |transaction| insert_issue(transaction, &owner, new))
    }

    fn made_before(
        &self,
        owner: Owner,
        id: IssueId,
        asked: AskedFor,
    ) -> IssueFuture<'_, Option<Result<Issue, CommitRefusal>>> {
        self.run(move |connection| made_before(connection, &owner, &id, &asked))
    }

    fn record_decisions(&self, decisions: Vec<DecisionRecord>) -> IssueFuture<'_, ()> {
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            for record in &decisions {
                let (decision, policy_ids): (&str, &[Box<str>]) = match &record.answer {
                    Ok(PolicyAnswer::Permit { policy_ids }) => ("permit", policy_ids),
                    Ok(PolicyAnswer::Deny { policy_ids }) => ("deny", policy_ids),
                    Err(PolicyUnavailable) => ("unavailable", &[]),
                };
                let action = match record.facts.action {
                    ThreadAction::Read => "read",
                    ThreadAction::Post => "post",
                    ThreadAction::Move => "move",
                    ThreadAction::Split => "split",
                };
                let policy_ids =
                    Value::Array(policy_ids.iter().map(|id| json!(&**id)).collect()).to_string();
                transaction
                    .execute(
                        "INSERT INTO policy_decisions (organization_id, owner_kind, owner_id, issue, \
                         issue_version, thread, action, role, closed, decision, policy_ids, at) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                        params![
                            record.owner.organization().as_str(),
                            record.owner.subject().kind(),
                            record.owner.subject().id(),
                            record.issue.as_str(),
                            i64::try_from(record.version).map_err(|_| StoreError::Unavailable)?,
                            record.thread.as_str(),
                            action,
                            record.facts.role.map_or("none", Role::as_str),
                            record.facts.closed,
                            decision,
                            policy_ids,
                            record.at,
                        ],
                    )
                    .map_err(failed)?;
            }
            transaction.commit().map_err(failed)
        })
    }

    fn decisions(&self, owner: Owner, id: IssueId) -> IssueFuture<'_, Vec<DecisionRecord>> {
        self.run(move |connection| {
            let mut statement = connection
                .prepare(
                    "SELECT issue_version, thread, action, role, closed, decision, policy_ids, at \
                     FROM policy_decisions \
                     WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND issue = ?4 ORDER BY seq",
                )
                .map_err(failed)?;
            type Row = (i64, String, String, String, bool, String, String, i64);
            let rows: Vec<Row> = statement
                .query_map(
                    params![
                        owner.organization().as_str(),
                        owner.subject().kind(),
                        owner.subject().id(),
                        id.as_str()
                    ],
                    |row| {
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            row.get(2)?,
                            row.get(3)?,
                            row.get(4)?,
                            row.get(5)?,
                            row.get(6)?,
                            row.get(7)?,
                        ))
                    },
                )
                .map_err(failed)?
                .collect::<Result<_, _>>()
                .map_err(failed)?;
            rows.into_iter()
                .map(
                    |(version, thread, action, role, closed, decision, ids, at)| {
                        let action = match action.as_str() {
                            "read" => ThreadAction::Read,
                            "post" => ThreadAction::Post,
                            "move" => ThreadAction::Move,
                            "split" => ThreadAction::Split,
                            _ => return Err(unreadable("decision action")),
                        };
                        let role = match role.as_str() {
                            "none" => None,
                            other => Some(
                                Role::parse(other).ok_or_else(|| unreadable("decision role"))?,
                            ),
                        };
                        let ids: Vec<String> = serde_json::from_str(&ids)
                            .map_err(|_| unreadable("decision policies"))?;
                        let policy_ids: Box<[Box<str>]> = ids.into_iter().map(Into::into).collect();
                        let answer = match decision.as_str() {
                            "permit" => Ok(PolicyAnswer::Permit { policy_ids }),
                            "deny" => Ok(PolicyAnswer::Deny { policy_ids }),
                            "unavailable" if policy_ids.is_empty() => Err(PolicyUnavailable),
                            _ => return Err(unreadable("decision")),
                        };
                        Ok(DecisionRecord {
                            owner: owner.clone(),
                            issue: id.clone(),
                            version: u64::try_from(version)
                                .map_err(|_| unreadable("decision version"))?,
                            thread: ThreadId::new(&thread)
                                .map_err(|_| unreadable("decision thread"))?,
                            facts: ThreadFacts {
                                action,
                                role,
                                closed,
                            },
                            answer,
                            at,
                        })
                    },
                )
                .collect()
        })
    }

    fn read(&self, owner: Owner, id: IssueId) -> IssueFuture<'_, Option<Issue>> {
        self.run(move |connection| read_id(connection, &owner, &id))
    }

    fn owner_of(
        &self,
        organization: OrganizationId,
        id: IssueId,
    ) -> IssueFuture<'_, Option<Owner>> {
        self.run(move |connection| {
            let found: Option<(String, String)> = connection
                .query_row(
                    "SELECT owner_kind, owner_id FROM issues WHERE organization_id = ?1 AND id = ?2",
                    params![organization.as_str(), id.as_str()],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(failed)?;
            found
                .map(|(kind, owner)| owner_from(organization.as_str(), &kind, &owner))
                .transpose()
        })
    }

    fn read_number(&self, owner: Owner, number: IssueNumber) -> IssueFuture<'_, Option<Issue>> {
        self.run(move |connection| read_where(connection, &owner, "number", &number.get()))
    }

    fn list(
        &self,
        owner: Owner,
        filter: IssueFilter,
        before: Option<IssueCursor>,
        limit: usize,
    ) -> IssueFuture<'_, IssuePage> {
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            let head = head_in(&transaction, &owner)?;
            let resumes = before.as_ref().filter(|before| {
                before.incarnation == head.incarnation && before.change_seq <= head.change_seq
            });
            let restarted = before.is_some() && resumes.is_none();
            let (organization, kind, id) = owner_values(&owner);
            let below = resumes.map(|before| int(before.change_seq)).transpose()?;
            let mut issues = rows(
                &transaction,
                &format!(
                    "SELECT {} FROM issues \
                     WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 \
                     AND (?4 IS NULL OR project = ?4) \
                     AND (?5 IS NULL OR status = ?5) \
                     AND (?6 OR status NOT IN ('done', 'canceled')) \
                     AND (?7 IS NULL OR change_seq < ?7) \
                     ORDER BY change_seq DESC LIMIT ?8",
                    columns("")
                ),
                params![
                    organization,
                    kind,
                    id,
                    filter.project.as_ref().map(ProjectId::as_str),
                    filter.status.map(Status::as_str),
                    filter.include_closed || filter.status.is_some(),
                    below,
                    i64::try_from(limit.saturating_add(1)).unwrap_or(i64::MAX),
                ],
            )?;
            let more = issues.len() > limit;
            issues.truncate(limit);
            Ok(IssuePage {
                issues,
                head,
                more,
                restarted,
            })
        })
    }

    fn head(&self, owner: Owner) -> IssueFuture<'_, IssueCursor> {
        self.run(move |connection| head_in(connection, &owner))
    }

    fn changed_since(
        &self,
        owner: Owner,
        project: Option<ProjectId>,
        after: u64,
        closed: OldClosed,
        limit: usize,
    ) -> IssueFuture<'_, Vec<Issue>> {
        self.run(move |connection| {
            let (organization, kind, id) = owner_values(&owner);
            let limit = i64::try_from(limit).unwrap_or(i64::MAX);
            let (after, until, since) = (int(after)?, int(closed.until)?, closed.since);
            let asked = |project: &str| {
                format!(
                    "SELECT {} FROM issues \
                     WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 {project} \
                     AND change_seq > ?4 \
                     AND (status NOT IN ('done', 'canceled') OR change_seq > ?5 \
                          OR (?6 IS NOT NULL AND max(updated_at, changed_at) >= ?6)) \
                     ORDER BY change_seq LIMIT ?7",
                    columns("")
                )
            };
            match &project {
                Some(project) => rows(
                    connection,
                    &asked("AND project = ?8"),
                    params![
                        organization,
                        kind,
                        id,
                        after,
                        until,
                        since,
                        limit,
                        project.as_str()
                    ],
                ),
                None => rows(
                    connection,
                    &asked(""),
                    params![organization, kind, id, after, until, since, limit],
                ),
            }
        })
    }

    fn project_counts(&self, owner: Owner) -> IssueFuture<'_, Vec<ProjectCount>> {
        self.run(move |connection| {
            let (organization, kind, id) = owner_values(&owner);
            let mut statement = connection
                .prepare(
                    "SELECT project, \
                     SUM(CASE WHEN status NOT IN ('done', 'canceled') THEN 1 ELSE 0 END) \
                     FROM issues WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 \
                     GROUP BY project ORDER BY project",
                )
                .map_err(failed)?;
            let found = statement
                .query_map(params![organization, kind, id], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
                })
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            found
                .into_iter()
                .map(|(project, open)| {
                    Ok(ProjectCount {
                        project: ProjectId::new(&project).map_err(|_| unreadable("project"))?,
                        open: u32::try_from(open).map_err(|_| unreadable("open count"))?,
                    })
                })
                .collect()
        })
    }

    fn activity(
        &self,
        organization: OrganizationId,
        from_ms: i64,
        to_ms: i64,
    ) -> IssueFuture<'_, Vec<IssueActivity>> {
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            let mut counts = std::collections::BTreeMap::<[String; 4], (u32, u32)>::new();
            let closed_statuses = Status::ALL
                .into_iter()
                .filter(|status| status.is_closed())
                .map(|status| format!("'{}'", status.as_str()))
                .collect::<Vec<_>>()
                .join(", ");
            let tracker = actor_parts(&Actor::Tracker(ExternalSource::Github)).0;
            for (closed, sql) in [
                (
                    false,
                    format!(
                        "SELECT owner_kind, owner_id, created_by_kind, created_by, COUNT(*) FROM issues \
                         WHERE organization_id = ?1 AND created_at >= ?2 AND created_at < ?3 \
                         AND created_by_kind <> '{tracker}' \
                         GROUP BY owner_kind, owner_id, created_by_kind, created_by"
                    ),
                ),
                (
                    true,
                    format!(
                        "SELECT i.owner_kind, i.owner_id, e.author_kind, e.author, COUNT(*) \
                         FROM issues i JOIN entries e ON e.issue = i.id \
                         WHERE i.organization_id = ?1 AND e.kind = 'event' AND e.at >= ?2 AND e.at < ?3 \
                         AND e.author_kind <> '{tracker}' \
                         AND json_extract(e.body, '$.type') = 'statusChanged' \
                         AND json_extract(e.body, '$.to') IN ({closed_statuses}) \
                         AND json_extract(e.body, '$.from') NOT IN ({closed_statuses}) \
                         GROUP BY i.owner_kind, i.owner_id, e.author_kind, e.author"
                    ),
                ),
            ] {
                let mut statement = transaction.prepare(&sql).map_err(failed)?;
                let found = statement
                    .query_map(params![organization.as_str(), from_ms, to_ms], |row| {
                        Ok((
                            [row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?],
                            row.get::<_, i64>(4)?,
                        ))
                    })
                    .map_err(failed)?
                    .collect::<Result<Vec<([String; 4], i64)>, _>>()
                    .map_err(failed)?;
                for (key, count) in found {
                    let count = u32::try_from(count).map_err(|_| unreadable("activity count"))?;
                    let entry = counts.entry(key).or_default();
                    if closed {
                        entry.1 = count;
                    } else {
                        entry.0 = count;
                    }
                }
            }
            counts
                .into_iter()
                .map(|([owner_kind, owner_id, actor_kind, actor_id], (created, closed))| {
                    Ok(IssueActivity {
                        owner: owner_from(organization.as_str(), &owner_kind, &owner_id)?,
                        actor: actor(&actor_kind, &actor_id)?,
                        created,
                        closed,
                    })
                })
                .collect()
        })
    }

    fn children(
        &self,
        owner: Owner,
        project: ProjectId,
        parent: IssueId,
        above: u32,
        limit: usize,
    ) -> IssueFuture<'_, Option<NumberPage>> {
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            match read_id(&transaction, &owner, &parent)? {
                Some(issue) if issue.project == project => {}
                _ => return Ok(None),
            }
            let (organization, kind, id) = owner_values(&owner);
            let mut issues = rows(
                &transaction,
                &format!(
                    "SELECT {} FROM issues \
                     WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND parent = ?4 \
                     AND number > ?5 ORDER BY number LIMIT ?6",
                    columns("")
                ),
                params![
                    organization,
                    kind,
                    id,
                    parent.as_str(),
                    above,
                    i64::try_from(limit.saturating_add(1)).unwrap_or(i64::MAX),
                ],
            )?;
            let complete = issues.len() <= limit;
            issues.truncate(limit);
            Ok(Some(NumberPage { issues, complete }))
        })
    }

    fn page(
        &self,
        owner: Owner,
        id: IssueId,
        before: Option<EntryId>,
        limit: usize,
    ) -> IssueFuture<'_, Option<(Issue, Vec<Entry>)>> {
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            let Some(issue) = read_id(&transaction, &owner, &id)? else {
                return Ok(None);
            };
            if let Some(before) = &before {
                let own: bool = transaction
                    .query_row(
                        "SELECT EXISTS (SELECT 1 FROM entries WHERE id = ?1 AND issue = ?2)",
                        params![before.as_str(), id.as_str()],
                        |row| row.get(0),
                    )
                    .map_err(failed)?;
                if !own {
                    return Ok(None);
                }
            }
            let entries = entries_in(&transaction, &owner, &id, before.as_ref(), limit)?;
            Ok(Some((issue, entries)))
        })
    }

    fn entries(
        &self,
        owner: Owner,
        id: IssueId,
        before: Option<EntryId>,
        limit: usize,
    ) -> IssueFuture<'_, Vec<Entry>> {
        self.run(move |connection| entries_in(connection, &owner, &id, before.as_ref(), limit))
    }

    fn entry(
        &self,
        owner: Owner,
        id: IssueId,
        entry_id: EntryId,
    ) -> IssueFuture<'_, Option<Entry>> {
        self.run(move |connection| read_one_entry(connection, &owner, &id, &entry_id))
    }

    fn commit(
        &self,
        owner: Owner,
        base: u64,
        change: Change,
        entries: Vec<Entry>,
    ) -> IssueFuture<'_, Result<Issue, CommitRefusal>> {
        self.write(move |transaction| commit_in(transaction, &owner, base, change, entries))
    }

    fn commit_decided(
        &self,
        owner: Owner,
        base: u64,
        change: Change,
        entries: Vec<Entry>,
        decided: Decided,
    ) -> IssueFuture<'_, Result<Issue, CommitRefusal>> {
        self.write(move |transaction| {
            let Some(stored) = read_id(transaction, &owner, &change.issue.id)? else {
                return Ok(Err(CommitRefusal::Missing));
            };
            if !decided_holds(&stored, &decided) {
                return Ok(Err(CommitRefusal::Stale));
            }
            commit_in(transaction, &owner, base, change, entries)
        })
    }

    fn append(
        &self,
        owner: Owner,
        entry: Entry,
        by: Appender,
        asked: Option<AskedFor>,
    ) -> IssueFuture<'_, Result<Entry, CommitRefusal>> {
        self.write(move |transaction| append_in(transaction, &owner, entry, by, asked))
    }

    fn lead_assignment_open(
        &self,
        owner: Owner,
        issue: IssueId,
        assignment: AssignmentId,
    ) -> IssueFuture<'_, bool> {
        self.run(move |connection| {
            connection
                .query_row(
                    "SELECT EXISTS (SELECT 1 FROM assignments a JOIN issues i ON i.id = a.issue \
                     WHERE a.assignment_id = ?1 AND a.issue = ?2 AND a.role = 'lead' \
                     AND a.ended_at IS NULL AND i.organization_id = ?3 AND i.owner_kind = ?4 \
                     AND i.owner_id = ?5)",
                    params![
                        assignment.0,
                        issue.as_str(),
                        owner.organization().as_str(),
                        owner.subject().kind(),
                        owner.subject().id()
                    ],
                    |row| row.get(0),
                )
                .map_err(failed)
        })
    }

    fn assigned_to(&self, thread: ThreadId) -> IssueFuture<'_, Vec<(Owner, Issue)>> {
        self.run(move |connection| {
            let mut statement = connection
                .prepare(&format!(
                    "SELECT i.organization_id, i.owner_kind, i.owner_id, {} FROM issues i \
                     JOIN assignments a ON a.issue = i.id \
                     WHERE a.thread = ?1 AND a.ended_at IS NULL ORDER BY i.change_seq DESC",
                    columns("i")
                ))
                .map_err(failed)?;
            let found = statement
                .query_map(params![thread.as_str()], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        stored_at(row, 3)?,
                    ))
                })
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            found
                .into_iter()
                .map(|(organization, kind, id, row)| {
                    Ok((
                        owner_from(&organization, &kind, &id)?,
                        issue(connection, row)?,
                    ))
                })
                .collect()
        })
    }

    fn assignments(&self, owner: Owner, id: IssueId) -> IssueFuture<'_, Vec<AssignmentRecord>> {
        self.run(move |connection| {
            let mut statement = connection
                .prepare(
                    "SELECT a.assignment_id, a.thread, a.role, a.started_at, a.ended_at, a.end_reason \
                     FROM assignments a JOIN issues i ON i.id = a.issue \
                     WHERE i.organization_id = ?1 AND i.owner_kind = ?2 AND i.owner_id = ?3 AND a.issue = ?4 \
                     ORDER BY a.started_at, a.assignment_id",
                )
                .map_err(failed)?;
            let found = statement
                .query_map(
                    params![
                        owner.organization().as_str(),
                        owner.subject().kind(),
                        owner.subject().id(),
                        id.as_str()
                    ],
                    |row| {
                        Ok((
                            row.get::<_, i64>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, String>(2)?,
                            row.get::<_, i64>(3)?,
                            row.get::<_, Option<i64>>(4)?,
                            row.get::<_, Option<String>>(5)?,
                        ))
                    },
                )
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            found
                .into_iter()
                .map(|(assignment_id, thread, role, started_at, ended_at, reason)| {
                    let ended = match ended_at.zip(reason) {
                        None => None,
                        Some((at, reason)) => Some((
                            at,
                            EndReason::parse(&reason).ok_or_else(|| unreadable("end reason"))?,
                        )),
                    };
                    Ok(AssignmentRecord {
                        assignment: Assignment {
                            id: Some(AssignmentId(assignment_id)),
                            thread: ThreadId::new(&thread).map_err(|_| unreadable("thread"))?,
                            role: Role::parse(&role).ok_or_else(|| unreadable("role"))?,
                            started_at,
                        },
                        ended,
                    })
                })
                .collect()
        })
    }
}

fn schema() -> Result<Schema, OpenError> {
    Schema::new(DEFINITION)?
        .with_upgrades(&UPGRADES)?
        .starting_again_before(4)
}

fn reset(path: &Path) -> std::io::Result<()> {
    let mut journal = path.as_os_str().to_owned();
    journal.push("-journal");
    match std::fs::remove_file(PathBuf::from(journal)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    std::fs::remove_file(path)
}

#[cfg(test)]
#[path = "../../tests/infrastructure/store.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/infrastructure/store_version.rs"]
mod version_tests;
