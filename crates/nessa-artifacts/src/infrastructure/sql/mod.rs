mod blobs;
mod comments;
mod folders;
mod kept_pages;
mod library;
mod rows;
mod schema;

pub use schema::SCHEMA;

use crate::application::{
    owner_text, ArrangeAsk, Arranged, Artifact, ArtifactOwner, ArtifactVersion, ArtifactWrite,
    AuditAction, AuditEntry, Changed, ChatArtifacts, ChatLink, CommentWrite, CommentWritten,
    CommentsRead, FacetsBound, FencedChat, Folder, FolderAuditEntry, FolderWalk, Keeping, KeptPage,
    LibraryFacet, LibraryWalk, Linked, LinkedArtifact, ListedArtifact, ListedFolder, Marked,
    OpenedMark, PageKeep, Released, RemovedArtifact, RepliesRead, RequestScope, UnlinkBy,
    WriteRequest, WriteTarget, WritingChat, Written,
};
use crate::application::{ArtifactRecords, RecordsError, StoredFile};
use crate::domain::{
    BlobName, CommentId, FoldedName, FolderId, Place, ProjectId, Refusal, MAX_RECEIPTS,
};
use async_trait::async_trait;
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{is_document, ArtifactId, ArtifactName, PublishedFile},
};
use nessa_artifacts_core::{
    decide_link, decide_place, decide_release, decide_write, room_left, Arrangement, Held,
    LinkDecision, LinkFacts, PlaceFacts, Receipt, Release, ReleaseFacts, Room, RoomLeft, Standing,
    Target, WriteDecision,
};
use nessa_auth_ports::{
    application::{group_admin::GroupResources, ports::AccessError},
    domain::{GroupRefusal, OrganizationId, Owner},
};
use nessa_conversation_core::ConversationId;
use nessa_data::{params, Dialect, SqlError, SqlStore, Tx};
use rows::{Head, Kept};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};
use tokio::sync::Semaphore;

const SQLITE_CONCURRENT: usize = 4;
const POSTGRES_CONCURRENT: usize = 16;

#[derive(Clone)]
pub struct SqlArtifactRecords {
    store: SqlStore,
    blocking: Arc<Semaphore>,
}

impl From<SqlError> for RecordsError {
    fn from(error: SqlError) -> Self {
        match error {
            SqlError::Deposed => Self::Deposed,
            SqlError::Conversion(detail) | SqlError::Constraint(detail) => Self::Corrupt(detail),
            other => Self::Unavailable(other.to_string()),
        }
    }
}

impl SqlArtifactRecords {
    pub fn new(store: SqlStore) -> Self {
        let concurrent = match store.dialect() {
            Dialect::Postgres => POSTGRES_CONCURRENT,
            Dialect::Sqlite => SQLITE_CONCURRENT,
        };
        Self {
            store,
            blocking: Arc::new(Semaphore::new(concurrent)),
        }
    }

    pub fn restored(
        &self,
        fenced: &[FencedChat],
        to: Option<&Owner>,
        by: &ActionContext,
        at_ms: u64,
    ) -> Result<(), RecordsError> {
        self.store.write(|tx| {
            let mut quotas = QuotaBatch::default();
            for chat in fenced {
                release_fenced(tx, chat, by, at_ms, &mut quotas)?;
            }
            if let Some(to) = to {
                give_all(tx, to, by, at_ms, &mut quotas)?;
                folders::give_all(tx, to, by, at_ms)?;
            }
            quotas.apply(tx)
        })
    }

    async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&SqlStore) -> Result<T, RecordsError> + Send + 'static,
    ) -> Result<T, RecordsError> {
        let permit = self
            .blocking
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| RecordsError::Unavailable("closed".into()))?;
        let store = self.store.clone();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            work(&store)
        })
        .await
        .map_err(|error| RecordsError::Unavailable(error.to_string()))?
    }

    async fn write_with<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut dyn Tx) -> Result<T, RecordsError> + Send + 'static,
    ) -> Result<T, RecordsError> {
        self.run(move |store| store.write(work)).await
    }

    async fn read_with<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut dyn Tx) -> Result<T, RecordsError> + Send + 'static,
    ) -> Result<T, RecordsError> {
        self.run(move |store| store.read(work)).await
    }
}

impl GroupResources for SqlArtifactRecords {
    fn keeps(&self, owner: &Owner) -> Result<Option<GroupRefusal>, AccessError> {
        let owns: Result<bool, RecordsError> = self.store.read(|tx| {
            Ok(folders::owns_any(tx, owner)?
                || tx
                    .query_opt(
                        "SELECT id FROM artifacts
                         WHERE organization = ? AND owner_kind = ? AND owner = ? LIMIT 1",
                        params![
                            owner.organization().as_str(),
                            owner.subject().kind(),
                            owner.subject().id()
                        ],
                    )?
                    .is_some())
        });
        match owns {
            Ok(owns) => Ok(owns.then_some(GroupRefusal::OwnsResources)),
            Err(error) => {
                tracing::warn!(%error, "the artifact store did not answer");
                Err(AccessError::Unavailable)
            }
        }
    }
}

struct Event<'a> {
    conversation: Option<&'a ConversationId>,
    chat_deleted: bool,
    by: &'a ActionContext,
    at_ms: u64,
}

impl Event<'_> {
    fn keep(
        &self,
        tx: &mut dyn Tx,
        action: AuditAction,
        changed: Changed,
        before: Option<&str>,
        after: Option<&str>,
    ) -> Result<u64, RecordsError> {
        let kept = tx.query_one(
            "INSERT INTO audit(artifact, change, action, conversation, chat_deleted, principal, surface,
                               request, at, before_text, after_text)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING position",
            params![
                changed.id.to_string(),
                changed.change,
                action.as_str(),
                self.conversation.map(ToString::to_string),
                self.chat_deleted,
                self.by.principal_id(),
                self.by.surface_id(),
                self.by.request_id(),
                self.at_ms,
                before,
                after
            ],
        )?;
        Ok(kept.get(0)?)
    }
}

fn chat_scope(conversation: &ConversationId) -> String {
    format!("chat:{conversation}")
}

fn maker_scope(principal: &str) -> String {
    format!("maker:{principal}")
}

fn made_with(tx: &mut dyn Tx, principal: &str, request: &str) -> Result<bool, RecordsError> {
    Ok(tx
        .query_opt(
            "SELECT position FROM receipts WHERE scope = ? AND principal = ? AND request = ?",
            params![maker_scope(principal), principal, request],
        )?
        .is_some())
}

fn artifact_scope(id: &ArtifactId) -> String {
    format!("artifact:{id}")
}

