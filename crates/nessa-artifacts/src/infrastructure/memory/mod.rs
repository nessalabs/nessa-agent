mod comments;
mod folders;
mod library;

use crate::application::{
    owner_text, ArrangeAsk, Arranged, Artifact, ArtifactOwner, ArtifactVersion, ArtifactWrite,
    AuditAction, AuditEntry, Changed, ChatArtifacts, ChatLink, CommentWrite, CommentWritten,
    CommentsRead, FacetsBound, Folder, FolderAuditEntry, FolderWalk, LibraryFacet, LibraryWalk,
    Linked, LinkedArtifact, ListedArtifact, ListedFolder, Marked, OpenedMark, Released,
    RemovedArtifact, RepliesRead, RequestScope, UnlinkBy, VersionAsk, VersionDraft, WriteRequest,
    WriteTarget, WritingChat, Written,
};
use crate::application::{ArtifactBytes, ArtifactRecords, BytesError, RecordsError, StoredFile};
use crate::domain::{
    shown_title, BlobName, CommentId, FirstLine, FoldedName, FolderId, Place, ProjectId, Refusal,
    MAX_RECEIPTS,
};
use async_trait::async_trait;
use comments::Comments;
use folders::Folders;
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{is_document, ArtifactId, ArtifactName, PublishedFile},
};
use nessa_artifacts_core::{
    decide_link, decide_place, decide_release, decide_write, room_left, Arrangement, Held,
    LinkDecision, LinkFacts, PlaceFacts, Receipt, Release, ReleaseFacts, Room, RoomLeft, Standing,
    Target, WriteDecision,
};
use nessa_auth_ports::domain::{OrganizationId, Owner};
use nessa_conversation_core::ConversationId;
use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    sync::{Mutex, MutexGuard, PoisonError},
};

#[derive(Clone)]
struct Answer {
    principal: String,
    request: WriteRequest,
    written: Written,
}

#[derive(Clone)]
struct Kept {
    owner: ArtifactOwner,
    name: ArtifactName,
    renamed: bool,
    place: Place,
    made_in: Option<ConversationId>,
    created_at_ms: u64,
    change: u64,
    versions: Vec<(ArtifactVersion, BlobName)>,
    comments: Comments,
    seq: u64,
    recent_at_ms: u64,
}

impl Kept {
    fn newest(&self) -> &ArtifactVersion {
        &self.versions[self.versions.len() - 1].0
    }

    fn title(&self) -> Option<&FirstLine> {
        shown_title(self.renamed, self.newest().first_line.as_ref())
    }

    fn held(&self) -> u64 {
        self.versions
            .iter()
            .map(|(version, _)| version.file.size())
            .sum()
    }
}

#[derive(Clone)]
struct LinkAnswer {
    principal: String,
    request: String,
    action: AuditAction,
    conversation: ConversationId,
    linked: Linked,
}

#[derive(Clone, Default)]
struct State {
    artifacts: BTreeMap<String, (ArtifactId, Kept)>,
    links: Vec<(ArtifactId, ChatLink)>,
    gone: HashMap<ConversationId, Released>,
    removed: HashSet<BlobName>,
    receipts: HashMap<RequestScope, VecDeque<Answer>>,
    link_receipts: HashMap<ArtifactId, VecDeque<LinkAnswer>>,
    audit: Vec<AuditEntry>,
    opened: HashMap<(String, ArtifactId), u64>,
    comment_writes: Vec<(String, u64)>,
    folders: Folders,
}

#[derive(Default)]
pub struct MemoryRecords(Mutex<State>);

struct Event<'a> {
    conversation: Option<&'a ConversationId>,
    chat_deleted: bool,
    by: &'a ActionContext,
    at_ms: u64,
}

fn refused<T>(refusal: Refusal) -> Result<T, RecordsError> {
    Err(RecordsError::Refused(refusal))
}

impl State {
    fn get(&self, id: &ArtifactId) -> Option<&Kept> {
        self.artifacts.get(&id.to_string()).map(|(_, kept)| kept)
    }

    fn get_mut(&mut self, id: &ArtifactId) -> Option<&mut Kept> {
        self.artifacts
            .get_mut(&id.to_string())
            .map(|(_, kept)| kept)
    }

    fn link_of(&self, conversation: &ConversationId, id: &ArtifactId) -> Option<&ChatLink> {
        self.links
            .iter()
            .find(|(artifact, link)| artifact == id && &link.conversation == conversation)
            .map(|(_, link)| link)
    }

