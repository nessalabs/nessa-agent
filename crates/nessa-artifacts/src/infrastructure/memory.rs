use crate::application::{
    Artifact, ArtifactVersion, ArtifactWrite, AuditAction, AuditEntry, Changed, ChatArtifacts,
    ChatLink, LinkedArtifact, Released, RemovedArtifact, VersionDraft, WriteTarget, Written,
};
use crate::application::{ArtifactBytes, ArtifactRecords, BytesError, RecordsError, StoredFile};
use crate::domain::{BlobName, Refusal, MAX_RECEIPTS};
use async_trait::async_trait;
use nessa_artifacts_core::{
    decide_link, decide_release, decide_write, LinkDecision, LinkFacts, Release, ReleaseFacts,
    Room, Standing, Target, WriteDecision,
};
use nessa_auth::domain::Owner;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::{
    permissions::ActionContext,
    sessions::{is_document, ArtifactId, ArtifactName, PublishedFile},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    sync::{Mutex, MutexGuard, PoisonError},
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Scope {
    Chat(ConversationId),
    Owner(Owner),
    Artifact(ArtifactId),
}

struct Receipt {
    principal: String,
    request: String,
    written: Written,
}

struct Kept {
    owner: Owner,
    name: ArtifactName,
    made_in: Option<ConversationId>,
    created_at_ms: u64,
    change: u64,
    versions: Vec<(ArtifactVersion, BlobName)>,
}

impl Kept {
    fn newest(&self) -> &ArtifactVersion {
        &self.versions[self.versions.len() - 1].0
    }

    fn held(&self) -> u64 {
        self.versions
            .iter()
            .map(|(version, _)| version.file.size())
            .sum()
    }
}

#[derive(Default)]
struct State {
    artifacts: BTreeMap<String, (ArtifactId, Kept)>,
    links: Vec<(ArtifactId, ChatLink)>,
    gone: HashSet<ConversationId>,
    receipts: HashMap<Scope, VecDeque<Receipt>>,
    audit: Vec<AuditEntry>,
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

    fn chat_room(&self, conversation: &ConversationId) -> (u64, u64) {
        self.links
            .iter()
            .filter(|(_, link)| &link.conversation == conversation)
            .fold((0, 0), |(links, held), (id, _)| {
                (links + 1, held + self.get(id).map_or(0, Kept::held))
            })
    }

    fn owner_held(&self, owner: &Owner) -> u64 {
        self.artifacts
            .values()
            .filter(|(_, kept)| &kept.owner == owner)
            .map(|(_, kept)| kept.held())
            .sum()
    }

    fn keep(
        &mut self,
        event: &Event<'_>,
        action: AuditAction,
        artifact: ArtifactId,
        before: Option<String>,
        after: Option<String>,
    ) {
        self.audit.push(AuditEntry {
            action,
            artifact,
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

    fn write(&mut self, write: ArtifactWrite, file: StoredFile) -> Result<Written, RecordsError> {
        let (scope, conversation, found) = match &write.target {
            WriteTarget::Named {
                conversation, name, ..
            } => (
                Scope::Chat(conversation.clone()),
                Some(conversation.clone()),
                self.linked_as(conversation, name),
            ),
            WriteTarget::Unlinked { owner, .. } => (Scope::Owner(owner.clone()), None, None),
            WriteTarget::Artifact {
                id,
                conversation: Some(conversation),
            } => (
                Scope::Chat(conversation.clone()),
                Some(conversation.clone()),
                self.link_of(conversation, id).map(|_| *id),
            ),
            WriteTarget::Artifact {
                id,
                conversation: None,
            } => (
                Scope::Artifact(*id),
                None,
                self.get(id).is_some().then_some(*id),
            ),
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
        let (chat_links, chat_held) = conversation
            .as_ref()
            .map_or((0, 0), |conversation| self.chat_room(conversation));
        let principal = write.version.author.principal_id().to_owned();
        let kept_answer = write.request.as_ref().and_then(|request| {
            self.receipts
                .get(&scope)?
                .iter()
                .find(|receipt| receipt.principal == principal && &receipt.request == request)
        });
        let decision = decide_write(
            write.ask,
            Standing {
                chat_gone: conversation
                    .as_ref()
                    .is_some_and(|conversation| self.gone.contains(conversation)),
                kept: kept_answer.map(|receipt| receipt.written.clone()),
                target,
                room: Room {
                    size: file.size,
                    artifact_held: standing_artifact.map_or(0, Kept::held),
                    chat_held,
                    owner_held: owner.map_or(0, |owner| self.owner_held(owner)),
                    chat_links,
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
                let made = recorded(version, write.version, file)?;
                let Some(kept) = self.get_mut(&id) else {
                    return refused(Refusal::NotFound);
                };
                kept.versions.push((made, file.blob));
                let changed = self.bump(&id)?;
                self.keep(
                    &event,
                    AuditAction::Versioned,
                    id,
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
            receipts.push_back(Receipt {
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
        let (WriteTarget::Named {
            owner, name, fresh, ..
        }
        | WriteTarget::Unlinked { owner, name, fresh }) = write.target
        else {
            return refused(Refusal::NotFound);
        };
        let at_ms = write.version.recorded_at_ms;
        self.artifacts.insert(
            fresh.to_string(),
            (
                fresh,
                Kept {
                    owner,
                    name: name.clone(),
                    made_in: event.conversation.cloned(),
                    created_at_ms: at_ms,
                    change: 1,
                    versions: vec![(recorded(1, write.version, file)?, file.blob)],
                },
            ),
        );
        let shown = Some(name.as_str().to_owned());
        self.keep(event, AuditAction::Created, fresh, None, shown.clone());
        if let Some(conversation) = event.conversation {
            self.links.push((
                fresh,
                ChatLink {
                    conversation: conversation.clone(),
                    name: Some(name),
                    linked_at_ms: at_ms,
                },
            ));
            self.keep(event, AuditAction::Linked, fresh, None, shown);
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
    ) -> Result<Changed, RecordsError> {
        let name = self.get(&id).map(|kept| kept.name.clone());
        let decision = decide_link(LinkFacts {
            chat_gone: self.gone.contains(&conversation),
            artifact_there: name.is_some(),
            linked: self.link_of(&conversation, &id).is_some(),
            chat_links: self.chat_room(&conversation).0,
            name_taken: name
                .as_ref()
                .is_some_and(|name| self.linked_as(&conversation, name).is_some()),
        });
        match decision {
            LinkDecision::Refused(refusal) => refused(refusal),
            LinkDecision::Unchanged => Ok(Changed {
                id,
                change: self.get(&id).map_or(0, |kept| kept.change),
            }),
            LinkDecision::Link { named } => {
                let name = name.filter(|_| named);
                let shown = name.as_ref().map(|name| name.as_str().to_owned());
                self.links.push((
                    id,
                    ChatLink {
                        conversation,
                        name,
                        linked_at_ms: event.at_ms,
                    },
                ));
                self.keep(event, AuditAction::Linked, id, None, shown);
                self.bump(&id)
            }
        }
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
        self.keep(event, AuditAction::Unlinked, id, name, None);
        self.bump(&id)
    }

    fn remove(
        &mut self,
        id: ArtifactId,
        event: &Event<'_>,
    ) -> Result<RemovedArtifact, RecordsError> {
        let Some((_, kept)) = self.artifacts.remove(&id.to_string()) else {
            return refused(Refusal::NotFound);
        };
        self.links.retain(|(artifact, _)| artifact != &id);
        self.receipts.remove(&Scope::Artifact(id));
        self.keep(
            event,
            AuditAction::Deleted,
            id,
            Some(kept.name.as_str().to_owned()),
            None,
        );
        Ok(RemovedArtifact {
            id,
            change: kept.change + 1,
            blobs: kept.versions.iter().map(|(_, blob)| *blob).collect(),
        })
    }

    fn release_chat(
        &mut self,
        conversation: &ConversationId,
        owner: &Owner,
        artifacts: ChatArtifacts,
        event: &Event<'_>,
    ) -> Result<Released, RecordsError> {
        let mut released = Released::default();
        if !self.gone.insert(conversation.clone()) {
            return Ok(released);
        }
        self.receipts.remove(&Scope::Chat(conversation.clone()));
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
        Ok(released)
    }

    fn move_owner(
        &mut self,
        conversation: &ConversationId,
        from: &Owner,
        to: &Owner,
        event: &Event<'_>,
    ) -> Result<Vec<Changed>, RecordsError> {
        let mut made = Vec::new();
        for (id, kept) in self.artifacts.values_mut() {
            if kept.made_in.as_ref() == Some(conversation) && &kept.owner == from {
                kept.owner = to.clone();
                made.push(*id);
            }
        }
        made.into_iter()
            .map(|id| {
                self.keep(
                    event,
                    AuditAction::OwnerMoved,
                    id,
                    Some(from.subject().cedar_id()),
                    Some(to.subject().cedar_id()),
                );
                self.bump(&id)
            })
            .collect()
    }

    fn shown(&self, id: ArtifactId) -> Option<Artifact> {
        self.get(&id).map(|kept| Artifact {
            id,
            owner: kept.owner.clone(),
            name: kept.name.clone(),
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
        replaced: draft.replaced,
        comment: draft.comment,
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
        self.state().write(write, file)
    }

    async fn link(
        &self,
        id: ArtifactId,
        conversation: ConversationId,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Changed, RecordsError> {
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
        at_ms: u64,
    ) -> Result<Changed, RecordsError> {
        let event = Event {
            conversation: Some(&conversation),
            chat_deleted: false,
            by: &by,
            at_ms,
        };
        let mut state = self.state();
        let Some(change) = state.get(&id).map(|kept| kept.change) else {
            return refused(Refusal::NotFound);
        };
        if state.link_of(&conversation, &id).is_none() {
            return Ok(Changed { id, change });
        }
        state.take_link(id, &conversation, &event)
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
        self.state().remove(id, &event)
    }

    async fn release_chat(
        &self,
        conversation: ConversationId,
        owner: Owner,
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
        from: Owner,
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
        self.state().move_owner(&conversation, &from, &to, &event)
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
        linked.sort_by_key(|linked| (linked.link.linked_at_ms, linked.artifact.id.to_string()));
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

    async fn named_blobs(&self) -> Result<HashSet<BlobName>, RecordsError> {
        Ok(self
            .state()
            .artifacts
            .values()
            .flat_map(|(_, kept)| kept.versions.iter().map(|(_, blob)| *blob))
            .collect())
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