fn request_scope(scope: &RequestScope) -> String {
    match scope {
        RequestScope::Chat(conversation) => chat_scope(conversation),
        RequestScope::Maker(principal) => maker_scope(principal),
        RequestScope::Artifact(id) => artifact_scope(id),
    }
}

fn lock_scope(tx: &mut dyn Tx, scope: &str) -> Result<bool, RecordsError> {
    let gone_at: Option<u64> = tx
        .query_one(
            "INSERT INTO scopes(scope, gone_at) VALUES (?, NULL)
             ON CONFLICT(scope) DO UPDATE SET gone_at = scopes.gone_at
             RETURNING gone_at",
            params![scope],
        )?
        .get(0)?;
    Ok(gone_at.is_some())
}

fn reachable(cursor: u64) -> u64 {
    cursor.min(i64::MAX as u64)
}

fn lock_artifact(tx: &mut dyn Tx, id: &ArtifactId) -> Result<Option<Head>, RecordsError> {
    tx.query_opt(
        &format!(
            "UPDATE artifacts SET change = change WHERE id = ? RETURNING {}",
            rows::HEAD
        ),
        params![id.to_string()],
    )?
    .map(|row| rows::head(&row))
    .transpose()
}

fn bump(tx: &mut dyn Tx, head: &Head) -> Result<Changed, RecordsError> {
    let change = head.change.saturating_add(1);
    tx.execute(
        "UPDATE artifacts SET change = ? WHERE id = ?",
        params![change, head.id.to_string()],
    )?;
    Ok(Changed {
        id: head.id,
        change,
    })
}

fn link_name(
    tx: &mut dyn Tx,
    conversation: &ConversationId,
    id: &ArtifactId,
) -> Result<Option<Option<String>>, RecordsError> {
    Ok(tx
        .query_opt(
            "SELECT name FROM links WHERE conversation = ? AND artifact = ?",
            params![conversation.to_string(), id.to_string()],
        )?
        .map(|row| row.get(0))
        .transpose()?)
}

fn linked_as(
    tx: &mut dyn Tx,
    conversation: &ConversationId,
    name: &ArtifactName,
) -> Result<Option<ArtifactId>, RecordsError> {
    tx.query_opt(
        "SELECT artifact FROM links WHERE conversation = ? AND name = ?",
        params![conversation.to_string(), name.as_str()],
    )?
    .map(|row| rows::artifact_id(&row.get::<String>(0)?))
    .transpose()
}

fn chat_links(tx: &mut dyn Tx, conversation: &ConversationId) -> Result<u64, RecordsError> {
    Ok(tx
        .query_one(
            "SELECT CAST(COUNT(*) AS BIGINT) FROM links WHERE conversation = ?",
            params![conversation.to_string()],
        )?
        .get(0)?)
}

fn made_held(tx: &mut dyn Tx, conversation: &ConversationId) -> Result<u64, RecordsError> {
    Ok(tx
        .query_opt(
            "SELECT held FROM chat_quotas WHERE conversation = ?",
            params![conversation.to_string()],
        )?
        .map(|row| row.get(0))
        .transpose()?
        .unwrap_or(0))
}

fn owner_held(tx: &mut dyn Tx, owner: &Owner) -> Result<u64, RecordsError> {
    Ok(tx
        .query_opt(
            "SELECT held FROM owner_quotas
             WHERE organization = ? AND owner_kind = ? AND owner = ?",
            params![
                owner.organization().as_str(),
                owner.subject().kind(),
                owner.subject().id()
            ],
        )?
        .map(|row| row.get(0))
        .transpose()?
        .unwrap_or(0))
}

fn add_chat_held_key(tx: &mut dyn Tx, id: &str, delta: u64) -> Result<(), RecordsError> {
    if delta == 0 {
        return Ok(());
    }
    tx.execute(
        "INSERT INTO chat_quotas(conversation, held) VALUES (?, ?)
         ON CONFLICT(conversation) DO UPDATE SET held = chat_quotas.held + excluded.held",
        params![id, delta],
    )?;
    Ok(())
}

fn sub_chat_held_key(tx: &mut dyn Tx, id: &str, delta: u64) -> Result<(), RecordsError> {
    if delta == 0 {
        return Ok(());
    }
    tx.execute(
        "UPDATE chat_quotas
         SET held = CASE WHEN held > ? THEN held - ? ELSE 0 END
         WHERE conversation = ?",
        params![delta, delta, id],
    )?;
    tx.execute(
        "DELETE FROM chat_quotas WHERE conversation = ? AND held = 0",
        params![id],
    )?;
    Ok(())
}

fn add_owner_held_key(
    tx: &mut dyn Tx,
    org: &str,
    kind: &str,
    id: &str,
    delta: u64,
) -> Result<(), RecordsError> {
    if delta == 0 {
        return Ok(());
    }
    tx.execute(
        "INSERT INTO owner_quotas(organization, owner_kind, owner, held) VALUES (?, ?, ?, ?)
         ON CONFLICT(organization, owner_kind, owner)
         DO UPDATE SET held = owner_quotas.held + excluded.held",
        params![org, kind, id, delta],
    )?;
    Ok(())
}

fn sub_owner_held_key(
    tx: &mut dyn Tx,
    org: &str,
    kind: &str,
    id: &str,
    delta: u64,
) -> Result<(), RecordsError> {
    if delta == 0 {
        return Ok(());
    }
    tx.execute(
        "UPDATE owner_quotas
         SET held = CASE WHEN held > ? THEN held - ? ELSE 0 END
         WHERE organization = ? AND owner_kind = ? AND owner = ?",
        params![delta, delta, org, kind, id],
    )?;
    tx.execute(
        "DELETE FROM owner_quotas
         WHERE organization = ? AND owner_kind = ? AND owner = ? AND held = 0",
        params![org, kind, id],
    )?;
    Ok(())
}

#[derive(Default)]
struct QuotaBatch {
    owners: BTreeMap<(String, String, String), i128>,
    chats: BTreeMap<String, i128>,
}

impl QuotaBatch {
    fn owner_key(owner: &Owner) -> (String, String, String) {
        (
            owner.organization().as_str().to_owned(),
            owner.subject().kind().to_owned(),
            owner.subject().id().to_owned(),
        )
    }

    fn add_owner(&mut self, owner: &Owner, delta: u64) {
        if delta > 0 {
            *self.owners.entry(Self::owner_key(owner)).or_default() += i128::from(delta);
        }
    }

    fn sub_owner(&mut self, owner: &Owner, delta: u64) {
        if delta > 0 {
            *self.owners.entry(Self::owner_key(owner)).or_default() -= i128::from(delta);
        }
    }

