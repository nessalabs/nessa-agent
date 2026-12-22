use crate::application::{
    Artifact, ArtifactVersion, ArtifactWrite, AuditAction, AuditEntry, ChatLink, LinkedArtifact,
};
use crate::application::{RecordsError, StoredFile};
use crate::domain::BlobName;
use nessa_auth::domain::{OrganizationId, Owner, OwnerRef};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, ArtifactName, ArtifactReplacement, ArtifactSource, PublishedFile},
};
use nessa_sdk::domain::{
    agent_execution::{executions::ExecutionId, leases::LeaseId},
    common::value_objects::{MediaType, Sha256Digest},
};
use nessa_sql::{params, Row, Tx};
use nessa_types::app_identity::ExtensionAppId;
use std::collections::HashMap;

pub(super) const HEAD: &str =
    "id, organization, owner_kind, owner, name, made_in, created_at, change, newest, held";

pub(super) struct Head {
    pub id: ArtifactId,
    pub owner: Owner,
    pub name: ArtifactName,
    pub made_in: Option<ConversationId>,
    pub created_at_ms: u64,
    pub change: u64,
    pub newest: u32,
    pub held: u64,
}

pub(super) struct Kept {
    pub artifact: ArtifactId,
    pub version: u32,
    pub change: u64,
}

fn corrupt(what: &str) -> RecordsError {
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

fn name(text: String) -> Result<ArtifactName, RecordsError> {
    ArtifactName::new(text).map_err(|_| corrupt("an artifact name"))
}

fn person(row: &Row, first: usize) -> Result<ActionContext, RecordsError> {
    ActionContext::new(
        row.get::<String>(first)?,
        row.get::<String>(first + 1)?,
        row.get::<String>(first + 2)?,
    )
    .map_err(|_| corrupt("who acted"))
}

pub(super) fn head(row: &Row) -> Result<Head, RecordsError> {
    let organization =
        OrganizationId::new(row.get::<String>(1)?).map_err(|_| corrupt("an organization"))?;
    let subject = OwnerRef::parse(&row.get::<String>(2)?, &row.get::<String>(3)?)
        .ok_or_else(|| corrupt("an owner"))?;
    Ok(Head {
        id: artifact_id(&row.get::<String>(0)?)?,
        owner: Owner::new(organization, subject),
        name: name(row.get(4)?)?,
        made_in: row
            .get::<Option<String>>(5)?
            .map(|text| conversation(&text))
            .transpose()?,
        created_at_ms: row.get(6)?,
        change: row.get(7)?,
        newest: row.get(8)?,
        held: row.get(9)?,
    })
}

pub(super) fn kept(row: &Row) -> Result<Kept, RecordsError> {
    Ok(Kept {
        artifact: artifact_id(&row.get::<String>(0)?)?,
        version: row.get(1)?,
        change: row.get(2)?,
    })
}

fn file(row: &Row, first: usize) -> Result<PublishedFile, RecordsError> {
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
    tx.execute(
        "INSERT INTO versions(artifact, number, blob, digest, media_type, size, source, lease,
                              turn, app, recorded_at, replaced, comment)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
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
            write.ask.comment().map(|comment| comment.to_string())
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

fn source(row: &Row, first: usize) -> Result<ArtifactSource, RecordsError> {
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
                replaced, comment
         FROM versions WHERE artifact = ? AND number BETWEEN ? AND ? ORDER BY number",
        params![id.to_string(), first, last],
    )?
    .iter()
    .map(|row| {
        let number = row.get(0)?;
        let mut who = people.remove(&number).unwrap_or_default().into_iter();
        let author = who
            .next()
            .ok_or_else(|| corrupt("a version with no author"))?;
        Ok((
            ArtifactVersion {
                number,
                file: file(row, 2)?,
                source: source(row, 5)?,
                author,
                contributors: who.collect(),
                recorded_at_ms: row.get(9)?,
                replaced: row
                    .get::<Option<String>>(10)?
                    .map(|text| replacement(&text))
                    .transpose()?,
                comment: row
                    .get::<Option<String>>(11)?
                    .map(|text| artifact_id(&text))
                    .transpose()?,
            },
            blob(&row.get::<String>(1)?)?,
        ))
    })
    .collect()
}

fn complete(tx: &mut dyn Tx, head: Head) -> Result<Artifact, RecordsError> {
    let (newest, _) = versions(tx, &head.id, Some(head.newest))?
        .pop()
        .ok_or_else(|| corrupt("an artifact with no newest version"))?;
    Ok(Artifact {
        id: head.id,
        owner: head.owner,
        name: head.name,
        made_in: head.made_in,
        created_at_ms: head.created_at_ms,
        change: head.change,
        held: head.held,
        newest,
    })
}

pub(super) fn artifact(tx: &mut dyn Tx, id: &ArtifactId) -> Result<Option<Artifact>, RecordsError> {
    let row = tx.query_opt(
        &format!("SELECT {HEAD} FROM artifacts WHERE id = ?"),
        params![id.to_string()],
    )?;
    match row {
        Some(row) => {
            let head = head(&row)?;
            complete(tx, head).map(Some)
        }
        None => Ok(None),
    }
}

pub(super) fn in_chat(
    tx: &mut dyn Tx,
    conversation: &ConversationId,
) -> Result<Vec<LinkedArtifact>, RecordsError> {
    let rows = tx.query(
        &format!(
            "SELECT {}, links.name, links.linked_at
             FROM links JOIN artifacts ON artifacts.id = links.artifact
             WHERE links.conversation = ? ORDER BY links.linked_at, links.artifact",
            HEAD.split(", ")
                .map(|column| format!("artifacts.{column}"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        params![conversation.to_string()],
    )?;
    rows.iter()
        .map(|row| {
            let head = head(row)?;
            Ok(LinkedArtifact {
                link: ChatLink {
                    conversation: conversation.clone(),
                    name: row.get::<Option<String>>(10)?.map(name).transpose()?,
                    linked_at_ms: row.get(11)?,
                },
                artifact: complete(tx, head)?,
            })
        })
        .collect()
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