    fn linked_as(&self, conversation: &ConversationId, name: &ArtifactName) -> Option<ArtifactId> {
        self.links
            .iter()
            .find(|(_, link)| {
                &link.conversation == conversation && link.name.as_ref() == Some(name)
            })
            .map(|(artifact, _)| *artifact)
    }

    fn chat_links(&self, conversation: &ConversationId) -> u64 {
        self.links
            .iter()
            .filter(|(_, link)| &link.conversation == conversation)
            .count() as u64
    }

    fn made_held(&self, conversation: &ConversationId) -> u64 {
        self.artifacts
            .values()
            .filter(|(_, kept)| kept.made_in.as_ref() == Some(conversation))
            .map(|(_, kept)| kept.held())
            .sum()
    }

    fn owner_held(&self, owner: &Owner) -> u64 {
        self.artifacts
            .values()
            .filter(|(_, kept)| &kept.owner.owner == owner)
            .map(|(_, kept)| kept.held())
            .sum()
    }

    fn held(
        &self,
        kept: Option<&Kept>,
        conversation: Option<&ConversationId>,
        owner: Option<&Owner>,
    ) -> Held {
        let made_in = kept.map_or(conversation, |kept| kept.made_in.as_ref());
        Held {
            artifact: kept.map_or(0, Kept::held),
            chat: made_in.map_or(0, |conversation| self.made_held(conversation)),
            owner: owner.map_or(0, |owner| self.owner_held(owner)),
        }
    }

    fn keep(
        &mut self,
        event: &Event<'_>,
        action: AuditAction,
        changed: Changed,
        before: Option<String>,
        after: Option<String>,
    ) {
        self.audit.push(AuditEntry {
            action,
            artifact: changed.id,
            change: changed.change,
            conversation: event.conversation.cloned(),
            chat_deleted: event.chat_deleted,
            by: event.by.clone(),
            at_ms: event.at_ms,
            before,
            after,
        });
    }

    fn bump(&mut self, id: &ArtifactId) -> Result<Changed, RecordsError> {
        let Some(kept) = self.get_mut(id) else {
            return refused(Refusal::NotFound);
        };
        kept.change += 1;
        Ok(Changed {
            id: *id,
            change: kept.change,
        })
    }

    fn made_with(&self, principal: &str, request: &str) -> bool {
        self.receipts
            .get(&RequestScope::Maker(principal.to_owned()))
            .is_some_and(|answers| {
                answers
                    .iter()
                    .any(|answer| answer.principal == principal && answer.request.id() == request)
            })
    }

