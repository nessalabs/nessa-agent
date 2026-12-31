use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_domain::common::value_objects::MediaType;
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, ArtifactName, ArtifactReplacement, ArtifactSource, PublishedFile},
};
use nessa_artifacts::{
    application::{
        Artifact, ArtifactOwner, ArtifactStore, ArtifactStoreError, ArtifactWrite, RecordsError,
        RequestScope, VersionAsk, VersionDraft, WriteRequest, WriteTarget, Written,
    },
    domain::{Refusal, WholeWriter},
};
use nessa_auth_ports::domain::{AppNamespace, OrganizationId, Owner, PrincipalId};
use nessa_builders::{
    application::{Added, Caller, Filed, Filing, Made, Place, Shelf, VersionHere},
    domain::{BuildersProblem, NewFile, PagesProblem},
    infrastructure::UnixMilliseconds,
};
use nessa_cloud_contract::PageReach;
use nessa_docs_core::admission::is_live_document;
use nessa_publish::application::{Pages, TakeIn};

use super::{not_done, person};
use nessa_chat_artifacts::{library_place, ArtifactAdmission, ChatArtifacts, NewArtifact};
use nessa_chat_ports::{ChatCaller, ChatPortError};

const MOST_FIRST_VERSIONS: usize = 16;

pub struct ArtifactShelf {
    conversations: Arc<ChatArtifacts>,
    pages: Arc<Pages>,
    now: UnixMilliseconds,
}

struct Writer {
    caller: ChatCaller,
    author: ActionContext,
    owner: ArtifactOwner,
    at_ms: u64,
}

fn storage<Problem>(_: Problem) -> BuildersProblem {
    BuildersProblem::StorageUnavailable
}

fn not_read(error: ChatPortError) -> BuildersProblem {
    match error {
        ChatPortError::ArtifactNotFound
        | ChatPortError::NotFound
        | ChatPortError::Deleted
        | ChatPortError::Unauthorized => BuildersProblem::ArtifactNotFound,
        _ => BuildersProblem::StorageUnavailable,
    }
}

fn not_saved(error: ChatPortError) -> BuildersProblem {
    match error {
        ChatPortError::VersionCap => BuildersProblem::VersionCap,
        ChatPortError::Quota => BuildersProblem::LibraryFull,
        ChatPortError::InvalidInput => BuildersProblem::TooLarge,
        ChatPortError::NotADocument => BuildersProblem::NotOneFile,
        ChatPortError::IdempotencyConflict => BuildersProblem::RequestReused,
        error => not_read(error),
    }
}

fn no_place(place: &Place) -> BuildersProblem {
    BuildersProblem::PlaceNotFound {
        project: place.project.is_some(),
    }
}

fn not_made(error: ChatPortError, place: &Place) -> BuildersProblem {
    match error {
        ChatPortError::LibraryOtherOwner if *place == Place::default() => {
            BuildersProblem::ArtifactNotFound
        }
        ChatPortError::ProjectNotFound
        | ChatPortError::LibraryFolderNotFound
        | ChatPortError::LibraryOtherOwner => no_place(place),
        ChatPortError::InvalidInput => BuildersProblem::NotOneFile,
        error => not_saved(error),
    }
}

fn not_kept(error: ArtifactStoreError) -> BuildersProblem {
    match error {
        ArtifactStoreError::Size => BuildersProblem::NotOneFile,
        ArtifactStoreError::NotFound => BuildersProblem::ArtifactNotFound,
        ArtifactStoreError::Records(RecordsError::Refused(refusal)) => match refusal {
            Refusal::NotFound => BuildersProblem::ArtifactNotFound,
            Refusal::RequestConflict => BuildersProblem::RequestReused,
            Refusal::VersionCap => BuildersProblem::VersionCap,
            Refusal::Quota | Refusal::OwnerFull | Refusal::LinksFull => {
                BuildersProblem::LibraryFull
            }
            Refusal::NotADocument
            | Refusal::ReplaceRequired
            | Refusal::Stale
            | Refusal::Moved
            | Refusal::ChatGone
            | Refusal::CommentGone
            | Refusal::FolderGone
            | Refusal::FolderLoop
            | Refusal::FoldersFull
            | Refusal::OtherOwner
            | Refusal::KindChanged => BuildersProblem::StorageUnavailable,
        },
        ArtifactStoreError::Records(_) | ArtifactStoreError::Bytes(_) => {
            BuildersProblem::StorageUnavailable
        }
    }
}

