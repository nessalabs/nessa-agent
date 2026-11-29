//! Where issues are kept: one private SQLite file (`issues.sqlite3`,
//! `issues.sql`). Every write is one transaction, and a commit lands only
//! while the issue's stored version is the one the change was made from.
use crate::application::{
    CommitRefusal, DecisionRecord, IssueFilter, IssueFuture, IssueStore, NewIssue, Opening,
    PolicyAnswer, PolicyUnavailable, ProjectSource, StoreError, ThreadAction, ThreadFacts,
};
use crate::domain::{
    Actor, Assignment, AssignmentRecord, Change, CommentBody, DecisionRef, Description, EndReason,
    Entry, EntryId, EntryKind, ExternalIssue, ExternalProject, ExternalSource, Intent, Issue,
    IssueEvent, IssueId, IssueNumber, Label, Labels, Owner, Priority, ProjectId, Role, Status,
    ThreadId, Title,
};
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_local_database::{
    rusqlite::{params, Connection, OptionalExtension, Row, Transaction},
    OpenError, Schema,
};
use serde_json::{json, Value};
use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError},
};

const DEFINITION: &str = include_str!("issues.sql");
const COLUMNS: &str = "id, number, project, title, description, status, priority, labels, \
                       parent, external, created_by_kind, created_by, created_at, updated_at, version";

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
}

fn failed(error: nessa_local_database::rusqlite::Error) -> StoreError {
    tracing::warn!(%error, "the issue store did not answer");
    StoreError::Unavailable
}