    fn add_chat(&mut self, conversation: &ConversationId, delta: u64) {
        if delta > 0 {
            *self.chats.entry(conversation.to_string()).or_default() += i128::from(delta);
        }
    }

    fn sub_chat(&mut self, conversation: &ConversationId, delta: u64) {
        if delta > 0 {
            *self.chats.entry(conversation.to_string()).or_default() -= i128::from(delta);
        }
    }

    fn owner_delta(&self, owner: &Owner) -> i128 {
        self.owners
            .get(&Self::owner_key(owner))
            .copied()
            .unwrap_or(0)
    }

    // Applies all coalesced quota deltas in deterministic key order (owner_quotas then chat_quotas)
    // only after all artifact rows in the transaction have been locked, preventing lock-order cycles.
    fn apply(self, tx: &mut dyn Tx) -> Result<(), RecordsError> {
        for ((org, kind, id), delta) in self.owners {
            if delta > 0 {
                add_owner_held_key(tx, &org, &kind, &id, delta as u64)?;
            } else if delta < 0 {
                sub_owner_held_key(tx, &org, &kind, &id, (-delta) as u64)?;
            }
        }
        for (chat, delta) in self.chats {
            if delta > 0 {
                add_chat_held_key(tx, &chat, delta as u64)?;
            } else if delta < 0 {
                sub_chat_held_key(tx, &chat, (-delta) as u64)?;
            }
        }
        Ok(())
    }
}

fn held(
    tx: &mut dyn Tx,
    head: Option<&Head>,
    conversation: Option<&ConversationId>,
    owner: Option<&Owner>,
) -> Result<Held, RecordsError> {
    let made_in = head.map_or(conversation, |head| head.made_in.as_ref());
    Ok(Held {
        artifact: head.map_or(0, |head| head.held),
        chat: match made_in {
            Some(conversation) => made_held(tx, conversation)?,
            None => 0,
        },
        owner: match owner {
            Some(owner) => owner_held(tx, owner)?,
            None => 0,
        },
    })
}

fn left(
    tx: &mut dyn Tx,
    id: &ArtifactId,
    conversation: Option<&ConversationId>,
) -> Result<Option<RoomLeft>, RecordsError> {
    if let Some(conversation) = conversation {
        if link_name(tx, conversation, id)?.is_none() {
            return Ok(None);
        }
    }
    let Some(head) = rows::read_head(tx, id)? else {
        return Ok(None);
    };
    let held = held(tx, Some(&head), conversation, Some(&head.owner.owner))?;
    Ok(Some(room_left(head.newest, held)))
}

fn kept_answer(
    tx: &mut dyn Tx,
    scope: &str,
    principal: &str,
    request: Option<&WriteRequest>,
) -> Result<Option<Receipt<Kept>>, RecordsError> {
    let Some(request) = request else {
        return Ok(None);
    };
    tx.query_opt(
        "SELECT artifact, version, change, ask FROM receipts
         WHERE scope = ? AND principal = ? AND request = ?",
        params![scope, principal, request.id()],
    )?
    .map(|row| {
        Ok(Receipt {
            answer: rows::kept(&row)?,
            same_ask: row.get::<String>(3)? == request.ask().to_string(),
        })
    })
    .transpose()
}

fn answered(kept: Receipt<Kept>) -> Result<Written, RecordsError> {
    if !kept.same_ask {
        return Err(RecordsError::Refused(Refusal::RequestConflict));
    }
    Ok(Written {
        id: kept.answer.artifact,
        version: kept.answer.version,
        change: kept.answer.change,
        added: false,
    })
}

fn keep_answer(
    tx: &mut dyn Tx,
    scope: &str,
    principal: &str,
    request: Option<&WriteRequest>,
    written: &Written,
) -> Result<(), RecordsError> {
    let Some(request) = request else {
        return Ok(());
    };
    let position: u64 = tx
        .query_one(
            "SELECT CAST(COALESCE(MAX(position), 0) + 1 AS BIGINT) FROM receipts WHERE scope = ?",
            params![scope],
        )?
        .get(0)?;
    tx.execute(
        "INSERT INTO receipts(scope, principal, request, ask, position, artifact, version, change)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        params![
            scope,
            principal,
            request.id(),
            request.ask().to_string(),
            position,
            written.id.to_string(),
            written.version,
            written.change
        ],
    )?;
    tx.execute(
        "DELETE FROM receipts WHERE scope = ? AND position <= ?",
        params![scope, position.saturating_sub(MAX_RECEIPTS)],
    )?;
    Ok(())
}