    fn write(&mut self, write: ArtifactWrite, file: StoredFile) -> Result<Written, RecordsError> {
        if let (WriteTarget::Unlinked { .. }, Some(request)) = (&write.target, &write.request) {
            if self.arranged_with(write.version.author.principal_id(), request.id()) {
                return refused(Refusal::RequestConflict);
            }
        }
        if let Some((conversation, owner)) = write.target.chat() {
            let event = Event {
                conversation: Some(conversation),
                chat_deleted: false,
                by: &write.version.author,
                at_ms: write.version.recorded_at_ms,
            };
            self.move_owner(conversation, owner, &event)?;
        }
        let scope = write
            .target
            .request_scope(write.version.author.principal_id());
        let (conversation, found) = match &write.target {
            WriteTarget::Named {
                conversation,
                owner,
                name,
                ..
            } => (
                Some(conversation.clone()),
                self.linked_as(conversation, name)
                    .filter(|id| self.get(id).is_some_and(|kept| &kept.owner == owner)),
            ),
            WriteTarget::Unlinked { .. } => (None, None),
            WriteTarget::Artifact {
                id,
                chat: Some(WritingChat { conversation, .. }),
            } => (
                Some(conversation.clone()),
                self.link_of(conversation, id).map(|_| *id),
            ),
            WriteTarget::Artifact { id, chat: None } => {
                (None, self.get(id).is_some().then_some(*id))
            }
        };
        let standing_artifact = found.and_then(|id| self.get(&id));
        let target = match (standing_artifact, &write.target) {
            (Some(kept), _) => Target::Listed {
                newest: kept.newest().number,
                document: is_document(kept.newest().file.media_type()),
                same_bytes: kept.newest().file.digest() == &file.digest
                    && kept.newest().file.media_type() == &write.version.media_type,
            },
            (None, WriteTarget::Artifact { .. }) => Target::Missing,
            (None, _) => Target::New,
        };
        let owner = match (standing_artifact, &write.target) {
            (Some(kept), _) => Some(&kept.owner),
            (None, WriteTarget::Named { owner, .. } | WriteTarget::Unlinked { owner, .. }) => {
                Some(owner)
            }
            (None, WriteTarget::Artifact { .. }) => None,
        };
        let principal = write.version.author.principal_id().to_owned();
        let kept_answer = write.request.as_ref().and_then(|request| {
            self.receipts
                .get(&scope)?
                .iter()
                .find(|answer| answer.principal == principal && answer.request.id() == request.id())
                .map(|answer| Receipt {
                    answer: answer.written.clone(),
                    same_ask: answer.request.ask() == request.ask(),
                })
        });
        let decision = decide_write(
            write.ask.rule(),
            Standing {
                chat_gone: conversation
                    .as_ref()
                    .is_some_and(|conversation| self.gone.contains_key(conversation)),
                kept: kept_answer,
                comment_gone: match (standing_artifact, write.ask.comment()) {
                    (Some(kept), Some(comment)) => CommentId::parse(&comment.to_string())
                        .is_ok_and(|id| !kept.comments.holds(&id)),
                    (None, _) | (_, None) => false,
                },
                target,
                room: Room {
                    size: file.size,
                    held: self.held(
                        standing_artifact,
                        conversation.as_ref(),
                        owner.map(|owner| &owner.owner),
                    ),
                    chat_links: conversation
                        .as_ref()
                        .map_or(0, |conversation| self.chat_links(conversation)),
                },
            },
        );
        let by = write.version.author.clone();
        let event = Event {
            conversation: conversation.as_ref(),
            chat_deleted: false,
            by: &by,
            at_ms: write.version.recorded_at_ms,
        };
        let request = write.request.clone();
        let written = match (decision, found) {
            (WriteDecision::Refused(refusal), _) => return refused(refusal),
            (WriteDecision::Answered(written), _) => {
                return Ok(Written {
                    added: false,
                    ..written
                })
            }
            (WriteDecision::Unchanged { newest }, Some(id)) => Written {
                id,
                version: newest,
                change: self.get(&id).map_or(0, |kept| kept.change),
                added: false,
            },
            (WriteDecision::Add { version }, Some(id)) => {
                let blob = file.blob;
                let made = recorded(version, write.ask, write.version, file)?;
                let seq = self.audit.len() as u64 + 1;
                let Some(kept) = self.get_mut(&id) else {
                    return refused(Refusal::NotFound);
                };
                kept.seq = seq;
                kept.recent_at_ms = kept.recent_at_ms.max(made.recorded_at_ms);
                kept.versions.push((made, blob));
                let changed = self.bump(&id)?;
                self.keep(
                    &event,
                    AuditAction::Versioned,
                    changed,
                    Some((version - 1).to_string()),
                    Some(version.to_string()),
                );
                Written {
                    id,
                    version,
                    change: changed.change,
                    added: true,
                }
            }
            (WriteDecision::Create, _) => self.create(write, file, &event)?,
            (WriteDecision::Unchanged { .. } | WriteDecision::Add { .. }, None) => {
                return refused(Refusal::NotFound)
            }
        };
        if let Some(request) = request {
            let receipts = self.receipts.entry(scope).or_default();
            receipts.push_back(Answer {
                principal,
                request,
                written: written.clone(),
            });
            while receipts.len() as u64 > MAX_RECEIPTS {
                receipts.pop_front();
            }
        }
        Ok(written)
    }

    fn create(
        &mut self,
        write: ArtifactWrite,
        file: StoredFile,
        event: &Event<'_>,
    ) -> Result<Written, RecordsError> {
        let (owner, name, fresh, place) = match write.target {
            WriteTarget::Named {
                owner,
                name,
                fresh,
                project,
                ..
            } => (owner, name, fresh, Place::top_of(project)),
            WriteTarget::Unlinked {
                owner,
                name,
                fresh,
                place,
            } => (owner, name, fresh, place),
            WriteTarget::Artifact { .. } => return refused(Refusal::NotFound),
        };
        if let Arrangement::Refused(refusal) = decide_place(PlaceFacts {
            there: true,
            same_place: false,
            folder: self.folders.seen(&owner.owner, &place),
        }) {
            return refused(refusal);
        }
        if self.get(&fresh).is_some() {
            return Err(RecordsError::Corrupt("an artifact id used twice".into()));
        }
        let (at_ms, blob) = (write.version.recorded_at_ms, file.blob);
        let seq = self.audit.len() as u64 + 1;
        let changed = Changed {
            id: fresh,
            change: 1,
        };
        self.artifacts.insert(
            fresh.to_string(),
            (
                fresh,
                Kept {
                    owner,
                    name: name.clone(),
                    renamed: false,
                    place,
                    made_in: event.conversation.cloned(),
                    created_at_ms: at_ms,
                    change: 1,
                    versions: vec![(recorded(1, write.ask, write.version, file)?, blob)],
                    comments: Comments::default(),
                    seq,
                    recent_at_ms: at_ms,
                },
            ),
        );
        let shown = Some(name.as_str().to_owned());
        self.keep(event, AuditAction::Created, changed, None, shown.clone());
        if let Some(conversation) = event.conversation {
            if let Some(other) = self.linked_as(conversation, &name) {
                for (id, link) in &mut self.links {
                    if id == &other && &link.conversation == conversation {
                        link.name = None;
                    }
                }
                let changed = self.bump(&other)?;
                self.keep(event, AuditAction::NameTaken, changed, shown.clone(), None);
            }
            self.links.push((
                fresh,
                ChatLink {
                    conversation: conversation.clone(),
                    name: Some(name),
                    linked_at_ms: at_ms,
                },
            ));
            self.keep(event, AuditAction::Linked, changed, None, shown);
        }
        Ok(Written {
            id: fresh,
            version: 1,
            change: 1,
            added: true,
        })
    }