fn unreadable(what: &str) -> StoreError {
    tracing::warn!(what, "a stored issue does not read back");
    StoreError::Unavailable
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

fn external_json(external: &[ExternalIssue]) -> String {
    Value::Array(
        external
            .iter()
            .map(|link| json!({"source": link.source().as_str(), "reference": link.reference()}))
            .collect(),
    )
    .to_string()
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
}

fn stored(row: &Row<'_>) -> nessa_local_database::rusqlite::Result<Stored> {
    Ok(Stored {
        id: row.get(0)?,
        number: row.get(1)?,
        project: row.get(2)?,
        title: row.get(3)?,
        description: row.get(4)?,
        status: row.get(5)?,
        priority: row.get(6)?,
        labels: row.get(7)?,
        parent: row.get(8)?,
        external: row.get(9)?,
        created_by_kind: row.get(10)?,
        created_by: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
        version: row.get(14)?,
    })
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
    let external: Vec<Value> =
        serde_json::from_str(&row.external).map_err(|_| unreadable("external"))?;
    let external = external
        .iter()
        .map(|link| {
            ExternalIssue::parse(
                link["source"].as_str().unwrap_or_default(),
                link["reference"].as_str().unwrap_or_default(),
            )
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(bad)?;
    let mut statement = connection
        .prepare(
            "SELECT thread, role, started_at FROM assignments \
             WHERE issue = ?1 AND ended_at IS NULL ORDER BY started_at, rowid",
        )
        .map_err(failed)?;
    let open = statement
        .query_map(params![row.id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })
        .map_err(failed)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(failed)?;
    let mut lead = None;
    let mut helpers = Vec::new();
    for (thread, role, started_at) in open {
        let assignment = Assignment {
            thread: ThreadId::new(&thread).map_err(bad)?,
            role: Role::parse(&role).ok_or_else(|| unreadable("role"))?,
            started_at,
        };
        match assignment.role {
            Role::Lead => lead = Some(assignment),
            Role::Helper => helpers.push(assignment),
        }
    }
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
        version: u64::try_from(row.version).map_err(|_| unreadable("version"))?,
        lead,
        helpers,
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
                "SELECT {COLUMNS} FROM issues \
                 WHERE organization_id = ?1 AND owner_id = ?2 AND {clause} = ?3"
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

fn event_json(event: &IssueEvent) -> Value {
    match event {
        IssueEvent::Opened => json!({"type": "opened"}),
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
        "opened" => IssueEvent::Opened,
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
             created_by = ?11, updated_at = ?12, version = ?13 WHERE id = ?1 AND version = ?14",
            params![
                issue.id.as_str(),
                issue.project.as_str(),
                issue.title.as_str(),
                issue.description.as_str(),
                issue.status.as_str(),
                issue.priority.as_str(),
                labels_json(&issue.labels),
                issue.parent.as_ref().map(IssueId::as_str),
                external_json(&issue.external),
                created_by_kind,
                created_by,
                issue.updated_at,
                i64::try_from(issue.version).map_err(|_| StoreError::Unavailable)?,
                i64::try_from(issue.version.saturating_sub(1))
                    .map_err(|_| StoreError::Unavailable)?,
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
        Opening::InNessaProject => {
            let sourced: bool = transaction
                .query_row(
                    "SELECT EXISTS (SELECT 1 FROM project_sources \
                     WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3)",
                    params![
                        owner.organization().as_str(),
                        owner.principal().as_str(),
                        new.issue.project.as_str()
                    ],
                    |row| row.get(0),
                )
                .map_err(failed)?;
            Ok(sourced.then_some(CommitRefusal::SourcedElsewhere))
        }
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

impl IssueStore for LocalIssueStore {
    fn create(&self, owner: Owner, new: NewIssue) -> IssueFuture<'_, Result<Issue, CommitRefusal>> {
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            if let Some(refusal) = opening_refused(&transaction, &owner, &new)? {
                return Ok(Err(refusal));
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
                mut issue,
                opened,
                only_if,
            } = new;
            issue.number = IssueNumber::new(u32::try_from(number).map_err(|_| StoreError::Unavailable)?)
                .map_err(|_| StoreError::Unavailable)?;
            let (created_by_kind, created_by) = actor_parts(&issue.created_by);
            transaction
                .execute(
                    &format!(
                        "INSERT INTO issues (organization_id, owner_id, {COLUMNS}) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)"
                    ),
                    params![
                        owner.organization().as_str(),
                        owner.principal().as_str(),
                        issue.id.as_str(),
                        number,
                        issue.project.as_str(),
                        issue.title.as_str(),
                        issue.description.as_str(),
                        issue.status.as_str(),
                        issue.priority.as_str(),
                        labels_json(&issue.labels),
                        issue.parent.as_ref().map(IssueId::as_str),
                        external_json(&issue.external),
                        created_by_kind,
                        created_by,
                        issue.created_at,
                        issue.updated_at,
                        i64::try_from(issue.version).map_err(|_| StoreError::Unavailable)?,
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
            insert_entry(&transaction, &opened)?;
            transaction.commit().map_err(failed)?;
            Ok(Ok(issue))
        })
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
                        "SELECT {COLUMNS} FROM issues \
                         WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3 \
                         AND mirror_source = ?4 AND mirror_reference = ?5"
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
                    "SELECT {COLUMNS}, mirror_source, mirror_reference FROM issues \
                     WHERE organization_id = ?1 AND owner_id = ?2 AND project = ?3 \
                     AND mirror_source IS NOT NULL \
                     AND status NOT IN ('done', 'canceled') ORDER BY number"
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
                        let source: String = row.get(15)?;
                        let reference: String = row.get(16)?;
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
        self.run(move |connection| read_where(connection, &owner, "id", &id.as_str()))
    }

    fn read_number(&self, owner: Owner, number: IssueNumber) -> IssueFuture<'_, Option<Issue>> {
        self.run(move |connection| read_where(connection, &owner, "number", &number.get()))
    }

    fn list(&self, owner: Owner, filter: IssueFilter, limit: usize) -> IssueFuture<'_, Vec<Issue>> {
        self.run(move |connection| {
            let mut statement = connection
                .prepare(&format!(
                    "SELECT {COLUMNS} FROM issues \
                     WHERE organization_id = ?1 AND owner_id = ?2 \
                     AND (?3 IS NULL OR project = ?3) \
                     AND (?4 IS NULL OR status = ?4) \
                     AND (?5 OR status NOT IN ('done', 'canceled')) \
                     ORDER BY updated_at DESC, number DESC LIMIT ?6"
                ))
                .map_err(failed)?;
            let rows = statement
                .query_map(
                    params![
                        owner.organization().as_str(),
                        owner.principal().as_str(),
                        filter.project.as_ref().map(ProjectId::as_str),
                        filter.status.map(Status::as_str),
                        filter.include_closed || filter.status.is_some(),
                        i64::try_from(limit).unwrap_or(i64::MAX),
                    ],
                    stored,
                )
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            rows.into_iter().map(|row| issue(connection, row)).collect()
        })
    }

    fn entries(
        &self,
        owner: Owner,
        id: IssueId,
        before: Option<EntryId>,
        limit: usize,
    ) -> IssueFuture<'_, Vec<Entry>> {
        self.run(move |connection| {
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
                        before.as_ref().map(EntryId::as_str),
                        i64::try_from(limit).unwrap_or(i64::MAX),
                    ],
                    entry,
                )
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            rows.reverse();
            rows.into_iter().map(read_entry).collect()
        })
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
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            let stored: Option<i64> = transaction
                .query_row(
                    "SELECT version FROM issues WHERE organization_id = ?1 AND owner_id = ?2 AND id = ?3",
                    params![
                        owner.organization().as_str(),
                        owner.principal().as_str(),
                        change.issue.id.as_str()
                    ],
                    |row| row.get(0),
                )
                .optional()
                .map_err(failed)?;
            match stored {
                None => return Ok(Err(CommitRefusal::Missing)),
                Some(version) if u64::try_from(version).ok() != Some(base) => {
                    return Ok(Err(CommitRefusal::Stale))
                }
                Some(_) => {}
            }
            if change.issue.version != base + 1 || write_issue(&transaction, &change.issue)? != 1 {
                return Ok(Err(CommitRefusal::Stale));
            }
            let now = change.issue.updated_at;
            for (assignment, reason) in &change.ended {
                transaction
                    .execute(
                        "UPDATE assignments SET ended_at = ?3, end_reason = ?4 \
                         WHERE issue = ?1 AND thread = ?2 AND ended_at IS NULL",
                        params![
                            change.issue.id.as_str(),
                            assignment.thread.as_str(),
                            now,
                            reason.as_str()
                        ],
                    )
                    .map_err(failed)?;
            }
            for assignment in change.issue.assigned() {
                transaction
                    .execute(
                        "INSERT INTO assignments (issue, thread, role, started_at) \
                         SELECT ?1, ?2, ?3, ?4 WHERE NOT EXISTS (SELECT 1 FROM assignments \
                         WHERE issue = ?1 AND thread = ?2 AND ended_at IS NULL)",
                        params![
                            change.issue.id.as_str(),
                            assignment.thread.as_str(),
                            assignment.role.as_str(),
                            assignment.started_at
                        ],
                    )
                    .map_err(failed)?;
            }
            for entry in &entries {
                insert_entry(&transaction, entry)?;
            }
            transaction.commit().map_err(failed)?;
            Ok(Ok(change.issue))
        })
    }

    fn append(
        &self,
        owner: Owner,
        entry: Entry,
        holder: Option<ThreadId>,
    ) -> IssueFuture<'_, Result<(), CommitRefusal>> {
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            let found: Option<String> = transaction
                .query_row(
                    "SELECT status FROM issues WHERE organization_id = ?1 AND owner_id = ?2 AND id = ?3",
                    params![
                        owner.organization().as_str(),
                        owner.principal().as_str(),
                        entry.issue.as_str()
                    ],
                    |row| row.get(0),
                )
                .optional()
                .map_err(failed)?;
            if found.is_none() {
                return Ok(Err(CommitRefusal::Missing));
            }
            if let Some(thread) = &holder {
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
            }
            insert_entry(&transaction, &entry)?;
            transaction.commit().map_err(failed)?;
            Ok(Ok(()))
        })
    }

    fn assigned_to(&self, thread: ThreadId) -> IssueFuture<'_, Vec<(Owner, Issue)>> {
        self.run(move |connection| {
            let mut statement = connection
                .prepare(&format!(
                    "SELECT i.organization_id, i.owner_id, {} FROM issues i \
                     JOIN assignments a ON a.issue = i.id \
                     WHERE a.thread = ?1 AND a.ended_at IS NULL ORDER BY i.updated_at DESC",
                    COLUMNS
                        .split(", ")
                        .map(|column| format!("i.{}", column.trim()))
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
                .map_err(failed)?;
            let rows = statement
                .query_map(params![thread.as_str()], |row| {
                    let organization: String = row.get(0)?;
                    let principal: String = row.get(1)?;
                    let rest = Stored {
                        id: row.get(2)?,
                        number: row.get(3)?,
                        project: row.get(4)?,
                        title: row.get(5)?,
                        description: row.get(6)?,
                        status: row.get(7)?,
                        priority: row.get(8)?,
                        labels: row.get(9)?,
                        parent: row.get(10)?,
                        external: row.get(11)?,
                        created_by_kind: row.get(12)?,
                        created_by: row.get(13)?,
                        created_at: row.get(14)?,
                        updated_at: row.get(15)?,
                        version: row.get(16)?,
                    };
                    Ok((organization, principal, rest))
                })
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            rows.into_iter()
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
                    "SELECT a.thread, a.role, a.started_at, a.ended_at, a.end_reason \
                     FROM assignments a JOIN issues i ON i.id = a.issue \
                     WHERE i.organization_id = ?1 AND i.owner_id = ?2 AND a.issue = ?3 \
                     ORDER BY a.started_at, a.rowid",
                )
                .map_err(failed)?;
            let rows = statement
                .query_map(
                    params![
                        owner.organization().as_str(),
                        owner.principal().as_str(),
                        id.as_str()
                    ],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, i64>(2)?,
                            row.get::<_, Option<i64>>(3)?,
                            row.get::<_, Option<String>>(4)?,
                        ))
                    },
                )
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            rows.into_iter()
                .map(|(thread, role, started_at, ended_at, reason)| {
                    let ended = match ended_at.zip(reason) {
                        None => None,
                        Some((at, reason)) => Some((
                            at,
                            EndReason::parse(&reason).ok_or_else(|| unreadable("end reason"))?,
                        )),
                    };
                    Ok(AssignmentRecord {
                        assignment: Assignment {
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