fn is_behind(error: &ArtifactStoreError) -> bool {
    matches!(
        error,
        ArtifactStoreError::Records(RecordsError::Refused(Refusal::Stale | Refusal::Moved))
    )
}

fn filed(written: &Written) -> Filed {
    Filed {
        artifact: written.id.to_string(),
        version: written.version,
    }
}

fn id_of(artifact: &str) -> Result<ArtifactId, BuildersProblem> {
    ArtifactId::read(artifact).ok_or(BuildersProblem::ArtifactNotFound)
}

fn asked_once(id: String) -> Result<WriteRequest, BuildersProblem> {
    let ask = id.clone();
    WriteRequest::new(id, ask.as_bytes()).ok_or(BuildersProblem::StorageUnavailable)
}

impl Writer {
    fn new(caller: &Caller, request: &str, at_ms: u64) -> Result<Self, BuildersProblem> {
        let organization_id = OrganizationId::new(&caller.organization_id).map_err(storage)?;
        let principal_id = PrincipalId::new(&caller.principal_id).map_err(storage)?;
        Ok(Self {
            author: ActionContext::new(&caller.principal_id, &caller.credential_id, request)
                .map_err(storage)?,
            owner: ArtifactOwner {
                owner: Owner::person(organization_id.clone(), principal_id.clone()),
                app: AppNamespace::DEFAULT,
            },
            at_ms,
            caller: ChatCaller {
                organization_id,
                principal_id,
                surface_id: caller.credential_id.clone(),
                action_id: request.to_owned(),
                person: None,
            },
        })
    }

    fn write(
        &self,
        target: WriteTarget,
        ask: VersionAsk,
        request: WriteRequest,
        media_type: &str,
    ) -> Result<ArtifactWrite, BuildersProblem> {
        Ok(ArtifactWrite {
            target,
            ask,
            request: Some(request),
            version: VersionDraft {
                media_type: MediaType::parse(media_type).map_err(storage)?,
                source: ArtifactSource::Person,
                author: self.author.clone(),
                contributors: Vec::new(),
                recorded_at_ms: self.at_ms,
            },
        })
    }
}

impl ArtifactShelf {
    pub fn new(
        conversations: Arc<ChatArtifacts>,
        pages: Arc<Pages>,
        now: UnixMilliseconds,
    ) -> Self {
        Self {
            conversations,
            pages,
            now,
        }
    }

    fn writer(&self, caller: &Caller, request: &str) -> Result<Writer, BuildersProblem> {
        Writer::new(caller, request, (self.now)())
    }

    fn store(&self) -> Result<&ArtifactStore, BuildersProblem> {
        self.conversations
            .artifact_store()
            .ok_or(BuildersProblem::StorageUnavailable)
    }

    async fn linked(&self, page: &str) -> Result<Option<String>, BuildersProblem> {
        self.pages.artifact_of(page).await.map_err(not_done)
    }

    async fn kept(&self, artifact: &str) -> Result<Option<Artifact>, BuildersProblem> {
        let Some(id) = ArtifactId::read(artifact) else {
            return Ok(None);
        };
        self.store()?.artifact(id).await.map_err(not_kept)
    }