fn write(
    tx: &mut dyn Tx,
    write: &ArtifactWrite,
    file: &StoredFile,
) -> Result<Written, RecordsError> {
    let chat = write.target.chat();
    let conversation = chat.map(|(conversation, _)| conversation);
    let scope = request_scope(
        &write
            .target
            .request_scope(write.version.author.principal_id()),
    );
    let chat_gone = match write.target {
        WriteTarget::Artifact { chat: None, .. } => false,
        _ => lock_scope(tx, &scope)?,
    };
    if let (WriteTarget::Unlinked { .. }, Some(request)) = (&write.target, &write.request) {
        let principal = write.version.author.principal_id();
        folders::lock_requests(tx, principal)?;
        if folders::arranged_with(tx, principal, request.id())? {
            return Err(RecordsError::Refused(Refusal::RequestConflict));
        }
    }
    let mut quotas = QuotaBatch::default();
    if let (false, Some((conversation, owner))) = (chat_gone, chat) {
        let event = Event {
            conversation: Some(conversation),
            chat_deleted: false,
            by: &write.version.author,
            at_ms: write.version.recorded_at_ms,
        };
        follow_chat(tx, conversation, owner, &event, &mut quotas)?;
    }
    let named = match &write.target {
        WriteTarget::Named {
            conversation, name, ..
        } => linked_as(tx, conversation, name)?,
        WriteTarget::Unlinked { .. } => None,
        WriteTarget::Artifact { id, .. } => Some(*id),
    };
    let found = match &named {
        Some(id) => lock_artifact(tx, id)?,
        None => None,
    };
    let (mut head, others) = match (found, &write.target) {
        (Some(found), WriteTarget::Named { owner, .. }) if &found.owner != owner => {
            (None, Some(found))
        }
        (found, _) => (found, None),
    };
    if let (
        WriteTarget::Artifact {
            id,
            chat: Some(WritingChat { conversation, .. }),
        },
        Some(_),
    ) = (&write.target, &head)
    {
        if link_name(tx, conversation, id)?.is_none() {
            head = None;
        }
    }
    let target = match (&head, &write.target) {
        (Some(head), _) => {
            let newest = rows::newest_file(tx, head)?;
            Target::Listed {
                newest: head.newest,
                document: is_document(newest.media_type()),
                same_bytes: newest.digest() == &file.digest
                    && newest.media_type() == &write.version.media_type,
            }
        }
        (None, WriteTarget::Artifact { .. }) => Target::Missing,
        (None, WriteTarget::Named { .. } | WriteTarget::Unlinked { .. }) => Target::New,
    };
    let owner = match (&head, &write.target) {
        (Some(head), _) => Some(head.owner.clone()),
        (None, WriteTarget::Named { owner, .. } | WriteTarget::Unlinked { owner, .. }) => {
            Some(owner.clone())
        }
        (None, WriteTarget::Artifact { .. }) => None,
    };
    let mut room_held = held(
        tx,
        head.as_ref(),
        conversation,
        owner.as_ref().map(|owner| &owner.owner),
    )?;
    if let Some(owner) = owner.as_ref() {
        let adjusted = i128::from(room_held.owner) + quotas.owner_delta(&owner.owner);
        room_held.owner = adjusted.clamp(0, i128::from(u64::MAX)) as u64;
    }
    let room = Room {
        size: file.size,
        held: room_held,
        chat_links: match conversation {
            Some(conversation) => chat_links(tx, conversation)?,
            None => 0,
        },
    };
    let principal = write.version.author.principal_id();
    let request = write.request.as_ref();
    let decision = decide_write(
        write.ask.rule(),
        Standing {
            chat_gone,
            kept: kept_answer(tx, &scope, principal, request)?,
            comment_gone: match (&head, write.ask.comment()) {
                (Some(head), Some(comment)) => {
                    !comments::holds_thread(tx, &head.id.to_string(), &comment.to_string())?
                }
                (None, _) | (_, None) => false,
            },
            target,
            room,
        },
    );
    let event = Event {
        conversation,
        chat_deleted: false,
        by: &write.version.author,
        at_ms: write.version.recorded_at_ms,
    };
    let written = match (decision, &head) {
        (WriteDecision::Refused(refusal), _) => return Err(RecordsError::Refused(refusal)),
        (WriteDecision::Answered(kept), _) => {
            quotas.apply(tx)?;
            return Ok(Written {
                id: kept.artifact,
                version: kept.version,
                change: kept.change,
                added: false,
            });
        }
        (WriteDecision::Unchanged { newest }, Some(head)) => Written {
            id: head.id,
            version: newest,
            change: head.change,
            added: false,
        },
        (WriteDecision::Add { version }, Some(head)) => {
            rows::insert_version(tx, &head.id, version, write, file)?;
            let changed = Changed {
                id: head.id,
                change: head.change.saturating_add(1),
            };
            let seq = event.keep(
                tx,
                AuditAction::Versioned,
                changed,
                Some(&head.newest.to_string()),
                Some(&version.to_string()),
            )?;
            let recorded_at = write.version.recorded_at_ms;
            tx.execute(
                "UPDATE artifacts SET newest = ?, held = ?, change = ?, seq = ?,
                        recent_at = CASE WHEN recent_at < ? THEN ? ELSE recent_at END
                 WHERE id = ?",
                params![
                    version,
                    head.held.saturating_add(file.size),
                    changed.change,
                    seq,
                    recorded_at,
                    recorded_at,
                    head.id.to_string()
                ],
            )?;
            quotas.add_owner(&head.owner.owner, file.size);
            if let Some(chat) = &head.made_in {
                quotas.add_chat(chat, file.size);
            }
            Written {
                id: head.id,
                version,
                change: changed.change,
                added: true,
            }
        }
        (WriteDecision::Create, None) => {
            create(tx, write, file, others.as_ref(), &event, &mut quotas)?
        }
        (WriteDecision::Create, Some(_))
        | (WriteDecision::Unchanged { .. } | WriteDecision::Add { .. }, None) => {
            return Err(RecordsError::Refused(Refusal::NotFound))
        }
    };
    keep_answer(tx, &scope, principal, request, &written)?;
    quotas.apply(tx)?;
    Ok(written)
}

fn create(
    tx: &mut dyn Tx,
    write: &ArtifactWrite,
    file: &StoredFile,
    named: Option<&Head>,
    event: &Event<'_>,
    quotas: &mut QuotaBatch,
) -> Result<Written, RecordsError> {
    let (conversation, owner, name, id, place) = match &write.target {
        WriteTarget::Named {
            conversation,
            owner,
            name,
            fresh,
            project,
        } => (
            Some(conversation),
            owner,
            name,
            fresh,
            &Place::top_of(project.clone()),
        ),
        WriteTarget::Unlinked {
            owner,
            name,
            fresh,
            place,
        } => (None, owner, name, fresh, place),
        WriteTarget::Artifact { .. } => return Err(RecordsError::Refused(Refusal::NotFound)),
    };
    if let Arrangement::Refused(refusal) = decide_place(PlaceFacts {
        there: true,
        same_place: false,
        folder: folders::lock_place(tx, &owner.owner, place)?,
    }) {
        return Err(RecordsError::Refused(refusal));
    }
    let changed = Changed { id: *id, change: 1 };
    let seq = event.keep(tx, AuditAction::Created, changed, None, Some(name.as_str()))?;
    tx.execute(
        "INSERT INTO artifacts(id, organization, owner_kind, owner, app, name, name_folded, renamed,
                               folder, project, made_in, created_at, change, newest, held, seq, recent_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, 0, ?, ?, ?, ?, 1, 1, ?, ?, ?)",
        params![
            id.to_string(),
            owner.owner.organization().as_str(),
            owner.owner.subject().kind(),
            owner.owner.subject().id(),
            owner.app.as_str(),
            name.as_str(),
            FoldedName::of(name.as_str()).as_str(),
            place.folder().map(|id| id.to_string()),
            place.project().map(ProjectId::as_str),
            conversation.map(ToString::to_string),
            write.version.recorded_at_ms,
            file.size,
            seq,
            write.version.recorded_at_ms
        ],
    )?;
    quotas.add_owner(&owner.owner, file.size);
    if let Some(chat) = conversation {
        quotas.add_chat(chat, file.size);
    }
    rows::insert_version(tx, id, 1, write, file)?;
    if let Some(conversation) = conversation {
        if let Some(other) = named {
            tx.execute(
                "UPDATE links SET name = NULL WHERE conversation = ? AND artifact = ?",
                params![conversation.to_string(), other.id.to_string()],
            )?;
            let changed = bump(tx, other)?;
            event.keep(
                tx,
                AuditAction::NameTaken,
                changed,
                Some(name.as_str()),
                None,
            )?;
        }
        insert_link(
            tx,
            conversation,
            id,
            Some(name.as_str()),
            write.version.recorded_at_ms,
        )?;
        event.keep(tx, AuditAction::Linked, changed, None, Some(name.as_str()))?;
    }
    Ok(Written {
        id: *id,
        version: 1,
        change: 1,
        added: true,
    })
}