    fn link(
        &mut self,
        id: ArtifactId,
        conversation: ConversationId,
        event: &Event<'_>,
    ) -> Result<Linked, RecordsError> {
        let name = self.get(&id).map(|kept| kept.name.clone());
        if name.is_some() {
            if let Some(before) =
                self.link_answer(id, AuditAction::Linked, &conversation, event.by)?
            {
                return Ok(before);
            }
        }
        let decision = decide_link(LinkFacts {
            chat_gone: self.gone.contains_key(&conversation),
            artifact_there: name.is_some(),
            linked: self.link_of(&conversation, &id).is_some(),
            chat_links: self.chat_links(&conversation),
            name_taken: name
                .as_ref()
                .is_some_and(|name| self.linked_as(&conversation, name).is_some()),
        });
        let linked = match decision {
            LinkDecision::Refused(refusal) => return refused(refusal),
            LinkDecision::Unchanged => Linked {
                changed: self.changed(id),
                applied: false,
            },
            LinkDecision::Link { named } => {
                let name = name.filter(|_| named);
                let shown = name.as_ref().map(|name| name.as_str().to_owned());
                self.links.push((
                    id,
                    ChatLink {
                        conversation: conversation.clone(),
                        name,
                        linked_at_ms: event.at_ms,
                    },
                ));
                let changed = self.bump(&id)?;
                self.keep(event, AuditAction::Linked, changed, None, shown);
                Linked {
                    changed,
                    applied: true,
                }
            }
        };
        Ok(self.keep_link_answer(AuditAction::Linked, &conversation, event.by, linked))
    }

    fn unlink(
        &mut self,
        id: ArtifactId,
        conversation: &ConversationId,
        standing: UnlinkBy,
        event: &Event<'_>,
    ) -> Result<Linked, RecordsError> {
        if self.get(&id).is_none() {
            return refused(Refusal::NotFound);
        }
        if let Some(before) = self.link_answer(id, AuditAction::Unlinked, conversation, event.by)? {
            return Ok(before);
        }
        let applied = self.link_of(conversation, &id).is_some();
        if !applied && standing == UnlinkBy::ChatOwner {
            return refused(Refusal::NotFound);
        }
        let changed = if applied {
            self.take_link(id, conversation, event)?
        } else {
            self.changed(id)
        };
        let unlinked = Linked { changed, applied };
        Ok(self.keep_link_answer(AuditAction::Unlinked, conversation, event.by, unlinked))
    }

    fn changed(&self, id: ArtifactId) -> Changed {
        Changed {
            id,
            change: self.get(&id).map_or(0, |kept| kept.change),
        }
    }

    fn link_answer(
        &self,
        id: ArtifactId,
        action: AuditAction,
        conversation: &ConversationId,
        by: &ActionContext,
    ) -> Result<Option<Linked>, RecordsError> {
        let before = self.link_receipts.get(&id).and_then(|answers| {
            answers.iter().find(|answer| {
                answer.principal == by.principal_id() && answer.request == by.request_id()
            })
        });
        match before {
            Some(before) if before.action != action || &before.conversation != conversation => {
                refused(Refusal::RequestConflict)
            }
            before => Ok(before.map(|before| before.linked)),
        }
    }

