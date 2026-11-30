//! Where issues are kept: one private SQLite file (`issues.sqlite3`,
//! `issues.sql`). Every write is one `BEGIN IMMEDIATE` transaction, so one
//! write lands at a time: a commit lands only while the issue's stored
//! version is the one the change was made from, the tree rules are checked
//! on the links as they stand, and each issue the write changes takes the
//! next number of its owner's change counter (`IssueTimeline.tla`,
//! `IssueTree.tla`, `IssueLifecycle.tla`).
//!
//! [`insert_issue`] and [`commit_in`] are the two writes every path takes,
//! the tracker's too, inside a transaction its caller opened.
use crate::application::{
    Appender, CommitRefusal, DecisionRecord, IssueCursor, IssueFilter, IssueFuture, IssuePage,
    IssueStore, NewIssue, NumberPage, Opening, PolicyAnswer, PolicyUnavailable, ProjectSource,
    StoreError, ThreadAction, ThreadFacts,
};
use crate::domain::{
    Actor, Assignment, AssignmentId, AssignmentRecord, Change, CommentBody, DecisionRef,
    Description, EndReason, Entry, EntryId, EntryKind, ExternalIssue, ExternalProject,
    ExternalSource, Intent, Issue, IssueEvent, IssueId, IssueNumber, Label, Labels, OpenedValues,
    Owner, Priority, ProjectId, Role, Status, Tally, ThreadId, Title,
};
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_local_database::{
    rusqlite::{params, Connection, OptionalExtension, Row, Transaction, TransactionBehavior},
    OpenError, Schema,
};
use serde_json::{json, Value};
use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError},
};

const DEFINITION: &str = include_str!("issues.sql");
const COLUMNS: [&str; 19] = [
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
];
/// Walks up or down the tree stop here, so links a bug left looping
/// cannot run a query for ever. Well above [`Issue::MAX_DEPTH`].
const WALK_LIMIT: u32 = 64;

/// The issue columns, each behind `alias.` when one is given.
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
    /// Open the database at `path`, in a private directory owned by this OS
    /// user, creating it when absent.
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        let connection = nessa_local_database::open(path, &Schema::new(DEFINITION)?)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    fn run<T: Send + 'static>(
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

    /// Run `work` in one write transaction, committed only when it answers
    /// `Ok(Ok(_))`; a refusal or a failure writes nothing.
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

/// A write transaction that holds the write lock from its first statement,
/// so what it reads is what it writes over (`BEGIN IMMEDIATE`).
pub(crate) fn begin(connection: &mut Connection) -> Result<Transaction<'_>, StoreError> {
    connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(failed)
}

fn failed(error: nessa_local_database::rusqlite::Error) -> StoreError {
    tracing::warn!(%error, "the issue store did not answer");
    StoreError::Unavailable
}

fn unreadable(what: &str) -> StoreError {
    tracing::warn!(what, "a stored issue does not read back");
    StoreError::Unavailable
}

fn int(value: u64) -> Result<i64, StoreError> {
    i64::try_from(value).map_err(|_| StoreError::Unavailable)
}

fn actor_parts(actor: &Actor) -> (&'static str, &str) {
    match actor {
        Actor::Person(person) => ("person", person.as_str()),
        Actor::Thread(thread) => ("thread", thread.as_str()),
        Actor::Tracker(source) => ("tracker", source.as_str()),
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

fn external_from(value: &Value) -> Option<Vec<ExternalIssue>> {
    value
        .as_array()?
        .iter()
        .map(|link| {
            ExternalIssue::parse(link["source"].as_str()?, link["reference"].as_str()?).ok()
        })
        .collect()
}

fn labels_json(labels: &Labels) -> String {
    label_values(labels).to_string()
}

/// A row as it is stored, before it is read back into an issue.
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
}

/// The issue columns of `row`, starting at column `at`.
fn stored_at(row: &Row<'_>, at: usize) -> nessa_local_database::rusqlite::Result<Stored> {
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
    })
}