fn insert_link(
    tx: &mut dyn Tx,
    conversation: &ConversationId,
    id: &ArtifactId,
    name: Option<&str>,
    at_ms: u64,
) -> Result<(), RecordsError> {
    tx.execute(
        "INSERT INTO links(conversation, artifact, name, linked_at) VALUES (?, ?, ?, ?)",
        params![conversation.to_string(), id.to_string(), name, at_ms],
    )?;
    Ok(())
}

fn link_answer(
    tx: &mut dyn Tx,
    id: &ArtifactId,
    action: AuditAction,
    conversation: &ConversationId,
    event: &Event<'_>,
) -> Result<Option<Linked>, RecordsError> {
    let Some(row) = tx.query_opt(
        "SELECT action, conversation, change, applied FROM link_receipts
         WHERE artifact = ? AND principal = ? AND request = ?",
        params![
            id.to_string(),
            event.by.principal_id(),
            event.by.request_id()
        ],
    )?
    else {
        return Ok(None);
    };
    let same_ask = row.get::<String>(0)? == action.as_str()
        && row.get::<String>(1)? == conversation.to_string();
    if !same_ask {
        return Err(RecordsError::Refused(Refusal::RequestConflict));
    }
    Ok(Some(Linked {
        changed: Changed {
            id: *id,
            change: row.get(2)?,
        },
        applied: row.get::<i64>(3)? != 0,
    }))
}

fn keep_link_answer(
    tx: &mut dyn Tx,
    action: AuditAction,
    conversation: &ConversationId,
    event: &Event<'_>,
    linked: Linked,
) -> Result<Linked, RecordsError> {
    let artifact = linked.changed.id.to_string();
    let position: u64 = tx
        .query_one(
            "SELECT CAST(COALESCE(MAX(position), 0) + 1 AS BIGINT) FROM link_receipts
             WHERE artifact = ?",
            params![artifact],
        )?
        .get(0)?;
    tx.execute(
        "INSERT INTO link_receipts(artifact, principal, request, action, conversation,
             position, change, applied)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        params![
            artifact,
            event.by.principal_id(),
            event.by.request_id(),
            action.as_str(),
            conversation.to_string(),
            position,
            linked.changed.change,
            i64::from(linked.applied)
        ],
    )?;
    tx.execute(
        "DELETE FROM link_receipts WHERE artifact = ? AND position <= ?",
        params![artifact, position.saturating_sub(MAX_RECEIPTS)],
    )?;
    Ok(linked)
}

fn link(tx: &mut dyn Tx, id: &ArtifactId, event: &Event<'_>) -> Result<Linked, RecordsError> {
    let Some(conversation) = event.conversation else {
        return Err(RecordsError::Refused(Refusal::NotFound));
    };
    let chat_gone = lock_scope(tx, &chat_scope(conversation))?;
    let head = lock_artifact(tx, id)?;
    if head.is_some() {
        if let Some(before) = link_answer(tx, id, AuditAction::Linked, conversation, event)? {
            return Ok(before);
        }
    }
    let chat_links = chat_links(tx, conversation)?;
    let decision = decide_link(LinkFacts {
        chat_gone,
        artifact_there: head.is_some(),
        linked: link_name(tx, conversation, id)?.is_some(),
        chat_links,
        name_taken: match &head {
            Some(head) => linked_as(tx, conversation, &head.name)?.is_some(),
            None => false,
        },
    });
    let linked = match (decision, head) {
        (LinkDecision::Refused(refusal), _) => return Err(RecordsError::Refused(refusal)),
        (_, None) => return Err(RecordsError::Refused(Refusal::NotFound)),
        (LinkDecision::Unchanged, Some(head)) => Linked {
            changed: head.changed(),
            applied: false,
        },
        (LinkDecision::Link { named }, Some(head)) => {
            let name = named.then(|| head.name.as_str());
            insert_link(tx, conversation, id, name, event.at_ms)?;
            let changed = bump(tx, &head)?;
            event.keep(tx, AuditAction::Linked, changed, None, name)?;
            Linked {
                changed,
                applied: true,
            }
        }
    };
    keep_link_answer(tx, AuditAction::Linked, conversation, event, linked)
}

fn unlink(
    tx: &mut dyn Tx,
    id: &ArtifactId,
    standing: UnlinkBy,
    event: &Event<'_>,
) -> Result<Linked, RecordsError> {
    let Some(conversation) = event.conversation else {
        return Err(RecordsError::Refused(Refusal::NotFound));
    };
    lock_scope(tx, &chat_scope(conversation))?;
    let Some(head) = lock_artifact(tx, id)? else {
        return Err(RecordsError::Refused(Refusal::NotFound));
    };
    if let Some(before) = link_answer(tx, id, AuditAction::Unlinked, conversation, event)? {
        return Ok(before);
    }
    let unlinked = match link_name(tx, conversation, id)? {
        None if standing == UnlinkBy::ChatOwner => {
            return Err(RecordsError::Refused(Refusal::NotFound));
        }
        None => Linked {
            changed: head.changed(),
            applied: false,
        },
        Some(name) => Linked {
            changed: take_link(tx, &head, conversation, name.as_deref(), event)?,
            applied: true,
        },
    };
    keep_link_answer(tx, AuditAction::Unlinked, conversation, event, unlinked)
}

fn take_link(
    tx: &mut dyn Tx,
    head: &Head,
    conversation: &ConversationId,
    name: Option<&str>,
    event: &Event<'_>,
) -> Result<Changed, RecordsError> {
    tx.execute(
        "DELETE FROM links WHERE conversation = ? AND artifact = ?",
        params![conversation.to_string(), head.id.to_string()],
    )?;
    let changed = bump(tx, head)?;
    event.keep(tx, AuditAction::Unlinked, changed, name, None)?;
    Ok(changed)
}

