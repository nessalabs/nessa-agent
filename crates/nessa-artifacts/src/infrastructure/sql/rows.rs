use crate::application::{
    Artifact, ArtifactOwner, ArtifactVersion, ArtifactWrite, AuditAction, AuditEntry, ChatLink,
    LinkedArtifact,
};
use crate::application::{Changed, Folder, ListedFolder, RecordsError, StoredFile};
use crate::domain::{BlobName, FirstLine, FoldedName, FolderId, Place, ProjectId};
use nessa_agent_domain::{
    agent_execution::{executions::ExecutionId, leases::LeaseId},
    common::value_objects::{MediaType, Sha256Digest},
};
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, ArtifactName, ArtifactReplacement, ArtifactSource, PublishedFile},
};
use nessa_auth_ports::domain::{AppNamespace, OrganizationId, Owner, OwnerRef};
use nessa_conversation_core::ConversationId;
use nessa_data::{params, Row, Tx};
use nessa_types::app_identity::ExtensionAppId;
use std::collections::HashMap;

pub(super) const HEAD: &str =
    "id, organization, owner_kind, owner, app, name, made_in, created_at, change, newest, held,
    folder, project, renamed";

pub(super) struct Head {
    pub id: ArtifactId,
    pub owner: ArtifactOwner,
    pub name: ArtifactName,
    pub made_in: Option<ConversationId>,
    pub created_at_ms: u64,
    pub change: u64,
    pub newest: u32,
    pub held: u64,
    pub place: Place,
    pub renamed: bool,
}

impl Head {
    pub fn changed(&self) -> Changed {
        Changed {
            id: self.id,
            change: self.change,
        }
    }
}

pub(super) struct Kept {
    pub artifact: ArtifactId,
    pub version: u32,
    pub change: u64,
}

pub(super) fn corrupt(what: &str) -> RecordsError {
    RecordsError::Corrupt(format!("artifacts: {what}"))
}

pub(super) fn artifact_id(text: &str) -> Result<ArtifactId, RecordsError> {
    ArtifactId::parse(text).map_err(|_| corrupt("an artifact id"))
}

pub(super) fn blob(text: &str) -> Result<BlobName, RecordsError> {
    BlobName::parse(text).ok_or_else(|| corrupt("a file name"))
}

pub(super) fn conversation(text: &str) -> Result<ConversationId, RecordsError> {
    ConversationId::new(text).map_err(|_| corrupt("a conversation id"))
}

pub(super) fn name(text: String) -> Result<ArtifactName, RecordsError> {
    ArtifactName::new(text).map_err(|_| corrupt("an artifact name"))
}

pub(super) fn person(row: &Row, first: usize) -> Result<ActionContext, RecordsError> {
    ActionContext::new(
        row.get::<String>(first)?,
        row.get::<String>(first + 1)?,
        row.get::<String>(first + 2)?,
    )
    .map_err(|_| corrupt("who acted"))
}

pub(super) fn owned_by(row: &Row, first: usize) -> Result<Owner, RecordsError> {
    let organization =
        OrganizationId::new(row.get::<String>(first)?).map_err(|_| corrupt("an organization"))?;
    let subject = OwnerRef::parse(
        &row.get::<String>(first + 1)?,
        &row.get::<String>(first + 2)?,
    )
    .ok_or_else(|| corrupt("an owner"))?;
    Ok(Owner::new(organization, subject))
}

pub(super) fn owner(row: &Row, first: usize) -> Result<ArtifactOwner, RecordsError> {
    Ok(ArtifactOwner {
        owner: owned_by(row, first)?,
        app: AppNamespace::parse(&row.get::<String>(first + 3)?)
            .map_err(|_| corrupt("the app an artifact belongs to"))?,
    })
}

pub(super) fn head(row: &Row) -> Result<Head, RecordsError> {
    Ok(Head {
        id: artifact_id(&row.get::<String>(0)?)?,
        owner: owner(row, 1)?,
        name: name(row.get(5)?)?,
        made_in: row
            .get::<Option<String>>(6)?
            .map(|text| conversation(&text))
            .transpose()?,
        created_at_ms: row.get(7)?,
        change: row.get(8)?,
        newest: row.get(9)?,
        held: row.get(10)?,
        place: place(row.get(11)?, row.get(12)?)?,
        renamed: row.get::<u64>(13)? != 0,
    })
}

pub(super) fn kept(row: &Row) -> Result<Kept, RecordsError> {
    Ok(Kept {
        artifact: artifact_id(&row.get::<String>(0)?)?,
        version: row.get(1)?,
        change: row.get(2)?,
    })
}