fn stored(row: &Row<'_>) -> nessa_local_database::rusqlite::Result<Stored> {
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
    let external = external_from(&external).ok_or_else(|| unreadable("external"))?;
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
    let children: i64 = connection
        .prepare("SELECT count(*) FROM issues WHERE parent = ?1")
        .and_then(|mut statement| statement.query_row(params![row.id], |r| r.get(0)))
        .map_err(failed)?;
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
        created_by: actor(&row.created_by_kind, &row.created_by)?,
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
            entries: count(row.entry_count, "entry count")?,
            last_entry_at: row.last_entry_at,
        },
    })
}

fn read_where(
    connection: &Connection,
    owner: &Owner,
    clause: &str,
    value: &dyn nessa_local_database::rusqlite::ToSql,
) -> Result<Option<Issue>, StoreError> {
    let row = connection
        .query_row(
            &format!(
                "SELECT {} FROM issues \
                 WHERE organization_id = ?1 AND owner_id = ?2 AND {clause} = ?3",
                columns("")
            ),
            params![
                owner.organization().as_str(),
                owner.principal().as_str(),
                value
            ],
            stored,
        )
        .optional()
        .map_err(failed)?;
    row.map(|row| issue(connection, row)).transpose()
}

fn read_id(
    connection: &Connection,
    owner: &Owner,
    id: &IssueId,
) -> Result<Option<Issue>, StoreError> {
    read_where(connection, owner, "id", &id.as_str())
}

fn rows(
    connection: &Connection,
    sql: &str,
    values: &[&dyn nessa_local_database::rusqlite::ToSql],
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

/// The store's incarnation, minted with the file.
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
            "SELECT change_seq FROM issue_meta WHERE organization_id = ?1 AND owner_id = ?2",
            params![owner.organization().as_str(), owner.principal().as_str()],
            |row| row.get(0),
        )
        .optional()
        .map_err(failed)?;
    Ok(IssueCursor {
        incarnation: incarnation(connection)?,
        change_seq: u64::try_from(newest.unwrap_or(0)).map_err(|_| unreadable("head"))?,
    })
}

/// The next number of `owner`'s change counter, taken inside the write
/// transaction: higher than every number already committed, and never
/// handed out twice.
fn next_seq(transaction: &Transaction<'_>, owner: &Owner) -> Result<i64, StoreError> {
    transaction
        .query_row(
            "INSERT INTO issue_meta (organization_id, owner_id, change_seq) VALUES (?1, ?2, 1) \
             ON CONFLICT (organization_id, owner_id) DO UPDATE SET change_seq = change_seq + 1 \
             RETURNING change_seq",
            params![owner.organization().as_str(), owner.principal().as_str()],
            |row| row.get(0),
        )
        .map_err(failed)
}

/// Give `issue` its next change number: a reader-visible part of it moved.
/// Give `issue` the next change number, and note `at` as when a reader
/// last saw it change: every change a reader sees goes through here, so
/// a closed issue's cutoff (`by_number`) reads it, whatever changed.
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

/// Write `entries` on `issue` and count them on it.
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

/// Whether `project` takes its issues from an outside tracker.
fn sourced(
    transaction: &Transaction<'_>,
    owner: &Owner,
    project: &ProjectId,
) -> Result<bool, StoreError> {
    transaction
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM project_sources \
             WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3)",
            params![
                owner.organization().as_str(),
                owner.principal().as_str(),
                project.as_str()
            ],
            |row| row.get(0),
        )
        .map_err(failed)
}

