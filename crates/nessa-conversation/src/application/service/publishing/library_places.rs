use super::super::{supervised, ConversationCaller, ConversationError, ConversationService};
use super::artifact_library::LIBRARY_SCAN_BUDGET;
use super::artifacts::{store_error, write_request};
use super::publish_file::fresh_id;
use crate::application::{
    media_type_for, AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource,
    AccessSubject, LibraryRefusal, RequestShape,
};
use crate::domain::ChannelId;
use nessa_agent_domain::common::value_objects::MediaType;
use nessa_agent_ports::agent_execution::sessions::{ArtifactId, ArtifactName, ArtifactSource};
use nessa_artifacts::{
    application::{
        Arrange, ArrangeAsk, Arranged, Artifact, ArtifactOwner, ArtifactWrite, Folder, FolderWalk,
        ListedFolder, RequestScope, VersionAsk, VersionDraft, WriteRequest, WriteTarget, Written,
    },
    domain::{FolderId, Place, ProjectId, ANCHORABLE_MEDIA_TYPE},
};
use nessa_auth::{
    application::owner_moves::OwnersSteady,
    domain::{AppNamespace, Owner},
};
use nessa_conversation_core::ConversationId;
use std::collections::HashMap;

const NEW_DOCUMENT: &[u8] = b"\n";