fn remove(
    tx: &mut dyn Tx,
    head: &Head,
    event: &Event<'_>,
    quotas: &mut QuotaBatch,
) -> Result<RemovedArtifact, RecordsError> {
    let id = head.id.to_string();
    let removed = RemovedArtifact {
        id: head.id,
        change: head.change.saturating_add(1),
        chats: rows::chats(tx, &head.id)?
            .into_iter()
            .map(|link| link.conversation)
            .collect(),
    };
    let changed = Changed {
        id: removed.id,
        change: removed.change,
    };
    for conversation in &removed.chats {
        let name = link_name(tx, conversation, &head.id)?.flatten();
        Event {
            conversation: Some(conversation),
            ..*event
        }
        .keep(tx, AuditAction::Unlinked, changed, name.as_deref(), None)?;
    }
    tx.execute(
        "INSERT INTO removed_blobs(blob) SELECT blob FROM versions WHERE artifact = ?",
        params![id],
    )?;
    for table in [
        "links",
        "version_people",
        "versions",
        "opened",
        "kept_pages",
        "comment_threads",
        "comment_replies",
        "comment_receipts",
        "link_receipts",
    ] {
        tx.execute(
            &format!("DELETE FROM {table} WHERE artifact = ?"),
            params![id],
        )?;
    }
    tx.execute(
        "DELETE FROM receipts WHERE scope = ?",
        params![artifact_scope(&head.id)],
    )?;
    tx.execute("DELETE FROM artifacts WHERE id = ?", params![id])?;
    quotas.sub_owner(&head.owner.owner, head.held);
    if let Some(chat) = &head.made_in {
        quotas.sub_chat(chat, head.held);
    }
    event.keep(
        tx,
        AuditAction::Deleted,
        changed,
        Some(head.name.as_str()),
        None,
    )?;
    Ok(removed)
}

fn delete(
    tx: &mut dyn Tx,
    id: &ArtifactId,
    event: &Event<'_>,
) -> Result<RemovedArtifact, RecordsError> {
    if let Some(head) = lock_artifact(tx, id)? {
        let mut quotas = QuotaBatch::default();
        let removed = remove(tx, &head, event, &mut quotas)?;
        quotas.apply(tx)?;
        return Ok(removed);
    }
    let change: u64 = tx
        .query_opt(
            "SELECT change FROM audit
             WHERE artifact = ? AND action = ? AND principal = ? AND request = ?",
            params![
                id.to_string(),
                AuditAction::Deleted.as_str(),
                event.by.principal_id(),
                event.by.request_id()
            ],
        )?
        .ok_or(RecordsError::Refused(Refusal::NotFound))?
        .get(0)?;
    let chats = tx
        .query(
            "SELECT conversation FROM audit
             WHERE artifact = ? AND action = ? AND change = ? ORDER BY position",
            params![id.to_string(), AuditAction::Unlinked.as_str(), change],
        )?
        .iter()
        .map(|row| rows::conversation(&row.get::<String>(0)?))
        .collect::<Result<_, _>>()?;
    Ok(RemovedArtifact {
        id: *id,
        change,
        chats,
    })
}

fn released_before(
    tx: &mut dyn Tx,
    conversation: &ConversationId,
) -> Result<Released, RecordsError> {
    let mut released = Released::default();
    for row in tx.query(
        "SELECT artifact, change, action FROM audit
         WHERE conversation = ? AND chat_deleted = 1
           AND at = (SELECT gone_at FROM scopes WHERE scope = ?)
         ORDER BY position",
        params![conversation.to_string(), chat_scope(conversation)],
    )? {
        let changed = Changed {
            id: rows::artifact_id(&row.get::<String>(0)?)?,
            change: row.get(1)?,
        };
        if row.get::<String>(2)? == AuditAction::Deleted.as_str() {
            released
                .unlinked
                .retain(|unlinked| unlinked.id != changed.id);
            released.removed.push(RemovedArtifact {
                id: changed.id,
                change: changed.change,
                chats: vec![conversation.clone()],
            });
        } else {
            released.unlinked.push(changed);
        }
    }
    Ok(released)
}

fn release_chat(
    tx: &mut dyn Tx,
    conversation: &ConversationId,
    owner: &ArtifactOwner,
    artifacts: ChatArtifacts,
    event: &Event<'_>,
) -> Result<Released, RecordsError> {
    if lock_scope(tx, &chat_scope(conversation))? {
        return released_before(tx, conversation);
    }
    let mut quotas = QuotaBatch::default();
    follow_chat(
        tx,
        conversation,
        &owner.owner,
        &Event {
            chat_deleted: false,
            ..*event
        },
        &mut quotas,
    )?;
    let released = take_chat(tx, conversation, Some(owner), artifacts, event, &mut quotas)?;
    quotas.apply(tx)?;
    Ok(released)
}

fn take_chat(
    tx: &mut dyn Tx,
    conversation: &ConversationId,
    owner: Option<&ArtifactOwner>,
    artifacts: ChatArtifacts,
    event: &Event<'_>,
    quotas: &mut QuotaBatch,
) -> Result<Released, RecordsError> {
    let scope = chat_scope(conversation);
    if lock_scope(tx, &scope)? {
        return released_before(tx, conversation);
    }
    let mut released = Released::default();
    tx.execute(
        "UPDATE scopes SET gone_at = ? WHERE scope = ?",
        params![event.at_ms, scope],
    )?;
    tx.execute("DELETE FROM receipts WHERE scope = ?", params![scope])?;
    let linked = tx.query(
        "SELECT artifact, name FROM links WHERE conversation = ? ORDER BY artifact",
        params![conversation.to_string()],
    )?;
    for row in linked {
        let id = rows::artifact_id(&row.get::<String>(0)?)?;
        let name: Option<String> = row.get(1)?;
        let Some(head) = lock_artifact(tx, &id)? else {
            continue;
        };
        let other_chats = tx
            .query_one(
                "SELECT CAST(COUNT(*) AS BIGINT) FROM links
                 WHERE artifact = ? AND conversation <> ?",
                params![id.to_string(), conversation.to_string()],
            )?
            .get(0)?;
        match decide_release(ReleaseFacts {
            delete_asked: artifacts == ChatArtifacts::Delete,
            same_owner: Some(&head.owner) == owner,
            other_chats,
        }) {
            Release::Delete => released.removed.push(remove(tx, &head, event, quotas)?),
            Release::Unlink => {
                released
                    .unlinked
                    .push(take_link(tx, &head, conversation, name.as_deref(), event)?)
            }
        }
    }
    Ok(released)
}

fn move_owner(
    tx: &mut dyn Tx,
    conversation: &ConversationId,
    to: &Owner,
    event: &Event<'_>,
) -> Result<Vec<Changed>, RecordsError> {
    if lock_scope(tx, &chat_scope(conversation))? {
        return Ok(Vec::new());
    }
    let mut quotas = QuotaBatch::default();
    let moved = follow_chat(tx, conversation, to, event, &mut quotas)?;
    quotas.apply(tx)?;
    Ok(moved)
}