/// Why `moving` (or a new issue, when `None`) may not go under `parent` in
/// `project`, read on the links as they stand in this transaction
/// (`issue-tree.md`): the parent must be the owner's, in the same project,
/// not under `moving`, and the deepest issue that moves must stay within
/// [`Issue::MAX_DEPTH`] levels.
fn parent_refused(
    transaction: &Transaction<'_>,
    owner: &Owner,
    project: &ProjectId,
    parent: &IssueId,
    moving: Option<&IssueId>,
) -> Result<Option<CommitRefusal>, StoreError> {
    let found: Option<String> = transaction
        .query_row(
            "SELECT project FROM issues WHERE organization_id = ?1 AND owner_id = ?2 AND id = ?3",
            params![
                owner.organization().as_str(),
                owner.principal().as_str(),
                parent.as_str()
            ],
            |row| row.get(0),
        )
        .optional()
        .map_err(failed)?;
    let Some(parent_project) = found else {
        return Ok(Some(CommitRefusal::Missing));
    };
    if parent_project != project.as_str() {
        return Ok(Some(CommitRefusal::ParentOtherProject));
    }
    // The parent and every issue above it, the parent at depth 1.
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
    if loops {
        return Ok(Some(CommitRefusal::ParentCycle));
    }
    // How many levels hang under the issue that moves.
    let height: i64 = match moving {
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
    };
    if depth + 1 + height > i64::from(Issue::MAX_DEPTH) {
        return Ok(Some(CommitRefusal::ParentTooDeep));
    }
    Ok(None)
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

/// A parent as an event keeps it: absent (`null`) or an issue id. A key
/// left out entirely is unreadable, not "no parent".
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
            "INSERT INTO entries (id, issue, at, author_kind, author, kind, body) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                entry.id.as_str(),
                entry.issue.as_str(),
                entry.at,
                author_kind,
                author,
                kind,
                body.to_string()
            ],
        )
        .map_err(failed)?;
    Ok(())
}

fn entry(
    row: &Row<'_>,
) -> nessa_local_database::rusqlite::Result<(String, String, i64, String, String, String, String)> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
    ))
}

fn read_entry(
    (id, issue, at, author_kind, author, kind, body): (
        String,
        String,
        i64,
        String,
        String,
        String,
        String,
    ),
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
        author: actor(&author_kind, &author)?,
        kind,
    })
}

fn write_issue(transaction: &Transaction<'_>, issue: &Issue) -> Result<usize, StoreError> {
    let (created_by_kind, created_by) = actor_parts(&issue.created_by);
    transaction
        .execute(
            "UPDATE issues SET project = ?2, title = ?3, description = ?4, status = ?5, \
             priority = ?6, labels = ?7, parent = ?8, external = ?9, created_by_kind = ?10, \
             created_by = ?11, updated_at = ?12, version = ?13, description_source_bytes = ?15 \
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
                external_values(&issue.external).to_string(),
                created_by_kind,
                created_by,
                issue.updated_at,
                int(issue.version)?,
                int(issue.version.saturating_sub(1))?,
                issue.description_source_bytes.map(int).transpose()?,
            ],
        )
        .map_err(failed)
}