pub(super) fn file(row: &Row, first: usize) -> Result<PublishedFile, RecordsError> {
    let digest =
        Sha256Digest::parse(&row.get::<String>(first)?).map_err(|_| corrupt("a digest"))?;
    let media_type =
        MediaType::parse(&row.get::<String>(first + 1)?).map_err(|_| corrupt("a media type"))?;
    PublishedFile::new(digest, media_type, row.get(first + 2)?).map_err(|_| corrupt("a size"))
}

pub(super) fn newest_file(tx: &mut dyn Tx, head: &Head) -> Result<PublishedFile, RecordsError> {
    let row = tx
        .query_opt(
            "SELECT digest, media_type, size FROM versions WHERE artifact = ? AND number = ?",
            params![head.id.to_string(), head.newest],
        )?
        .ok_or_else(|| corrupt("an artifact with no newest version"))?;
    file(&row, 0)
}

pub(super) fn insert_version(
    tx: &mut dyn Tx,
    id: &ArtifactId,
    number: u32,
    write: &ArtifactWrite,
    file: &StoredFile,
) -> Result<(), RecordsError> {
    let draft = &write.version;
    let (source, lease, turn, app) = match &draft.source {
        ArtifactSource::Lease { lease, turn } => (
            "lease",
            Some(lease.as_str()),
            turn.as_ref().map(ExecutionId::as_str),
            None,
        ),
        ArtifactSource::Person => ("person", None, None, None),
        ArtifactSource::App { app } => ("app", None, None, Some(app.as_str())),
    };
    let replaced = write.ask.replaced().map(|replaced| {
        replaced
            .overridden()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(",")
    });
    let folded = file.first_line.as_ref().map(FirstLine::folded);
    tx.execute(
        "INSERT INTO versions(artifact, number, blob, digest, media_type, size, source, lease,
                              turn, app, recorded_at, replaced, comment, heading, heading_folded)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![
            id.to_string(),
            number,
            file.blob.to_string(),
            file.digest.to_string(),
            draft.media_type.as_str(),
            file.size,
            source,
            lease,
            turn,
            app,
            draft.recorded_at_ms,
            replaced,
            write.ask.comment().map(|comment| comment.to_string()),
            file.first_line.as_ref().map(FirstLine::as_str),
            folded.as_ref().map(FoldedName::as_str)
        ],
    )?;
    for (position, person) in std::iter::once(&draft.author)
        .chain(&draft.contributors)
        .enumerate()
    {
        tx.execute(
            "INSERT INTO version_people(artifact, number, position, principal, surface, request)
             VALUES (?, ?, ?, ?, ?, ?)",
            params![
                id.to_string(),
                number,
                position as u64,
                person.principal_id(),
                person.surface_id(),
                person.request_id()
            ],
        )?;
    }
    Ok(())
}

pub(super) fn source(row: &Row, first: usize) -> Result<ArtifactSource, RecordsError> {
    match row.get::<String>(first)?.as_str() {
        "lease" => Ok(ArtifactSource::Lease {
            lease: LeaseId::new(row.get::<String>(first + 1)?).map_err(|_| corrupt("a lease"))?,
            turn: row
                .get::<Option<String>>(first + 2)?
                .map(ExecutionId::new)
                .transpose()
                .map_err(|_| corrupt("a turn"))?,
        }),
        "person" => Ok(ArtifactSource::Person),
        "app" => Ok(ArtifactSource::App {
            app: ExtensionAppId::new(row.get::<String>(first + 3)?)
                .map_err(|_| corrupt("an app"))?,
        }),
        _ => Err(corrupt("a source")),
    }
}

fn replacement(text: &str) -> Result<ArtifactReplacement, RecordsError> {
    let blocks = if text.is_empty() {
        Vec::new()
    } else {
        text.split(',')
            .map(str::parse)
            .collect::<Result<_, _>>()
            .map_err(|_| corrupt("a replacement"))?
    };
    ArtifactReplacement::from_overridden(blocks).map_err(|_| corrupt("a replacement"))
}