    async fn made_by(
        &self,
        writer: &Writer,
        artifact: ArtifactId,
        request: &str,
    ) -> Result<Option<Filed>, BuildersProblem> {
        let versions = self.store()?.versions(artifact).await.map_err(not_kept)?;
        let principal = writer.author.principal_id();
        let made = versions.iter().find(|version| {
            version.author.request_id() == request && version.author.principal_id() == principal
        });
        if let Some(version) = made {
            return Ok(Some(Filed {
                artifact: artifact.to_string(),
                version: version.number,
            }));
        }
        let Some(artifact) = self.store()?.artifact(artifact).await.map_err(not_kept)? else {
            return Ok(None);
        };
        let once = asked_once(request.to_owned())?;
        let saved = self
            .conversations
            .saved_document(&writer.caller, &artifact, &once)
            .await
            .map_err(not_saved)?;
        Ok(saved.as_ref().map(filed))
    }

    async fn newest(&self, artifact: ArtifactId) -> Result<u32, BuildersProblem> {
        let artifact = self.store()?.artifact(artifact).await.map_err(not_kept)?;
        artifact
            .map(|artifact| artifact.newest.number)
            .ok_or(BuildersProblem::ArtifactNotFound)
    }

    async fn add_to_document(
        &self,
        writer: &Writer,
        request: &str,
        (artifact, admitted): (&Artifact, &ArtifactAdmission),
        over: u32,
        file: NewFile,
    ) -> Result<Added, BuildersProblem> {
        let once = asked_once(request.to_owned())?;
        let saved = self
            .conversations
            .replace_document(&writer.caller, artifact, admitted, &once, over, file.bytes)
            .await;
        match saved {
            Ok(version) => Ok(Added::Filed(Filed {
                artifact: artifact.id.to_string(),
                version,
            })),
            Err(ChatPortError::StaleVersion) => Ok(Added::Stale {
                newest: self.newest(artifact.id).await?,
            }),
            Err(error) => Err(not_saved(error)),
        }
    }

    async fn make_new(
        &self,
        writer: &Writer,
        request: WriteRequest,
        file: NewFile,
    ) -> Result<Written, BuildersProblem> {
        self.conversations
            .may_edit_artifacts_of(&writer.caller, &writer.owner)
            .map_err(not_read)?;
        let mut fresh = [0; 16];
        getrandom::fill(&mut fresh).map_err(storage)?;
        let target = WriteTarget::Unlinked {
            owner: writer.owner.clone(),
            name: ArtifactName::new(file.name).map_err(storage)?,
            fresh: ArtifactId::from_bytes(fresh),
            place: nessa_artifacts::domain::Place::Top,
        };
        let write = writer.write(target, VersionAsk::Publish, request, file.media_type)?;
        let written = self
            .store()?
            .write(file.bytes, write)
            .await
            .map_err(not_kept)?;
        self.conversations.artifacts_changed(written.id).await;
        Ok(written)
    }

    async fn first_version(
        &self,
        writer: &Writer,
        page: &str,
        before: Option<&str>,
        file: NewFile,
    ) -> Result<Written, BuildersProblem> {
        let mut after = before.unwrap_or("none").to_owned();
        for _ in 0..MOST_FIRST_VERSIONS {
            let once = asked_once(format!("page:{page} after {after}"))?;
            let written = self.make_new(writer, once, file.clone()).await?;
            after = written.id.to_string();
            if !self
                .pages
                .is_another_page(page, &after)
                .await
                .map_err(not_done)?
            {
                return Ok(written);
            }
        }
        Err(BuildersProblem::StorageUnavailable)
    }

    async fn link(
        &self,
        caller: &Caller,
        request: &str,
        page: &str,
        artifact: &str,
        instead_of: Option<String>,
        access: PageReach,
    ) -> Result<String, BuildersProblem> {
        let take = TakeIn {
            request: request.to_owned(),
            page: page.to_owned(),
            artifact: artifact.to_owned(),
            instead_of,
            access,
        };
        self.pages
            .take_in(&person(caller), &take)
            .await
            .map_err(not_done)
    }

    async fn whole(&self, artifact: &Artifact) -> Result<Vec<u8>, BuildersProblem> {
        let most = usize::try_from(PublishedFile::MAX_BYTES).map_err(storage)?;
        self.store()?
            .read(artifact.id, artifact.newest.number, 0, most)
            .await
            .map(|(_, bytes)| bytes)
            .map_err(not_kept)
    }
}