/// Why a new issue may no longer open, read in the transaction that would
/// insert it.
fn opening_refused(
    transaction: &Transaction<'_>,
    owner: &Owner,
    new: &NewIssue,
) -> Result<Option<CommitRefusal>, StoreError> {
    match &new.only_if {
        Opening::Mirror { .. } => Ok(None),
        // Every top-level issue in a tracked project is a mirror; under a
        // parent, an issue is Nessa's own anywhere (decision 8).
        Opening::InNessaProject => Ok((new.issue.parent.is_none()
            && sourced(transaction, owner, &new.issue.project)?)
        .then_some(CommitRefusal::SourcedElsewhere)),
        Opening::Split {
            parent,
            version,
            lead,
        } => {
            let stored: Option<(i64, String)> = transaction
                .query_row(
                    "SELECT version, status FROM issues \
                     WHERE organization_id = ?1 AND owner_id = ?2 AND id = ?3",
                    params![
                        owner.organization().as_str(),
                        owner.principal().as_str(),
                        parent.as_str()
                    ],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(failed)?;
            let Some((stored, status)) = stored else {
                return Ok(Some(CommitRefusal::Missing));
            };
            let open = Status::parse(&status).is_some_and(|status| !status.is_closed());
            if u64::try_from(stored).ok() != Some(*version) || !open {
                return Ok(Some(CommitRefusal::Stale));
            }
            let leads: bool = transaction
                .query_row(
                    "SELECT EXISTS (SELECT 1 FROM assignments WHERE issue = ?1 \
                     AND thread = ?2 AND role = 'lead' AND ended_at IS NULL)",
                    params![parent.as_str(), lead.as_str()],
                    |row| row.get(0),
                )
                .map_err(failed)?;
            Ok((!leads).then_some(CommitRefusal::Stale))
        }
    }
}

/// Open `issue`'s assignments that are not open yet.
fn open_assignments(transaction: &Transaction<'_>, issue: &Issue) -> Result<(), StoreError> {
    for assignment in issue.assigned() {
        transaction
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
    }
    Ok(())
}

/// Insert a new issue in the caller's write transaction, while
/// `new.only_if` and the tree rules still hold: its number, its first
/// change number, its lead's assignment, its `opened` entry, and on its
/// parent a `subIssueOpened` entry and a new change number. Every path
/// that opens an issue takes this, the tracker's too.
pub(crate) fn insert_issue(
    transaction: &Transaction<'_>,
    owner: &Owner,
    new: NewIssue,
) -> Result<Result<Issue, CommitRefusal>, StoreError> {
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
             WHERE organization_id = ?1 AND owner_id = ?2",
            params![owner.organization().as_str(), owner.principal().as_str()],
            |row| row.get(0),
        )
        .map_err(failed)?;
    let NewIssue {
        issue,
        opened,
        only_if,
    } = new;
    let number = IssueNumber::new(u32::try_from(number).map_err(|_| StoreError::Unavailable)?)
        .map_err(|_| StoreError::Unavailable)?;
    let (created_by_kind, created_by) = actor_parts(&issue.created_by);
    let seq = next_seq(transaction, owner)?;
    transaction
        .execute(
            &format!(
                "INSERT INTO issues (organization_id, owner_id, {}) VALUES \
                 (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, 0, 0)",
                columns("")
            ),
            params![
                owner.organization().as_str(),
                owner.principal().as_str(),
                issue.id.as_str(),
                number.get(),
                issue.project.as_str(),
                issue.title.as_str(),
                issue.description.as_str(),
                issue.status.as_str(),
                issue.priority.as_str(),
                labels_json(&issue.labels),
                issue.parent.as_ref().map(IssueId::as_str),
                external_values(&issue.external).to_string(),
                created_by_kind,
                created_by,
                issue.created_at,
                issue.updated_at,
                int(issue.version)?,
                seq,
                issue.description_source_bytes.map(int).transpose()?,
            ],
        )
        .map_err(failed)?;
    if let Opening::Mirror { of } = &only_if {
        transaction
            .execute(
                "UPDATE issues SET mirror_source = ?1, mirror_reference = ?2 WHERE id = ?3",
                params![of.source().as_str(), of.reference(), issue.id.as_str()],
            )
            .map_err(failed)?;
    }
    open_assignments(transaction, &issue)?;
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

/// End `ended`'s assignments on `issue`, and recall the comments owed to
/// any of them: the relay withdraws or re-owes those notes.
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
        }
    }
    Ok(())
}

/// Store a change made from version `base` in the caller's write
/// transaction: refused while the stored version is no longer `base`, or
/// a new parent breaks the tree rules, or the issue would become a
/// top-level issue of Nessa's own in a tracked project. It ends and opens
/// assignments, recalls comments owed to an ended lead, writes `entries`,
/// and gives the issue a new change number; a parent change gives the old
/// and the new parent one each, since their child counts moved. Every
/// path that changes an issue takes this, the tracker's too.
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
    end_assignments(transaction, &change.issue.id, &change.ended, now)?;
    open_assignments(transaction, &change.issue)?;
    add_entries(transaction, &change.issue.id, &entries)?;
    stamp(transaction, owner, &change.issue.id, now)?;
    if let Some((from, to)) = moved {
        for parent in [from, to].into_iter().flatten() {
            stamp(transaction, owner, &parent, now)?;
        }
    }
    read_id(transaction, owner, &change.issue.id)?
        .map(Ok)
        .ok_or(StoreError::Unavailable)
}