pub(super) fn versions(
    tx: &mut dyn Tx,
    id: &ArtifactId,
    only: Option<u32>,
) -> Result<Vec<(ArtifactVersion, BlobName)>, RecordsError> {
    let (first, last) = only.map_or((0, u32::MAX), |number| (number, number));
    let mut people: HashMap<u32, Vec<ActionContext>> = HashMap::new();
    for row in tx.query(
        "SELECT number, principal, surface, request FROM version_people
         WHERE artifact = ? AND number BETWEEN ? AND ? ORDER BY number, position",
        params![id.to_string(), first, last],
    )? {
        people
            .entry(row.get(0)?)
            .or_default()
            .push(person(&row, 1)?);
    }
    tx.query(
        "SELECT number, blob, digest, media_type, size, source, lease, turn, app, recorded_at,
                replaced, comment, heading
         FROM versions WHERE artifact = ? AND number BETWEEN ? AND ? ORDER BY number",
        params![id.to_string(), first, last],
    )?
    .iter()
    .map(|row| {
        let who = people.remove(&row.get(0)?).unwrap_or_default();
        version(row, 0, who)
    })
    .collect()
}

fn version(
    row: &Row,
    first: usize,
    people: Vec<ActionContext>,
) -> Result<(ArtifactVersion, BlobName), RecordsError> {
    let mut people = people.into_iter();
    let author = people
        .next()
        .ok_or_else(|| corrupt("a version with no author"))?;
    Ok((
        ArtifactVersion {
            number: row.get(first)?,
            file: file(row, first + 2)?,
            source: source(row, first + 5)?,
            author,
            contributors: people.collect(),
            recorded_at_ms: row.get(first + 9)?,
            replaced: row
                .get::<Option<String>>(first + 10)?
                .map(|text| replacement(&text))
                .transpose()?,
            comment: row
                .get::<Option<String>>(first + 11)?
                .map(|text| artifact_id(&text))
                .transpose()?,
            first_line: first_line(row, first + 12)?,
        },
        blob(&row.get::<String>(first + 1)?)?,
    ))
}

pub(super) fn first_line(row: &Row, at: usize) -> Result<Option<FirstLine>, RecordsError> {
    row.get::<Option<String>>(at)?
        .map(|text| FirstLine::new(&text).ok_or_else(|| corrupt("a first line")))
        .transpose()
}

pub(super) fn newest_first_line(
    tx: &mut dyn Tx,
    head: &Head,
) -> Result<Option<FirstLine>, RecordsError> {
    let row = tx
        .query_opt(
            "SELECT heading FROM versions WHERE artifact = ? AND number = ?",
            params![head.id.to_string(), head.newest],
        )?
        .ok_or_else(|| corrupt("an artifact with no newest version"))?;
    first_line(&row, 0)
}

fn shown(head: Head, newest: ArtifactVersion) -> Artifact {
    Artifact {
        id: head.id,
        owner: head.owner,
        name: head.name,
        renamed: head.renamed,
        place: head.place,
        made_in: head.made_in,
        created_at_ms: head.created_at_ms,
        change: head.change,
        held: head.held,
        newest,
    }
}

pub(super) fn read_head(tx: &mut dyn Tx, id: &ArtifactId) -> Result<Option<Head>, RecordsError> {
    tx.query_opt(
        &format!("SELECT {HEAD} FROM artifacts WHERE id = ?"),
        params![id.to_string()],
    )?
    .map(|row| head(&row))
    .transpose()
}

pub(super) fn artifact(tx: &mut dyn Tx, id: &ArtifactId) -> Result<Option<Artifact>, RecordsError> {
    match read_head(tx, id)? {
        Some(head) => {
            let (newest, _) = versions(tx, id, Some(head.newest))?
                .pop()
                .ok_or_else(|| corrupt("an artifact with no newest version"))?;
            Ok(Some(shown(head, newest)))
        }
        None => Ok(None),
    }
}

pub(super) fn in_chat(
    tx: &mut dyn Tx,
    conversation: &ConversationId,
) -> Result<Vec<LinkedArtifact>, RecordsError> {
    let mut people: HashMap<String, Vec<ActionContext>> = HashMap::new();
    for row in tx.query(
        "SELECT version_people.artifact, version_people.principal, version_people.surface,
                version_people.request
         FROM links JOIN artifacts ON artifacts.id = links.artifact
         JOIN version_people ON version_people.artifact = artifacts.id
                            AND version_people.number = artifacts.newest
         WHERE links.conversation = ?
         ORDER BY version_people.artifact, version_people.position",
        params![conversation.to_string()],
    )? {
        people
            .entry(row.get(0)?)
            .or_default()
            .push(person(&row, 1)?);
    }
    tx.query(
        "SELECT artifacts.id, artifacts.organization, artifacts.owner_kind, artifacts.owner, artifacts.app,
                artifacts.name, artifacts.made_in, artifacts.created_at, artifacts.change,
                artifacts.newest, artifacts.held, artifacts.folder,
                artifacts.project, artifacts.renamed, versions.number, versions.blob,
                versions.digest, versions.media_type, versions.size, versions.source,
                versions.lease, versions.turn, versions.app, versions.recorded_at,
                versions.replaced, versions.comment, versions.heading, links.name,
                links.linked_at
         FROM links JOIN artifacts ON artifacts.id = links.artifact
         JOIN versions ON versions.artifact = artifacts.id AND versions.number = artifacts.newest
         WHERE links.conversation = ? ORDER BY artifacts.seq",
        params![conversation.to_string()],
    )?
    .iter()
    .map(|row| {
        let head = head(row)?;
        let who = people.remove(&head.id.to_string()).unwrap_or_default();
        let (newest, _) = version(row, 14, who)?;
        Ok(LinkedArtifact {
            link: ChatLink {
                conversation: conversation.clone(),
                name: row.get::<Option<String>>(27)?.map(name).transpose()?,
                linked_at_ms: row.get(28)?,
            },
            artifact: shown(head, newest),
        })
    })
    .collect()
}