#[async_trait]
impl Shelf for ArtifactShelf {
    async fn artifact_of(&self, _: &Caller, page: &str) -> Result<Option<String>, BuildersProblem> {
        let Some(artifact) = self.linked(page).await? else {
            return Ok(None);
        };
        Ok(self.kept(&artifact).await?.map(|_| artifact))
    }

    async fn may_open_up(&self, caller: &Caller, page: &str) -> Result<(), BuildersProblem> {
        let Some(record) = self.pages.kept(page).await.map_err(not_done)? else {
            return Ok(());
        };
        let reader = self.writer(caller, "page.open_up")?;
        self.conversations
            .readable_artifact(&reader.caller, id_of(&record.artifact)?)
            .await
            .map(|_| ())
            .map_err(not_read)
    }

    async fn versions(
        &self,
        caller: &Caller,
        artifact: &str,
    ) -> Result<Vec<VersionHere>, BuildersProblem> {
        let reader = self.writer(caller, "page.versions")?;
        let artifact = self
            .conversations
            .readable_artifact(&reader.caller, id_of(artifact)?)
            .await
            .map_err(not_read)?;
        let versions = self
            .store()?
            .versions(artifact.id)
            .await
            .map_err(not_kept)?;
        Ok(versions
            .iter()
            .rev()
            .map(|version| VersionHere {
                number: version.number,
                digest: version.file.digest().to_string(),
            })
            .collect())
    }

    async fn filed(
        &self,
        caller: &Caller,
        request: &str,
        filing: Filing<'_>,
    ) -> Result<Option<Filed>, BuildersProblem> {
        match filing {
            Filing::New => {
                let writer = self.writer(caller, request)?;
                let answered = self
                    .store()?
                    .answered(
                        RequestScope::Maker(writer.author.principal_id().to_owned()),
                        writer.author,
                        asked_once(request.to_owned())?,
                    )
                    .await
                    .map_err(not_kept)?;
                Ok(answered.as_ref().map(filed))
            }
            Filing::Page(page) => match self.linked(page).await?.as_deref().map(id_of) {
                Some(Ok(artifact)) => {
                    let writer = self.writer(caller, request)?;
                    self.made_by(&writer, artifact, request).await
                }
                _ => Ok(None),
            },
        }
    }

    async fn make(
        &self,
        caller: &Caller,
        request: &str,
        place: &Place,
        file: NewFile,
    ) -> Result<Filed, BuildersProblem> {
        let writer = self.writer(caller, request)?;
        let new = NewArtifact {
            name: ArtifactName::new(file.name).map_err(storage)?,
            media_type: MediaType::parse(file.media_type).map_err(storage)?,
            bytes: file.bytes,
            place: library_place(place.folder.as_deref(), place.project.as_deref())
                .ok_or_else(|| no_place(place))?,
        };
        let once = asked_once(request.to_owned())?;
        self.conversations
            .make_artifact(writer.caller, once, new)
            .await
            .map(|written| filed(&written))
            .map_err(|error| not_made(error, place))
    }