    fn keep_link_answer(
        &mut self,
        action: AuditAction,
        conversation: &ConversationId,
        by: &ActionContext,
        linked: Linked,
    ) -> Linked {
        let answers = self.link_receipts.entry(linked.changed.id).or_default();
        answers.push_back(LinkAnswer {
            principal: by.principal_id().to_owned(),
            request: by.request_id().to_owned(),
            action,
            conversation: conversation.clone(),
            linked,
        });
        while answers.len() as u64 > MAX_RECEIPTS {
            answers.pop_front();
        }
        linked
    }

    fn take_link(
        &mut self,
        id: ArtifactId,
        conversation: &ConversationId,
        event: &Event<'_>,
    ) -> Result<Changed, RecordsError> {
        let name = self
            .link_of(conversation, &id)
            .and_then(|link| link.name.as_ref())
            .map(|name| name.as_str().to_owned());
        self.links
            .retain(|(artifact, link)| artifact != &id || &link.conversation != conversation);
        let changed = self.bump(&id)?;
        self.keep(event, AuditAction::Unlinked, changed, name, None);
        Ok(changed)
    }

    fn remove(
        &mut self,
        id: ArtifactId,
        event: &Event<'_>,
    ) -> Result<RemovedArtifact, RecordsError> {
        let Some((_, kept)) = self.artifacts.remove(&id.to_string()) else {
            return refused(Refusal::NotFound);
        };
        let changed = Changed {
            id,
            change: kept.change + 1,
        };
        let mut chats: Vec<ChatLink> = Vec::new();
        self.links.retain(|(artifact, link)| {
            if artifact == &id {
                chats.push(link.clone());
            }
            artifact != &id
        });
        chats.sort_by_key(|link| (link.linked_at_ms, link.conversation.to_string()));
        for link in &chats {
            let name = link.name.as_ref().map(|name| name.as_str().to_owned());
            let event = Event {
                conversation: Some(&link.conversation),
                ..*event
            };
            self.keep(&event, AuditAction::Unlinked, changed, name, None);
        }
        self.removed
            .extend(kept.versions.iter().map(|(_, blob)| *blob));
        self.receipts.remove(&RequestScope::Artifact(id));
        self.link_receipts.remove(&id);
        self.opened.retain(|(_, artifact), _| artifact != &id);
        self.keep(
            event,
            AuditAction::Deleted,
            changed,
            Some(kept.name.as_str().to_owned()),
            None,
        );
        Ok(RemovedArtifact {
            id,
            change: changed.change,
            chats: chats.into_iter().map(|link| link.conversation).collect(),
        })
    }

    fn release_chat(
        &mut self,
        conversation: &ConversationId,
        owner: &ArtifactOwner,
        artifacts: ChatArtifacts,
        event: &Event<'_>,
    ) -> Result<Released, RecordsError> {
        if let Some(released) = self.gone.get(conversation) {
            return Ok(released.clone());
        }
        self.move_owner(
            conversation,
            &owner.owner,
            &Event {
                chat_deleted: false,
                ..*event
            },
        )?;
        let mut released = Released::default();
        self.receipts
            .remove(&RequestScope::Chat(conversation.clone()));
        let mut linked: Vec<ArtifactId> = self
            .links
            .iter()
            .filter(|(_, link)| &link.conversation == conversation)
            .map(|(id, _)| *id)
            .collect();
        linked.sort_by_key(ToString::to_string);
        for id in linked {
            let decision = decide_release(ReleaseFacts {
                delete_asked: artifacts == ChatArtifacts::Delete,
                same_owner: self.get(&id).is_some_and(|kept| &kept.owner == owner),
                other_chats: self
                    .links
                    .iter()
                    .filter(|(artifact, link)| {
                        artifact == &id && &link.conversation != conversation
                    })
                    .count() as u64,
            });
            match decision {
                Release::Delete => released.removed.push(self.remove(id, event)?),
                Release::Unlink => {
                    released
                        .unlinked
                        .push(self.take_link(id, conversation, event)?)
                }
            }
        }
        self.gone.insert(conversation.clone(), released.clone());
        Ok(released)
    }