fn release_fenced(
    tx: &mut dyn Tx,
    chat: &FencedChat,
    by: &ActionContext,
    at_ms: u64,
    quotas: &mut QuotaBatch,
) -> Result<(), RecordsError> {
    let owner = match tx.query_opt(
        "SELECT id FROM artifacts WHERE made_in = ? ORDER BY id LIMIT 1",
        params![chat.conversation.to_string()],
    )? {
        Some(row) => {
            lock_artifact(tx, &rows::artifact_id(&row.get::<String>(0)?)?)?.map(|head| head.owner)
        }
        None => None,
    };
    let event = Event {
        conversation: Some(&chat.conversation),
        chat_deleted: true,
        by,
        at_ms,
    };
    take_chat(
        tx,
        &chat.conversation,
        owner.as_ref(),
        chat.artifacts,
        &event,
        quotas,
    )
    .map(drop)
}

fn give_all(
    tx: &mut dyn Tx,
    to: &Owner,
    by: &ActionContext,
    at_ms: u64,
    quotas: &mut QuotaBatch,
) -> Result<(), RecordsError> {
    let others = tx.query(
        "SELECT id, made_in FROM artifacts
         WHERE NOT (organization = ? AND owner_kind = ? AND owner = ?) ORDER BY id",
        params![
            to.organization().as_str(),
            to.subject().kind(),
            to.subject().id()
        ],
    )?;
    for row in others {
        let id = rows::artifact_id(&row.get::<String>(0)?)?;
        let made_in = row
            .get::<Option<String>>(1)?
            .map(|chat| rows::conversation(&chat))
            .transpose()?;
        let event = Event {
            conversation: made_in.as_ref(),
            chat_deleted: false,
            by,
            at_ms,
        };
        give(tx, &id, to, Folders::GoAlong, &event, quotas)?;
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Folders {
    StayBehind,
    GoAlong,
}

fn give(
    tx: &mut dyn Tx,
    id: &ArtifactId,
    to: &Owner,
    with_folder: Folders,
    event: &Event<'_>,
    quotas: &mut QuotaBatch,
) -> Result<Option<Changed>, RecordsError> {
    let Some(mut head) = lock_artifact(tx, id)?.filter(|head| &head.owner.owner != to) else {
        return Ok(None);
    };
    if with_folder == Folders::StayBehind {
        head = folders::leave_folder(tx, head, event)?;
    }
    tx.execute(
        "UPDATE artifacts SET organization = ?, owner_kind = ?, owner = ? WHERE id = ?",
        params![
            to.organization().as_str(),
            to.subject().kind(),
            to.subject().id(),
            id.to_string()
        ],
    )?;
    quotas.sub_owner(&head.owner.owner, head.held);
    quotas.add_owner(to, head.held);
    let changed = bump(tx, &head)?;
    event.keep(
        tx,
        AuditAction::OwnerMoved,
        changed,
        Some(&owner_text(&head.owner.owner)),
        Some(&owner_text(to)),
    )?;
    Ok(Some(changed))
}

fn follow_chat(
    tx: &mut dyn Tx,
    conversation: &ConversationId,
    to: &Owner,
    event: &Event<'_>,
    quotas: &mut QuotaBatch,
) -> Result<Vec<Changed>, RecordsError> {
    let made = tx.query(
        "SELECT id FROM artifacts
         WHERE made_in = ? AND NOT (organization = ? AND owner_kind = ? AND owner = ?)
         ORDER BY id",
        params![
            conversation.to_string(),
            to.organization().as_str(),
            to.subject().kind(),
            to.subject().id()
        ],
    )?;
    let mut moved = Vec::new();
    for row in made {
        let id = rows::artifact_id(&row.get::<String>(0)?)?;
        moved.extend(give(tx, &id, to, Folders::StayBehind, event, quotas)?);
    }
    Ok(moved)
}

#[async_trait]
impl ArtifactRecords for SqlArtifactRecords {
    async fn write(&self, asked: ArtifactWrite, file: StoredFile) -> Result<Written, RecordsError> {
        self.write_with(move |tx| write(tx, &asked, &file)).await
    }

    async fn answered(
        &self,
        scope: RequestScope,
        author: ActionContext,
        request: WriteRequest,
    ) -> Result<Option<Written>, RecordsError> {
        self.read_with(move |tx| {
            let scope = request_scope(&scope);
            kept_answer(tx, &scope, author.principal_id(), Some(&request))?
                .map(answered)
                .transpose()
        })
        .await
    }

    async fn link(
        &self,
        id: ArtifactId,
        conversation: ConversationId,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Linked, RecordsError> {
        self.write_with(move |tx| {
            let event = Event {
                conversation: Some(&conversation),
                chat_deleted: false,
                by: &by,
                at_ms,
            };
            link(tx, &id, &event)
        })
        .await
    }

    async fn unlink(
        &self,
        id: ArtifactId,
        conversation: ConversationId,
        by: ActionContext,
        standing: UnlinkBy,
        at_ms: u64,
    ) -> Result<Linked, RecordsError> {
        self.write_with(move |tx| {
            let event = Event {
                conversation: Some(&conversation),
                chat_deleted: false,
                by: &by,
                at_ms,
            };
            unlink(tx, &id, standing, &event)
        })
        .await
    }

    async fn delete(
        &self,
        id: ArtifactId,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<RemovedArtifact, RecordsError> {
        self.write_with(move |tx| {
            let event = Event {
                conversation: None,
                chat_deleted: false,
                by: &by,
                at_ms,
            };
            delete(tx, &id, &event)
        })
        .await
    }

    async fn release_chat(
        &self,
        conversation: ConversationId,
        owner: ArtifactOwner,
        artifacts: ChatArtifacts,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Released, RecordsError> {
        self.write_with(move |tx| {
            let event = Event {
                conversation: Some(&conversation),
                chat_deleted: true,
                by: &by,
                at_ms,
            };
            release_chat(tx, &conversation, &owner, artifacts, &event)
        })
        .await
    }

    async fn move_owner(
        &self,
        conversation: ConversationId,
        to: Owner,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Vec<Changed>, RecordsError> {
        self.write_with(move |tx| {
            let event = Event {
                conversation: Some(&conversation),
                chat_deleted: false,
                by: &by,
                at_ms,
            };
            move_owner(tx, &conversation, &to, &event)
        })
        .await
    }

    async fn arrange(&self, ask: ArrangeAsk) -> Result<Arranged, RecordsError> {
        self.write_with(move |tx| folders::arrange(tx, &ask)).await
    }

    async fn arranged(&self, ask: ArrangeAsk) -> Result<Option<Arranged>, RecordsError> {
        self.read_with(move |tx| folders::answered(tx, &ask)).await
    }

    async fn leave_project(
        &self,
        project: ProjectId,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<(), RecordsError> {
        self.write_with(move |tx| {
            let event = Event {
                conversation: None,
                chat_deleted: false,
                by: &by,
                at_ms,
            };
            folders::leave_project(tx, &project, &event)
        })
        .await
    }

    async fn folder(&self, id: FolderId) -> Result<Option<Folder>, RecordsError> {
        self.read_with(move |tx| folders::folder(tx, &id)).await
    }

    async fn folders(&self, walk: FolderWalk) -> Result<Vec<ListedFolder>, RecordsError> {
        self.read_with(move |tx| folders::walk(tx, &walk)).await
    }

    async fn folder_audit(&self, id: FolderId) -> Result<Vec<FolderAuditEntry>, RecordsError> {
        self.read_with(move |tx| folders::audit(tx, &id)).await
    }

    async fn owned(
        &self,
        owner: Owner,
        after: Option<ArtifactId>,
        limit: usize,
    ) -> Result<Vec<Changed>, RecordsError> {
        self.read_with(move |tx| {
            let after = after.map(|id| id.to_string()).unwrap_or_default();
            let limit = u64::try_from(limit).unwrap_or(u64::MAX);
            tx.query(
                "SELECT id, change FROM artifacts
                 WHERE organization = ? AND owner_kind = ? AND owner = ? AND id > ?
                 ORDER BY id LIMIT ?",
                params![
                    owner.organization().as_str(),
                    owner.subject().kind(),
                    owner.subject().id(),
                    after,
                    limit
                ],
            )?
            .iter()
            .map(|row| {
                Ok(Changed {
                    id: rows::artifact_id(&row.get::<String>(0)?)?,
                    change: row.get(1)?,
                })
            })
            .collect()
        })
        .await
    }

    async fn artifact(&self, id: ArtifactId) -> Result<Option<Artifact>, RecordsError> {
        self.read_with(move |tx| rows::artifact(tx, &id)).await
    }

    async fn versions(&self, id: ArtifactId) -> Result<Vec<ArtifactVersion>, RecordsError> {
        self.read_with(move |tx| {
            Ok(rows::versions(tx, &id, None)?
                .into_iter()
                .map(|(version, _)| version)
                .collect())
        })
        .await
    }

    async fn version(
        &self,
        id: ArtifactId,
        number: u32,
    ) -> Result<Option<(ArtifactVersion, BlobName)>, RecordsError> {
        self.read_with(move |tx| Ok(rows::versions(tx, &id, Some(number))?.pop()))
            .await
    }

    async fn in_chat(
        &self,
        conversation: ConversationId,
    ) -> Result<Vec<LinkedArtifact>, RecordsError> {
        self.read_with(move |tx| rows::in_chat(tx, &conversation))
            .await
    }

    async fn chats(&self, id: ArtifactId) -> Result<Vec<ChatLink>, RecordsError> {
        self.read_with(move |tx| rows::chats(tx, &id)).await
    }

    async fn audit(&self, id: ArtifactId) -> Result<Vec<AuditEntry>, RecordsError> {
        self.read_with(move |tx| rows::audit(tx, &id)).await
    }

    async fn comments(&self, id: ArtifactId, after: u64) -> Result<CommentsRead, RecordsError> {
        self.read_with(move |tx| comments::read(tx, &id, after))
            .await
    }

    async fn replies(
        &self,
        id: ArtifactId,
        thread: CommentId,
        before: u64,
    ) -> Result<RepliesRead, RecordsError> {
        self.read_with(move |tx| comments::replies(tx, &id, &thread, before))
            .await
    }

    async fn open_threads(
        &self,
        conversation: ConversationId,
    ) -> Result<HashMap<ArtifactId, u32>, RecordsError> {
        self.read_with(move |tx| comments::open_threads(tx, &conversation))
            .await
    }

    async fn room_left(
        &self,
        id: ArtifactId,
        conversation: Option<ConversationId>,
    ) -> Result<Option<RoomLeft>, RecordsError> {
        self.read_with(move |tx| left(tx, &id, conversation.as_ref()))
            .await
    }

    async fn holds_thread(&self, id: ArtifactId, thread: CommentId) -> Result<bool, RecordsError> {
        self.read_with(move |tx| comments::holds_thread(tx, &id.to_string(), &thread.to_string()))
            .await
    }

    async fn comment(&self, write: CommentWrite) -> Result<CommentWritten, RecordsError> {
        self.write_with(move |tx| comments::write(tx, &write)).await
    }

    async fn walk(&self, walk: LibraryWalk) -> Result<Vec<ListedArtifact>, RecordsError> {
        self.read_with(move |tx| library::walk(tx, &walk)).await
    }

    async fn facets(
        &self,
        organization: Option<OrganizationId>,
        name_holds: Option<FoldedName>,
        bound: FacetsBound,
    ) -> Result<Option<Vec<LibraryFacet>>, RecordsError> {
        self.read_with(move |tx| {
            library::facets(tx, organization.as_ref(), name_holds.as_ref(), bound)
        })
        .await
    }

    async fn mark_opened(&self, mark: OpenedMark) -> Result<Marked, RecordsError> {
        self.write_with(move |tx| library::mark_opened(tx, &mark))
            .await
    }

    async fn keep_page(&self, keep: PageKeep) -> Result<Keeping, RecordsError> {
        self.write_with(move |tx| kept_pages::keep(tx, &keep)).await
    }

    async fn drop_page(&self, person: String, artifact: ArtifactId) -> Result<(), RecordsError> {
        self.write_with(move |tx| kept_pages::drop(tx, &person, &artifact))
            .await
    }

    async fn kept_pages(&self, person: String) -> Result<Vec<KeptPage>, RecordsError> {
        self.read_with(move |tx| kept_pages::list(tx, &person))
            .await
    }

    async fn published(
        &self,
        conversation: ConversationId,
        file: PublishedFile,
    ) -> Result<Option<(ArtifactVersion, BlobName)>, RecordsError> {
        self.read_with(move |tx| rows::published(tx, &conversation, &file))
            .await
    }

    async fn named_blobs(&self) -> Result<HashSet<BlobName>, RecordsError> {
        self.write_with(blobs::named).await
    }

    async fn removed_blobs(&self) -> Result<Vec<BlobName>, RecordsError> {
        self.write_with(blobs::removed).await
    }

    async fn forget_blobs(&self, blobs: Vec<BlobName>) -> Result<(), RecordsError> {
        self.write_with(move |tx| blobs::forget(tx, &blobs)).await
    }
}