/// Append an entry that changes no field, in the caller's write
/// transaction. A thread's is written only while it holds an open
/// assignment; a person's comment is owed to the open lead's assignment.
fn append_in(
    transaction: &Transaction<'_>,
    owner: &Owner,
    entry: Entry,
    by: Appender,
) -> Result<Result<(), CommitRefusal>, StoreError> {
    let found: bool = transaction
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM issues \
             WHERE organization_id = ?1 AND owner_id = ?2 AND id = ?3)",
            params![
                owner.organization().as_str(),
                owner.principal().as_str(),
                entry.issue.as_str()
            ],
            |row| row.get(0),
        )
        .map_err(failed)?;
    if !found {
        return Ok(Err(CommitRefusal::Missing));
    }
    let owed = match &by {
        Appender::Thread(thread) => {
            let holds: bool = transaction
                .query_row(
                    "SELECT EXISTS (SELECT 1 FROM assignments \
                     WHERE issue = ?1 AND thread = ?2 AND ended_at IS NULL)",
                    params![entry.issue.as_str(), thread.as_str()],
                    |row| row.get(0),
                )
                .map_err(failed)?;
            if !holds {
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
    };
    add_entries(transaction, &entry.issue, std::slice::from_ref(&entry))?;
    if let Some((assignment, thread, person, surface)) = owed {
        transaction
            .execute(
                "INSERT INTO issue_note_outbox (entry_id, organization_id, owner_id, issue, \
                 assignment_id, thread, actor_principal, actor_surface, state, next_attempt_at, \
                 attempts, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'owed', ?9, 0, ?9)",
                params![
                    entry.id.as_str(),
                    owner.organization().as_str(),
                    owner.principal().as_str(),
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
    Ok(Ok(()))
}

fn owner_values(owner: &Owner) -> (String, String) {
    (
        owner.organization().as_str().to_owned(),
        owner.principal().as_str().to_owned(),
    )
}

/// The newest `limit` entries of `id` older than `before`, oldest first.
fn entries_in(
    connection: &Connection,
    owner: &Owner,
    id: &IssueId,
    before: Option<&EntryId>,
    limit: usize,
) -> Result<Vec<Entry>, StoreError> {
    let mut statement = connection
        .prepare(
            "SELECT e.id, e.issue, e.at, e.author_kind, e.author, e.kind, e.body \
             FROM entries e JOIN issues i ON i.id = e.issue \
             WHERE i.organization_id = ?1 AND i.owner_id = ?2 AND e.issue = ?3 \
             AND (?4 IS NULL OR e.seq < (SELECT seq FROM entries WHERE id = ?4 AND issue = ?3)) \
             ORDER BY e.seq DESC LIMIT ?5",
        )
        .map_err(failed)?;
    let mut rows = statement
        .query_map(
            params![
                owner.organization().as_str(),
                owner.principal().as_str(),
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

    fn mirror_of(
        &self,
        owner: Owner,
        project: ProjectId,
        of: ExternalIssue,
    ) -> IssueFuture<'_, Option<Issue>> {
        self.run(move |connection| {
            let row = connection
                .query_row(
                    &format!(
                        "SELECT {} FROM issues \
                         WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3 \
                         AND mirror_source = ?4 AND mirror_reference = ?5",
                        columns("")
                    ),
                    params![
                        owner.organization().as_str(),
                        owner.principal().as_str(),
                        project.as_str(),
                        of.source().as_str(),
                        of.reference(),
                    ],
                    stored,
                )
                .optional()
                .map_err(failed)?;
            row.map(|row| issue(connection, row)).transpose()
        })
    }

    fn open_mirrors(
        &self,
        owner: Owner,
        project: ProjectId,
    ) -> IssueFuture<'_, Vec<(ExternalIssue, Issue)>> {
        self.run(move |connection| {
            let mut statement = connection
                .prepare(&format!(
                    "SELECT {}, mirror_source, mirror_reference FROM issues \
                     WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3 \
                     AND mirror_source IS NOT NULL \
                     AND status NOT IN ('done', 'canceled') ORDER BY number",
                    columns("")
                ))
                .map_err(failed)?;
            let rows = statement
                .query_map(
                    params![
                        owner.organization().as_str(),
                        owner.principal().as_str(),
                        project.as_str(),
                    ],
                    |row| {
                        let source: String = row.get(COLUMNS.len())?;
                        let reference: String = row.get(COLUMNS.len() + 1)?;
                        Ok((source, reference, stored(row)?))
                    },
                )
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            rows.into_iter()
                .map(|(source, reference, row)| {
                    let of = ExternalIssue::parse(&source, &reference)
                        .map_err(|_| unreadable("mirror"))?;
                    Ok((of, issue(connection, row)?))
                })
                .collect()
        })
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
                        "INSERT INTO policy_decisions (organization_id, owner_id, issue, \
                         issue_version, thread, action, role, closed, decision, policy_ids, at) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                        params![
                            record.owner.organization().as_str(),
                            record.owner.principal().as_str(),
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
                     WHERE organization_id = ?1 AND owner_id = ?2 AND issue = ?3 ORDER BY seq",
                )
                .map_err(failed)?;
            type Row = (i64, String, String, String, bool, String, String, i64);
            let rows: Vec<Row> = statement
                .query_map(
                    params![
                        owner.organization().as_str(),
                        owner.principal().as_str(),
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
            // The head and the page in one read: nothing commits between.
            let transaction = connection.transaction().map_err(failed)?;
            let head = head_in(&transaction, &owner)?;
            let resumes = before.as_ref().filter(|before| {
                before.incarnation == head.incarnation && before.change_seq <= head.change_seq
            });
            let restarted = before.is_some() && resumes.is_none();
            let (organization, principal) = owner_values(&owner);
            let below = resumes.map(|before| int(before.change_seq)).transpose()?;
            let mut issues = rows(
                &transaction,
                &format!(
                    "SELECT {} FROM issues \
                     WHERE organization_id = ?1 AND owner_id = ?2 \
                     AND (?3 IS NULL OR project = ?3) \
                     AND (?4 IS NULL OR status = ?4) \
                     AND (?5 OR status NOT IN ('done', 'canceled')) \
                     AND (?6 IS NULL OR change_seq < ?6) \
                     ORDER BY change_seq DESC LIMIT ?7",
                    columns("")
                ),
                params![
                    organization,
                    principal,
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
        project: ProjectId,
        after: u64,
        limit: usize,
    ) -> IssueFuture<'_, Vec<Issue>> {
        self.run(move |connection| {
            let (organization, principal) = owner_values(&owner);
            rows(
                connection,
                &format!(
                    "SELECT {} FROM issues \
                     WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3 \
                     AND change_seq > ?4 ORDER BY change_seq LIMIT ?5",
                    columns("")
                ),
                params![
                    organization,
                    principal,
                    project.as_str(),
                    int(after)?,
                    i64::try_from(limit).unwrap_or(i64::MAX),
                ],
            )
        })
    }

    fn by_number(
        &self,
        owner: Owner,
        project: ProjectId,
        above: u32,
        closed_since: Option<i64>,
        limit: usize,
    ) -> IssueFuture<'_, NumberPage> {
        self.run(move |connection| {
            let (organization, principal) = owner_values(&owner);
            let mut issues = rows(
                connection,
                &format!(
                    "SELECT {} FROM issues \
                     WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3 \
                     AND number > ?4 \
                     AND (status NOT IN ('done', 'canceled') \
                          OR (?5 IS NOT NULL AND max(updated_at, changed_at) >= ?5)) \
                     ORDER BY number LIMIT ?6",
                    columns("")
                ),
                params![
                    organization,
                    principal,
                    project.as_str(),
                    above,
                    closed_since,
                    i64::try_from(limit.saturating_add(1)).unwrap_or(i64::MAX),
                ],
            )?;
            let complete = issues.len() <= limit;
            issues.truncate(limit);
            Ok(NumberPage { issues, complete })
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
        self.run(move |connection| {
            connection
                .query_row(
                    "SELECT e.id, e.issue, e.at, e.author_kind, e.author, e.kind, e.body \
                     FROM entries e JOIN issues i ON i.id = e.issue \
                     WHERE i.organization_id = ?1 AND i.owner_id = ?2 AND e.issue = ?3 AND e.id = ?4",
                    params![
                        owner.organization().as_str(),
                        owner.principal().as_str(),
                        id.as_str(),
                        entry_id.as_str(),
                    ],
                    entry,
                )
                .optional()
                .map_err(failed)?
                .map(read_entry)
                .transpose()
        })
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

    fn append(
        &self,
        owner: Owner,
        entry: Entry,
        by: Appender,
    ) -> IssueFuture<'_, Result<(), CommitRefusal>> {
        self.write(move |transaction| append_in(transaction, &owner, entry, by))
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
                     AND a.ended_at IS NULL AND i.organization_id = ?3 AND i.owner_id = ?4)",
                    params![
                        assignment.0,
                        issue.as_str(),
                        owner.organization().as_str(),
                        owner.principal().as_str()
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
                    "SELECT i.organization_id, i.owner_id, {} FROM issues i \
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
                        stored_at(row, 2)?,
                    ))
                })
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            found
                .into_iter()
                .map(|(organization, principal, row)| {
                    let owner = Owner::new(
                        OrganizationId::new(organization).map_err(|_| unreadable("owner"))?,
                        PrincipalId::new(principal).map_err(|_| unreadable("owner"))?,
                    );
                    Ok((owner, issue(connection, row)?))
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
                     WHERE i.organization_id = ?1 AND i.owner_id = ?2 AND a.issue = ?3 \
                     ORDER BY a.started_at, a.assignment_id",
                )
                .map_err(failed)?;
            let found = statement
                .query_map(
                    params![
                        owner.organization().as_str(),
                        owner.principal().as_str(),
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

    fn source(&self, owner: Owner, project: ProjectId) -> IssueFuture<'_, Option<ProjectSource>> {
        self.run(move |connection| {
            let row = connection
                .query_row(
                    "SELECT source, reference, synced_at FROM project_sources \
                     WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3",
                    params![
                        owner.organization().as_str(),
                        owner.principal().as_str(),
                        project.as_str()
                    ],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, Option<i64>>(2)?,
                        ))
                    },
                )
                .optional()
                .map_err(failed)?;
            row.map(|(source, reference, synced_at)| {
                Ok(ProjectSource {
                    project: ExternalProject::parse(&source, &reference)
                        .map_err(|_| unreadable("project source"))?,
                    synced_at,
                })
            })
            .transpose()
        })
    }

    fn set_source(
        &self,
        owner: Owner,
        project: ProjectId,
        source: Option<ExternalProject>,
    ) -> IssueFuture<'_, ()> {
        self.run(move |connection| {
            let key = params![
                owner.organization().as_str(),
                owner.principal().as_str(),
                project.as_str()
            ];
            match source {
                None => connection.execute(
                    "DELETE FROM project_sources \
                     WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3",
                    key,
                ),
                // Another outside project starts unread.
                Some(source) => connection.execute(
                    "INSERT INTO project_sources \
                     (organization_id, owner_id, project, source, reference, synced_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5, NULL) \
                     ON CONFLICT (organization_id, owner_id, project) DO UPDATE SET \
                     synced_at = CASE WHEN source = excluded.source \
                       AND reference = excluded.reference THEN synced_at END, \
                     source = excluded.source, reference = excluded.reference",
                    params![
                        owner.organization().as_str(),
                        owner.principal().as_str(),
                        project.as_str(),
                        source.source().as_str(),
                        source.reference(),
                    ],
                ),
            }
            .map_err(failed)?;
            Ok(())
        })
    }

    fn mark_synced(
        &self,
        owner: Owner,
        project: ProjectId,
        source: ExternalProject,
        at: i64,
    ) -> IssueFuture<'_, ()> {
        self.run(move |connection| {
            // Only while the project still takes its issues from `source`.
            connection
                .execute(
                    "UPDATE project_sources SET synced_at = ?6 \
                     WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3 \
                     AND source = ?4 AND reference = ?5",
                    params![
                        owner.organization().as_str(),
                        owner.principal().as_str(),
                        project.as_str(),
                        source.source().as_str(),
                        source.reference(),
                        at,
                    ],
                )
                .map_err(failed)?;
            Ok(())
        })
    }
}

#[cfg(test)]
#[path = "../../tests/infrastructure/store.rs"]
mod tests;