    fn move_owner(
        &mut self,
        conversation: &ConversationId,
        to: &Owner,
        event: &Event<'_>,
    ) -> Result<Vec<Changed>, RecordsError> {
        if self.gone.contains_key(conversation) {
            return Ok(Vec::new());
        }
        let mut made = Vec::new();
        let mut left_behind = Vec::new();
        for (id, kept) in self.artifacts.values() {
            if kept.made_in.as_ref() == Some(conversation)
                && &kept.owner.owner != to
                && kept.place.folder().is_some()
            {
                left_behind.push((*id, Place::top_of(self.folders.project_of(&kept.place))));
            }
        }
        for (id, place) in left_behind {
            self.place_artifact(id, &place, event)?;
        }
        for (id, kept) in self.artifacts.values_mut() {
            if kept.made_in.as_ref() == Some(conversation) && &kept.owner.owner != to {
                made.push((*id, kept.owner.owner.clone()));
                kept.owner.owner = to.clone();
            }
        }
        made.into_iter()
            .map(|(id, from)| {
                let changed = self.bump(&id)?;
                self.keep(
                    event,
                    AuditAction::OwnerMoved,
                    changed,
                    Some(owner_text(&from)),
                    Some(owner_text(to)),
                );
                Ok(changed)
            })
            .collect()
    }

    fn shown(&self, id: ArtifactId) -> Option<Artifact> {
        self.get(&id).map(|kept| Artifact {
            id,
            owner: kept.owner.clone(),
            name: kept.name.clone(),
            renamed: kept.renamed,
            place: kept.place.clone(),
            made_in: kept.made_in.clone(),
            created_at_ms: kept.created_at_ms,
            change: kept.change,
            held: kept.held(),
            newest: kept.newest().clone(),
        })
    }
}

fn recorded(
    number: u32,
    ask: VersionAsk,
    draft: VersionDraft,
    file: StoredFile,
) -> Result<ArtifactVersion, RecordsError> {
    Ok(ArtifactVersion {
        number,
        file: PublishedFile::new(file.digest, draft.media_type, file.size)
            .map_err(|error| RecordsError::Corrupt(error.to_string()))?,
        source: draft.source,
        author: draft.author,
        contributors: draft.contributors,
        recorded_at_ms: draft.recorded_at_ms,
        replaced: ask.replaced().cloned(),
        comment: ask.comment(),
        first_line: file.first_line,
    })
}

impl MemoryRecords {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl ArtifactRecords for MemoryRecords {
    async fn write(&self, write: ArtifactWrite, file: StoredFile) -> Result<Written, RecordsError> {
        let mut state = self.state();
        let before = state.clone();
        let written = state.write(write, file);
        if written.is_err() {
            *state = before;
        }
        written
    }

    async fn answered(
        &self,
        scope: RequestScope,
        author: ActionContext,
        request: WriteRequest,
    ) -> Result<Option<Written>, RecordsError> {
        let state = self.state();
        let kept = state
            .receipts
            .get(&scope)
            .into_iter()
            .flatten()
            .find(|kept| {
                kept.principal == author.principal_id() && kept.request.id() == request.id()
            });
        match kept {
            Some(kept) if kept.request.ask() != request.ask() => {
                Err(RecordsError::Refused(Refusal::RequestConflict))
            }
            kept => Ok(kept.map(|kept| Written {
                added: false,
                ..kept.written.clone()
            })),
        }
    }

