use super::{
    answered, blobs, comments, delete, events, folders, kept_answer, kept_pages, left, library,
    link, move_owner, release_chat, request_scope, rows, unlink, write, Event, SqlArtifactRecords,
};
use crate::application::{
    ArrangeAsk, Arranged, Artifact, ArtifactEventKind, ArtifactOwner, ArtifactRecords,
    ArtifactVersion, ArtifactWrite, AuditEntry, Changed, ChatArtifacts, ChatLink, CommentWrite,
    CommentWritten, CommentsRead, EventCursor, FacetsBound, Folder, FolderAuditEntry, FolderWalk,
    Keeping, KeptPage, LibraryFacet, LibraryWalk, Linked, LinkedArtifact, ListedArtifact,
    ListedFolder, Marked, OpenedMark, PageKeep, RecordsError, Released, RemoteEvents,
    RemovedArtifact, RepliesRead, RequestScope, StoredFile, UnlinkBy, WriteRequest, Written,
};
use crate::domain::{BlobName, CommentId, FoldedName, FolderId, ProjectId, RoomLeft};
use async_trait::async_trait;
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, PublishedFile},
};
use nessa_auth_ports::domain::{OrganizationId, Owner};
use nessa_conversation_core::ConversationId;
use nessa_data::params;
use std::collections::{HashMap, HashSet};

#[async_trait]
impl ArtifactRecords for SqlArtifactRecords {
    async fn write(&self, asked: ArtifactWrite, file: StoredFile) -> Result<Written, RecordsError> {
        let writer = self.events.clone();
        self.write_with(move |tx| {
            let at_ms = asked.version.recorded_at_ms;
            let written = write(tx, &asked, &file)?;
            if written.added {
                writer.record(tx, ArtifactEventKind::Change, Some(written.id), at_ms)?;
            }
            Ok(written)
        })
        .await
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
        let writer = self.events.clone();
        self.write_with(move |tx| {
            let event = Event {
                conversation: Some(&conversation),
                chat_deleted: false,
                by: &by,
                at_ms,
            };
            let linked = link(tx, &id, &event)?;
            if linked.applied {
                writer.record(tx, ArtifactEventKind::Change, Some(id), at_ms)?;
            }
            Ok(linked)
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
        let writer = self.events.clone();
        self.write_with(move |tx| {
            let event = Event {
                conversation: Some(&conversation),
                chat_deleted: false,
                by: &by,
                at_ms,
            };
            let linked = unlink(tx, &id, standing, &event)?;
            if linked.applied {
                writer.record(tx, ArtifactEventKind::Change, Some(id), at_ms)?;
            }
            Ok(linked)
        })
        .await
    }

    async fn delete(
        &self,
        id: ArtifactId,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<RemovedArtifact, RecordsError> {
        let writer = self.events.clone();
        self.write_with(move |tx| {
            let event = Event {
                conversation: None,
                chat_deleted: false,
                by: &by,
                at_ms,
            };
            let removed = delete(tx, &id, &event)?;
            writer.record(tx, ArtifactEventKind::Removed, Some(removed.id), at_ms)?;
            Ok(removed)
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
        let writer = self.events.clone();
        self.write_with(move |tx| {
            let event = Event {
                conversation: Some(&conversation),
                chat_deleted: true,
                by: &by,
                at_ms,
            };
            let released = release_chat(tx, &conversation, &owner, artifacts, &event)?;
            for artifact in &released.removed {
                writer.record(tx, ArtifactEventKind::Removed, Some(artifact.id), at_ms)?;
            }
            if released.removed.is_empty() && !released.unlinked.is_empty() {
                writer.record(tx, ArtifactEventKind::Change, None, at_ms)?;
            }
            Ok(released)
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
        let writer = self.events.clone();
        self.write_with(move |tx| {
            let event = Event {
                conversation: Some(&conversation),
                chat_deleted: false,
                by: &by,
                at_ms,
            };
            let changed = move_owner(tx, &conversation, &to, &event)?;
            if !changed.is_empty() {
                writer.record(tx, ArtifactEventKind::Change, None, at_ms)?;
            }
            Ok(changed)
        })
        .await
    }

    async fn arrange(&self, ask: ArrangeAsk) -> Result<Arranged, RecordsError> {
        let writer = self.events.clone();
        self.write_with(move |tx| {
            let at_ms = ask.at_ms;
            let arranged = folders::arrange(tx, &ask)?;
            if arranged.applied {
                writer.record(tx, ArtifactEventKind::Change, None, at_ms)?;
            }
            Ok(arranged)
        })
        .await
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
        let writer = self.events.clone();
        self.write_with(move |tx| {
            let event = Event {
                conversation: None,
                chat_deleted: false,
                by: &by,
                at_ms,
            };
            folders::leave_project(tx, &project, &event)?;
            writer.record(tx, ArtifactEventKind::Change, None, at_ms)?;
            Ok(())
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
        let writer = self.events.clone();
        self.write_with(move |tx| {
            let artifact = write.artifact;
            let at_ms = write.at_ms;
            let written = comments::write(tx, &write)?;
            writer.record(tx, ArtifactEventKind::Change, Some(artifact), at_ms)?;
            Ok(written)
        })
        .await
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
        let writer = self.events.clone();
        self.write_with(move |tx| {
            let artifact = keep.artifact;
            let keeping = kept_pages::keep(tx, &keep)?;
            if keeping == Keeping::Kept {
                writer.record(
                    tx,
                    ArtifactEventKind::Change,
                    Some(artifact),
                    events::wall_now_ms(),
                )?;
            }
            Ok(keeping)
        })
        .await
    }

    async fn drop_page(&self, person: String, artifact: ArtifactId) -> Result<(), RecordsError> {
        let writer = self.events.clone();
        self.write_with(move |tx| {
            kept_pages::drop(tx, &person, &artifact)?;
            writer.record(
                tx,
                ArtifactEventKind::Change,
                Some(artifact),
                events::wall_now_ms(),
            )?;
            Ok(())
        })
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

    fn initial_event_cursor(&self) -> Option<EventCursor> {
        self.initial_cursor
    }

    async fn latest_event_cursor(&self) -> Result<EventCursor, RecordsError> {
        self.read_with(events::max_cursor).await
    }

    async fn remote_events_after(
        &self,
        after: EventCursor,
        limit: usize,
    ) -> Result<RemoteEvents, RecordsError> {
        let writer = self.events.clone();
        self.read_with(move |tx| events::after(tx, writer.origin(), after, limit))
            .await
    }

    async fn prune_events(&self, now_ms: u64) -> Result<(), RecordsError> {
        self.write_with(move |tx| events::prune(tx, now_ms)).await
    }
}