pub(super) fn published(
    tx: &mut dyn Tx,
    conversation: &ConversationId,
    file: &PublishedFile,
) -> Result<Option<(ArtifactVersion, BlobName)>, RecordsError> {
    let found = tx.query_opt(
        "SELECT versions.artifact, versions.number
         FROM links JOIN versions ON versions.artifact = links.artifact
         WHERE links.conversation = ? AND versions.digest = ? AND versions.media_type = ?
           AND versions.size = ?
         ORDER BY versions.artifact, versions.number LIMIT 1",
        params![
            conversation.to_string(),
            file.digest().to_string(),
            file.media_type().as_str(),
            file.size()
        ],
    )?;
    match found {
        Some(row) => {
            let id = artifact_id(&row.get::<String>(0)?)?;
            Ok(versions(tx, &id, Some(row.get(1)?))?.pop())
        }
        None => Ok(None),
    }
}

pub(super) fn chats(tx: &mut dyn Tx, id: &ArtifactId) -> Result<Vec<ChatLink>, RecordsError> {
    tx.query(
        "SELECT conversation, name, linked_at FROM links
         WHERE artifact = ? ORDER BY linked_at, conversation",
        params![id.to_string()],
    )?
    .iter()
    .map(|row| {
        Ok(ChatLink {
            conversation: conversation(&row.get::<String>(0)?)?,
            name: row.get::<Option<String>>(1)?.map(name).transpose()?,
            linked_at_ms: row.get(2)?,
        })
    })
    .collect()
}

pub(super) fn audit(tx: &mut dyn Tx, id: &ArtifactId) -> Result<Vec<AuditEntry>, RecordsError> {
    tx.query(
        "SELECT action, conversation, chat_deleted, principal, surface, request, at, before_text,
                after_text, change
         FROM audit WHERE artifact = ? ORDER BY position",
        params![id.to_string()],
    )?
    .iter()
    .map(|row| {
        let action: String = row.get(0)?;
        Ok(AuditEntry {
            action: AuditAction::ALL
                .into_iter()
                .find(|known| known.as_str() == action)
                .ok_or_else(|| corrupt("an audit action"))?,
            artifact: *id,
            change: row.get(9)?,
            conversation: row
                .get::<Option<String>>(1)?
                .map(|text| conversation(&text))
                .transpose()?,
            chat_deleted: row.get(2)?,
            by: person(row, 3)?,
            at_ms: row.get(6)?,
            before: row.get(7)?,
            after: row.get(8)?,
        })
    })
    .collect()
}

pub(super) fn folder_id(text: &str) -> Result<FolderId, RecordsError> {
    FolderId::parse(text).ok_or_else(|| corrupt("a folder id"))
}

pub(super) fn project(text: Option<String>) -> Result<Option<ProjectId>, RecordsError> {
    text.map(|text| ProjectId::new(text).ok_or_else(|| corrupt("a project")))
        .transpose()
}

pub(super) fn place(folder: Option<String>, top_of: Option<String>) -> Result<Place, RecordsError> {
    match folder {
        Some(folder) => Ok(Place::Folder(folder_id(&folder)?)),
        None => Ok(Place::top_of(project(top_of)?)),
    }
}

pub(super) fn listed_folder(row: &Row) -> Result<ListedFolder, RecordsError> {
    let kept_in: Option<String> = row.get(6)?;
    Ok(ListedFolder {
        seq: row.get(8)?,
        folder: Folder {
            id: folder_id(&row.get::<String>(0)?)?,
            owner: owned_by(row, 1)?,
            name: name(row.get(4)?)?,
            place: place(row.get(5)?, kept_in.clone())?,
            project: project(kept_in)?,
            change: row.get(7)?,
        },
    })
}