    async fn link(
        &self,
        id: ArtifactId,
        conversation: ConversationId,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Linked, RecordsError> {
        let event = Event {
            conversation: Some(&conversation),
            chat_deleted: false,
            by: &by,
            at_ms,
        };
        self.state().link(id, conversation.clone(), &event)
    }

    async fn unlink(
        &self,
        id: ArtifactId,
        conversation: ConversationId,
        by: ActionContext,
        standing: UnlinkBy,
        at_ms: u64,
    ) -> Result<Linked, RecordsError> {
        let event = Event {
            conversation: Some(&conversation),
            chat_deleted: false,
            by: &by,
            at_ms,
        };
        self.state().unlink(id, &conversation, standing, &event)
    }

    async fn delete(
        &self,
        id: ArtifactId,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<RemovedArtifact, RecordsError> {
        let event = Event {
            conversation: None,
            chat_deleted: false,
            by: &by,
            at_ms,
        };
        let mut state = self.state();
        if state.get(&id).is_some() {
            return state.remove(id, &event);
        }
        let told = |entry: &&AuditEntry| entry.artifact == id;
        let Some(change) = state
            .audit
            .iter()
            .filter(told)
            .find(|entry| {
                entry.action == AuditAction::Deleted
                    && entry.by.principal_id() == by.principal_id()
                    && entry.by.request_id() == by.request_id()
            })
            .map(|entry| entry.change)
        else {
            return refused(Refusal::NotFound);
        };
        Ok(RemovedArtifact {
            id,
            change,
            chats: state
                .audit
                .iter()
                .filter(told)
                .filter(|entry| entry.action == AuditAction::Unlinked && entry.change == change)
                .filter_map(|entry| entry.conversation.clone())
                .collect(),
        })
    }

    async fn release_chat(
        &self,
        conversation: ConversationId,
        owner: ArtifactOwner,
        artifacts: ChatArtifacts,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Released, RecordsError> {
        let event = Event {
            conversation: Some(&conversation),
            chat_deleted: true,
            by: &by,
            at_ms,
        };
        self.state()
            .release_chat(&conversation, &owner, artifacts, &event)
    }

    async fn move_owner(
        &self,
        conversation: ConversationId,
        to: Owner,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Vec<Changed>, RecordsError> {
        let event = Event {
            conversation: Some(&conversation),
            chat_deleted: false,
            by: &by,
            at_ms,
        };
        self.state().move_owner(&conversation, &to, &event)
    }

    async fn arrange(&self, ask: ArrangeAsk) -> Result<Arranged, RecordsError> {
        self.state().arrange(&ask)
    }

    async fn arranged(&self, ask: ArrangeAsk) -> Result<Option<Arranged>, RecordsError> {
        self.state().arranged_before(&ask)
    }

    async fn leave_project(
        &self,
        project: ProjectId,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<(), RecordsError> {
        let event = Event {
            conversation: None,
            chat_deleted: false,
            by: &by,
            at_ms,
        };
        self.state().leave_project(&project, &event)
    }

    async fn folder(&self, id: FolderId) -> Result<Option<Folder>, RecordsError> {
        Ok(self.state().folders.get(id).cloned())
    }

    async fn folders(&self, walk: FolderWalk) -> Result<Vec<ListedFolder>, RecordsError> {
        Ok(self.state().folders.walk(&walk))
    }

    async fn folder_audit(&self, id: FolderId) -> Result<Vec<FolderAuditEntry>, RecordsError> {
        Ok(self.state().folders.audit(id))
    }

    async fn owned(
        &self,
        owner: Owner,
        after: Option<ArtifactId>,
        limit: usize,
    ) -> Result<Vec<Changed>, RecordsError> {
        let after = after.map(|id| id.to_string()).unwrap_or_default();
        let state = self.state();
        let owned = state
            .artifacts
            .iter()
            .filter(|(id, (_, kept))| id.as_str() > after.as_str() && kept.owner.owner == owner);
        Ok(owned
            .take(limit)
            .map(|(_, (id, kept))| Changed {
                id: *id,
                change: kept.change,
            })
            .collect())
    }

    async fn artifact(&self, id: ArtifactId) -> Result<Option<Artifact>, RecordsError> {
        Ok(self.state().shown(id))
    }

    async fn versions(&self, id: ArtifactId) -> Result<Vec<ArtifactVersion>, RecordsError> {
        Ok(self.state().get(&id).map_or_else(Vec::new, |kept| {
            kept.versions
                .iter()
                .map(|(version, _)| version.clone())
                .collect()
        }))
    }

    async fn version(
        &self,
        id: ArtifactId,
        number: u32,
    ) -> Result<Option<(ArtifactVersion, BlobName)>, RecordsError> {
        Ok(self.state().get(&id).and_then(|kept| {
            kept.versions
                .iter()
                .find(|(version, _)| version.number == number)
                .cloned()
        }))
    }

    async fn in_chat(
        &self,
        conversation: ConversationId,
    ) -> Result<Vec<LinkedArtifact>, RecordsError> {
        let state = self.state();
        let mut linked: Vec<LinkedArtifact> = state
            .links
            .iter()
            .filter(|(_, link)| link.conversation == conversation)
            .filter_map(|(id, link)| {
                Some(LinkedArtifact {
                    link: link.clone(),
                    artifact: state.shown(*id)?,
                })
            })
            .collect();
        linked.sort_by_key(|linked| state.get(&linked.artifact.id).map(|kept| kept.seq));
        Ok(linked)
    }

    async fn chats(&self, id: ArtifactId) -> Result<Vec<ChatLink>, RecordsError> {
        let mut chats: Vec<ChatLink> = self
            .state()
            .links
            .iter()
            .filter(|(artifact, _)| artifact == &id)
            .map(|(_, link)| link.clone())
            .collect();
        chats.sort_by_key(|link| (link.linked_at_ms, link.conversation.to_string()));
        Ok(chats)
    }

    async fn audit(&self, id: ArtifactId) -> Result<Vec<AuditEntry>, RecordsError> {
        Ok(self
            .state()
            .audit
            .iter()
            .filter(|entry| entry.artifact == id)
            .cloned()
            .collect())
    }

    async fn comments(&self, id: ArtifactId, after: u64) -> Result<CommentsRead, RecordsError> {
        self.state().read_comments(&id, after)
    }

    async fn replies(
        &self,
        id: ArtifactId,
        thread: CommentId,
        before: u64,
    ) -> Result<RepliesRead, RecordsError> {
        self.state().read_replies(&id, &thread, before)
    }

    async fn open_threads(
        &self,
        conversation: ConversationId,
    ) -> Result<HashMap<ArtifactId, u32>, RecordsError> {
        Ok(self.state().open_threads(&conversation))
    }

    async fn room_left(
        &self,
        id: ArtifactId,
        conversation: Option<ConversationId>,
    ) -> Result<Option<RoomLeft>, RecordsError> {
        let state = self.state();
        let linked = conversation
            .as_ref()
            .is_none_or(|conversation| state.link_of(conversation, &id).is_some());
        Ok(state.get(&id).filter(|_| linked).map(|kept| {
            room_left(
                kept.newest().number,
                state.held(Some(kept), conversation.as_ref(), Some(&kept.owner.owner)),
            )
        }))
    }

    async fn holds_thread(&self, id: ArtifactId, thread: CommentId) -> Result<bool, RecordsError> {
        Ok(self
            .state()
            .get(&id)
            .is_some_and(|kept| kept.comments.holds(&thread)))
    }

    async fn comment(&self, write: CommentWrite) -> Result<CommentWritten, RecordsError> {
        self.state().comment(&write)
    }

    async fn walk(&self, walk: LibraryWalk) -> Result<Vec<ListedArtifact>, RecordsError> {
        Ok(self.state().walk(&walk))
    }

    async fn facets(
        &self,
        organization: Option<OrganizationId>,
        name_holds: Option<FoldedName>,
        bound: FacetsBound,
    ) -> Result<Option<Vec<LibraryFacet>>, RecordsError> {
        Ok(self
            .state()
            .facets(organization.as_ref(), name_holds.as_ref(), bound))
    }

    async fn mark_opened(&self, mark: OpenedMark) -> Result<Marked, RecordsError> {
        self.state().mark_opened(&mark)
    }

    async fn published(
        &self,
        conversation: ConversationId,
        file: PublishedFile,
    ) -> Result<Option<(ArtifactVersion, BlobName)>, RecordsError> {
        let state = self.state();
        let mut linked: Vec<&ArtifactId> = state
            .links
            .iter()
            .filter(|(_, link)| link.conversation == conversation)
            .map(|(id, _)| id)
            .collect();
        linked.sort_by_key(ToString::to_string);
        Ok(linked
            .into_iter()
            .filter_map(|id| state.get(id))
            .flat_map(|kept| &kept.versions)
            .find(|(version, _)| version.file == file)
            .cloned())
    }

    async fn named_blobs(&self) -> Result<HashSet<BlobName>, RecordsError> {
        Ok(self
            .state()
            .artifacts
            .values()
            .flat_map(|(_, kept)| kept.versions.iter().map(|(_, blob)| *blob))
            .collect())
    }

    async fn removed_blobs(&self) -> Result<Vec<BlobName>, RecordsError> {
        Ok(self.state().removed.iter().copied().collect())
    }

    async fn forget_blobs(&self, blobs: Vec<BlobName>) -> Result<(), RecordsError> {
        let mut state = self.state();
        for blob in blobs {
            state.removed.remove(&blob);
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct MemoryBytes(Mutex<HashMap<BlobName, Vec<u8>>>);

impl MemoryBytes {
    fn files(&self) -> MutexGuard<'_, HashMap<BlobName, Vec<u8>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl ArtifactBytes for MemoryBytes {
    async fn put(&self, blob: BlobName, bytes: Vec<u8>) -> Result<(), BytesError> {
        self.files().insert(blob, bytes);
        Ok(())
    }

    async fn read(
        &self,
        blob: BlobName,
        offset: u64,
        max_bytes: usize,
    ) -> Result<Vec<u8>, BytesError> {
        let files = self.files();
        let bytes = files.get(&blob).ok_or(BytesError::Missing)?;
        let start = usize::try_from(offset)
            .unwrap_or(usize::MAX)
            .min(bytes.len());
        let end = start.saturating_add(max_bytes).min(bytes.len());
        Ok(bytes[start..end].to_vec())
    }

    async fn remove(&self, blob: BlobName) -> Result<(), BytesError> {
        self.files()
            .remove(&blob)
            .map(|_| ())
            .ok_or(BytesError::Missing)
    }

    async fn list(&self) -> Result<Vec<BlobName>, BytesError> {
        Ok(self.files().keys().copied().collect())
    }
}