    async fn make_for(
        &self,
        caller: &Caller,
        request: &str,
        page: &str,
        access: PageReach,
        file: NewFile,
    ) -> Result<Made, BuildersProblem> {
        let record = self.pages.kept(page).await.map_err(not_done)?;
        let there = match &record {
            Some(record) => self.kept(&record.artifact).await?,
            None => None,
        };
        if let Some(there) = there {
            let writer = self.writer(caller, request)?;
            let mine = self.made_by(&writer, there.id, request).await?;
            return Ok(mine.map_or_else(
                || Made::AlreadyThere {
                    artifact: there.id.to_string(),
                },
                Made::Filed,
            ));
        }
        let writer = self.writer(caller, request)?;
        if let Some(record) = &record {
            let owner = ArtifactOwner {
                owner: Owner::person(
                    writer.caller.organization_id.clone(),
                    PrincipalId::new(&record.owner).map_err(storage)?,
                ),
                app: AppNamespace::DEFAULT,
            };
            self.conversations
                .may_edit_artifacts_of(&writer.caller, &owner)
                .map_err(not_read)?;
        }
        let before = record.map(|record| record.artifact);
        let written = self
            .first_version(&writer, page, before.as_deref(), file)
            .await?;
        let made = written.id.to_string();
        let linked = match self
            .link(caller, request, page, &made, before, access)
            .await
        {
            Ok(linked) => linked,
            Err(problem) => {
                let definite = matches!(
                    problem,
                    BuildersProblem::PageNotFound
                        | BuildersProblem::RequestReused
                        | BuildersProblem::Pages(
                            PagesProblem::NotFound
                                | PagesProblem::Forbidden
                                | PagesProblem::PageStopped
                                | PagesProblem::Refused
                        )
                );
                if written.added && definite {
                    let unclaimed_here = match self.linked(page).await {
                        Ok(Some(current)) => current != made,
                        Ok(None) => true,
                        Err(_) => false,
                    };
                    let unclaimed_elsewhere =
                        matches!(self.pages.is_another_page(page, &made).await, Ok(false));
                    if unclaimed_here && unclaimed_elsewhere {
                        if let Ok(store) = self.store() {
                            let _ = store.delete(written.id, writer.author, writer.at_ms).await;
                        }
                    }
                }
                return Err(problem);
            }
        };
        if linked != made {
            if written.added {
                self.store()?
                    .delete(written.id, writer.author, writer.at_ms)
                    .await
                    .map_err(not_kept)?;
            }
            return Ok(Made::AlreadyThere { artifact: linked });
        }
        let mine = self.made_by(&writer, written.id, request).await?;
        Ok(mine.map_or(Made::AlreadyThere { artifact: linked }, Made::Filed))
    }

    async fn seen(
        &self,
        caller: &Caller,
        request: &str,
        page: &str,
        artifact: &str,
        access: PageReach,
    ) -> Result<(), BuildersProblem> {
        let writer = self.writer(caller, request)?;
        self.conversations
            .editable_artifact(&writer.caller, id_of(artifact)?)
            .await
            .map(drop)
            .map_err(not_read)?;
        let linked = self
            .link(caller, request, page, artifact, None, access)
            .await?;
        if linked == artifact {
            Ok(())
        } else {
            Err(BuildersProblem::ArtifactNotFound)
        }
    }

    async fn add(
        &self,
        caller: &Caller,
        request: &str,
        artifact: &str,
        over: u32,
        file: NewFile,
    ) -> Result<Added, BuildersProblem> {
        let writer = self.writer(caller, request)?;
        let (artifact, admitted) = self
            .conversations
            .editable_artifact(&writer.caller, id_of(artifact)?)
            .await
            .map_err(not_read)?;
        if let Some(filed) = self.made_by(&writer, artifact.id, request).await? {
            return Ok(Added::Filed(filed));
        }
        if artifact.newest.number != over {
            return Ok(Added::Stale {
                newest: artifact.newest.number,
            });
        }
        if is_live_document(artifact.newest.file.media_type().as_str()) {
            return self
                .add_to_document(&writer, request, (&artifact, &admitted), over, file)
                .await;
        }
        let replaced = ArtifactReplacement::between(&self.whole(&artifact).await?, &file.bytes);
        let write = writer.write(
            WriteTarget::Artifact {
                id: artifact.id,
                chat: None,
            },
            VersionAsk::Whole {
                base: over,
                by: WholeWriter::Person,
                replaced: Some(replaced),
            },
            asked_once(request.to_owned())?,
            file.media_type,
        )?;
        let written = self.store()?.write(file.bytes, write).await;
        drop(admitted);
        match written {
            Ok(written) => {
                self.conversations.artifacts_changed(written.id).await;
                Ok(Added::Filed(filed(&written)))
            }
            Err(error) if is_behind(&error) => Ok(Added::Stale {
                newest: self.newest(artifact.id).await?,
            }),
            Err(error) => Err(not_kept(error)),
        }
    }
}