const FOLDER_BATCH: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LibraryChange {
    NewFolder {
        name: ArtifactName,
        place: Place,
    },
    RenameFolder {
        id: FolderId,
        expected: ArtifactName,
        name: ArtifactName,
    },
    MoveFolder {
        id: FolderId,
        place: Place,
    },
    DeleteFolder {
        id: FolderId,
    },
    RenameArtifact {
        id: ArtifactId,
        expected: ArtifactName,
        name: ArtifactName,
    },
    MoveArtifact {
        id: ArtifactId,
        place: Place,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewArtifact {
    pub name: ArtifactName,
    pub media_type: MediaType,
    pub bytes: Vec<u8>,
    pub place: Place,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoldersPage {
    pub folders: Vec<Folder>,
    pub next: Option<u64>,
}

impl LibraryChange {
    fn arrange(self, owner: Owner, same_kind: bool) -> Arrange {
        match self {
            Self::NewFolder { name, place } => Arrange::NewFolder {
                owner,
                name,
                place,
                fresh: FolderId::fresh(),
            },
            Self::RenameFolder { id, expected, name } => {
                Arrange::RenameFolder { id, expected, name }
            }
            Self::MoveFolder { id, place } => Arrange::MoveFolder { id, place },
            Self::DeleteFolder { id } => Arrange::DeleteFolder { id },
            Self::RenameArtifact { id, expected, name } => Arrange::RenameArtifact {
                id,
                expected,
                name,
                same_kind,
            },
            Self::MoveArtifact { id, place } => Arrange::MoveArtifact { id, place },
        }
    }
}

pub fn library_place(folder: Option<&str>, channel: Option<&str>) -> Option<Place> {
    match (folder, channel) {
        (None, None) => Some(Place::Top),
        (Some(id), None) => FolderId::parse(id).map(Place::Folder),
        (None, Some(channel)) => ChannelId::new(channel)
            .ok()
            .as_ref()
            .and_then(project_of)
            .map(Place::Project),
        (Some(_), Some(_)) => None,
    }
}

fn no_folder() -> ConversationError {
    ConversationError::Library(LibraryRefusal::FolderNotFound)
}

pub(in crate::application::service) fn project_of(channel: &ChannelId) -> Option<ProjectId> {
    match channel.is_default() {
        true => None,
        false => ProjectId::new(channel.as_str()),
    }
}

impl ConversationService {
    fn may_in_library(
        &self,
        action: AccessAction,
        caller: &ConversationCaller,
        owner: &Owner,
    ) -> Result<bool, ConversationError> {
        let decision = self.inner.access_policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization: &caller.organization_id,
                principal: &caller.principal_id,
                app_namespace: &AppNamespace::DEFAULT,
            },
            action,
            resource: AccessResource::Library {
                owner,
                app_namespace: &AppNamespace::DEFAULT,
            },
            held: None,
            request: RequestShape::default(),
            target: None,
        });
        match decision {
            AccessDecision::Allow { .. } => Ok(true),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(ConversationError::Unavailable),
            AccessDecision::Deny(_) => Ok(false),
        }
    }

    async fn changeable_folder(
        &self,
        caller: &ConversationCaller,
        id: FolderId,
    ) -> Result<Folder, ConversationError> {
        let folder = self
            .artifacts()?
            .folder(id)
            .await
            .map_err(store_error)?
            .ok_or_else(no_folder)?;
        match self.may_in_library(AccessAction::LibraryEdit, caller, &folder.owner)? {
            true => Ok(folder),
            false => Err(no_folder()),
        }
    }

    async fn owner_in(
        &self,
        caller: &ConversationCaller,
        place: &Place,
        _steady: &OwnersSteady,
    ) -> Result<Owner, ConversationError> {
        let owner = match place {
            Place::Folder(id) => return Ok(self.changeable_folder(caller, *id).await?.owner),
            Place::Project(project) => {
                let channel = ChannelId::new(project.as_str())
                    .map_err(|_| ConversationError::InvalidInput)?;
                self.channel_use_owner(caller, &channel)
                    .await?
                    .ok_or(ConversationError::InvalidInput)?
            }
            Place::Top => {
                Owner::person(caller.organization_id.clone(), caller.principal_id.clone())
            }
        };
        match self.may_in_library(AccessAction::LibraryEdit, caller, &owner)? {
            true => Ok(owner),
            false => Err(ConversationError::Library(LibraryRefusal::OtherOwner)),
        }
    }

    pub async fn change_library(
        &self,
        caller: ConversationCaller,
        change: LibraryChange,
    ) -> Result<Arranged, ConversationError> {
        let service = self.clone();
        supervised(async move {
            let changed = service
                .change_library_admitted(&caller, change.clone())
                .await;
            match changed {
                Err(
                    gone @ (ConversationError::Library(LibraryRefusal::FolderNotFound)
                    | ConversationError::ArtifactNotFound),
                ) => service.arranged_before(&caller, change).await?.ok_or(gone),
                changed => changed,
            }
        })
        .await
    }

    async fn arranged_before(
        &self,
        caller: &ConversationCaller,
        change: LibraryChange,
    ) -> Result<Option<Arranged>, ConversationError> {
        let ask = self.arrange_ask(caller, change)?;
        self.artifacts()?.arranged(ask).await.map_err(store_error)
    }

    fn arrange_ask(
        &self,
        caller: &ConversationCaller,
        change: LibraryChange,
    ) -> Result<ArrangeAsk, ConversationError> {
        let person = Owner::person(caller.organization_id.clone(), caller.principal_id.clone());
        Ok(ArrangeAsk {
            arrange: change.arrange(person, true),
            by: caller.actor()?,
            at_ms: self.inner.clock.unix_milliseconds(),
        })
    }

    async fn change_library_admitted(
        &self,
        caller: &ConversationCaller,
        change: LibraryChange,
    ) -> Result<Arranged, ConversationError> {
        let _admission = self.admit().await?;
        let store = self.artifacts()?;
        let person = Owner::person(caller.organization_id.clone(), caller.principal_id.clone());
        let ask = self.arrange_ask(caller, change.clone())?;
        if let Some(before) = store.arranged(ask.clone()).await.map_err(store_error)? {
            return Ok(before);
        }
        let steady = self.inner.owner_moves.steady().await;
        let mut owner = person;
        let mut same_kind = true;
        let of_a_folder = matches!(
            change,
            LibraryChange::RenameFolder { .. }
                | LibraryChange::MoveFolder { .. }
                | LibraryChange::DeleteFolder { .. }
        );
        match &change {
            LibraryChange::NewFolder { place, .. } => {
                owner = self.owner_in(caller, place, &steady).await?;
            }
            LibraryChange::RenameFolder { id, .. } | LibraryChange::DeleteFolder { id } => {
                self.changeable_folder(caller, *id).await?;
            }
            LibraryChange::MoveFolder { id, place } => {
                self.changeable_folder(caller, *id).await?;
                self.owner_in(caller, place, &steady).await?;
            }
            LibraryChange::RenameArtifact { id, name, .. } => {
                self.admit_owned(AccessAction::ArtifactArrange, caller, *id, &steady)
                    .await?;
                let held = self.artifact_there(*id).await?.name;
                same_kind = media_type_for(name.as_str()) == media_type_for(held.as_str());
            }
            LibraryChange::MoveArtifact { id, place } => {
                self.admit_owned(AccessAction::ArtifactArrange, caller, *id, &steady)
                    .await?;
                self.owner_in(caller, place, &steady).await?;
            }
        }
        let renamed_or_moved = match &change {
            LibraryChange::RenameArtifact { id, .. } | LibraryChange::MoveArtifact { id, .. } => {
                Some(*id)
            }
            _ => None,
        };
        let arranged = store
            .arrange(ArrangeAsk {
                arrange: change.arrange(owner, same_kind),
                ..ask
            })
            .await
            .map_err(|error| match store_error(error) {
                ConversationError::ArtifactNotFound if of_a_folder => no_folder(),
                error => error,
            })?;
        for artifact in arranged
            .emptied
            .iter()
            .map(|left| left.id)
            .chain(renamed_or_moved)
        {
            self.artifacts_changed(artifact).await;
        }
        Ok(arranged)
    }

    pub async fn create_artifact(
        &self,
        caller: ConversationCaller,
        name: ArtifactName,
        place: Place,
    ) -> Result<Artifact, ConversationError> {
        let service = self.clone();
        supervised(async move { service.create_document(&caller, name, place).await }).await
    }

    async fn create_document(
        &self,
        caller: &ConversationCaller,
        name: ArtifactName,
        place: Place,
    ) -> Result<Artifact, ConversationError> {
        let media_type = media_type_for(name.as_str());
        if media_type.as_str() != ANCHORABLE_MEDIA_TYPE {
            return Err(ConversationError::InvalidInput);
        }
        let request = write_request(
            &caller.action_id,
            &serde_json::json!(["create", name.as_str(), place.to_string()]),
        )?;
        let new = NewArtifact {
            name,
            media_type,
            bytes: NEW_DOCUMENT.to_vec(),
            place,
        };
        let _admission = self.admit().await?;
        let steady = self.inner.owner_moves.steady().await;
        let made = match self.made_before(caller, &request).await? {
            Some(made) => {
                self.admit_owned(AccessAction::ArtifactArrange, caller, made.id, &steady)
                    .await?;
                made
            }
            None => self.make_new(caller, request, new, &steady).await?,
        };
        self.artifact_there(made.id).await
    }

    async fn made_before(
        &self,
        caller: &ConversationCaller,
        request: &WriteRequest,
    ) -> Result<Option<Written>, ConversationError> {
        let author = caller.actor()?;
        self.artifacts()?
            .answered(
                RequestScope::Maker(author.principal_id().to_owned()),
                author,
                request.clone(),
            )
            .await
            .map_err(store_error)
    }

    async fn make_new(
        &self,
        caller: &ConversationCaller,
        request: WriteRequest,
        new: NewArtifact,
        steady: &OwnersSteady,
    ) -> Result<Written, ConversationError> {
        let store = self.artifacts()?;
        let author = caller.actor()?;
        let owner = ArtifactOwner {
            owner: self.owner_in(caller, &new.place, steady).await?,
            app: AppNamespace::DEFAULT,
        };
        let write = ArtifactWrite {
            target: WriteTarget::Unlinked {
                owner,
                name: new.name,
                fresh: fresh_id().ok_or(ConversationError::Unavailable)?,
                place: new.place,
            },
            ask: VersionAsk::Publish,
            request: Some(request),
            version: VersionDraft {
                media_type: new.media_type,
                source: ArtifactSource::Person,
                author,
                contributors: Vec::new(),
                recorded_at_ms: self.inner.clock.unix_milliseconds(),
            },
        };
        store.write(new.bytes, write).await.map_err(store_error)
    }

    pub async fn make_artifact(
        &self,
        caller: ConversationCaller,
        request: WriteRequest,
        new: NewArtifact,
    ) -> Result<Written, ConversationError> {
        let service = self.clone();
        supervised(async move { service.make_once(&caller, request, new).await }).await
    }

    async fn make_once(
        &self,
        caller: &ConversationCaller,
        request: WriteRequest,
        new: NewArtifact,
    ) -> Result<Written, ConversationError> {
        let _admission = self.admit().await?;
        let steady = self.inner.owner_moves.steady().await;
        match self.made_before(caller, &request).await? {
            Some(made) => Ok(made),
            None => self.make_new(caller, request, new, &steady).await,
        }
    }

    pub async fn library_folders(
        &self,
        caller: &ConversationCaller,
        channel: Option<ChannelId>,
        after: u64,
        limit: usize,
    ) -> Result<FoldersPage, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        let store = self.artifacts()?;
        let project = channel.as_ref().and_then(project_of);
        let mut readable: HashMap<Owner, bool> = HashMap::new();
        let mut folders = Vec::new();
        let mut at = after;
        let mut scanned = 0;
        loop {
            let batch = store
                .folders(FolderWalk {
                    project: project.clone(),
                    after: at,
                    limit: FOLDER_BATCH,
                })
                .await
                .map_err(store_error)?;
            let whole = batch.len() < FOLDER_BATCH;
            for ListedFolder { seq, folder } in batch {
                let reads = match readable.get(&folder.owner) {
                    Some(reads) => *reads,
                    None => {
                        let reads =
                            self.may_in_library(AccessAction::LibraryRead, caller, &folder.owner)?;
                        readable.insert(folder.owner.clone(), reads);
                        reads
                    }
                };
                if reads && folders.len() == limit {
                    return Ok(FoldersPage {
                        folders,
                        next: Some(at),
                    });
                }
                if reads {
                    folders.push(folder);
                }
                at = seq;
                scanned += 1;
            }
            if whole {
                return Ok(FoldersPage {
                    folders,
                    next: None,
                });
            }
            if scanned >= LIBRARY_SCAN_BUDGET {
                return Ok(FoldersPage {
                    folders,
                    next: Some(at),
                });
            }
        }
    }

    pub(in crate::application::service) async fn project_of_chat(
        &self,
        chat: &ConversationId,
    ) -> Result<Option<ProjectId>, ConversationError> {
        Ok(self
            .listed_channels(vec![chat.clone()])
            .await?
            .get(chat)
            .and_then(project_of))
    }

    pub(in crate::application::service) async fn empty_project(
        &self,
        caller: &ConversationCaller,
        channel: &ChannelId,
    ) -> Result<(), ConversationError> {
        match (self.artifact_store(), project_of(channel)) {
            (Some(store), Some(project)) => store
                .leave_project(
                    project,
                    caller.actor()?,
                    self.inner.clock.unix_milliseconds(),
                )
                .await
                .map_err(store_error),
            _ => Ok(()),
        }
    }
}
