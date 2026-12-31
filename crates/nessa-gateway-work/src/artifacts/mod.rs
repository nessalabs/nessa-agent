mod changes;
mod contents;
mod files;
mod kept_pages;
mod library;
mod refusals;
mod saved;
mod service;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::{ArtifactId, ArtifactName};
use nessa_artifacts::application::{Arranged, Artifact};
use nessa_artifacts::domain::Place;
use nessa_chat_artifacts::{
    ArtifactChatsPage, ArtifactReach, LibraryAsk, LibraryChange, LibraryPage,
};
use nessa_contract_work::methods::{
    ArtifactsCreateBlank, ArtifactsDelete, ArtifactsLinkSession, ArtifactsList,
    ArtifactsListSessions, ArtifactsMarkOpened, ArtifactsMove, ArtifactsRename,
    ArtifactsUnlinkSession,
};
use nessa_conversation::application::ConversationCaller;
use nessa_gateway_frame::{Caller, Refused, Routes};
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;

use crate::folders::LibraryDoor;

pub use contents::{
    ArtifactDoor, Closed, Commenting, ContentRule, Contents, ContentsArea,
    Failed as ContentsFailed, ServiceContents,
};
pub use files::{AskedRange, FilesArea, HeldBy, HeldFiles, NoRange};
pub use kept_pages::KeptPagesArea;
pub use saved::{AppSaves, SavedArea, SavedFile, ServiceAppSaves};
pub use service::ServiceArtifacts;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtifactRule {
    ArtifactNotFound,
    ChatNotFound,
    FolderNotFound,
    ProjectNotFound,
    NameMoved,
    OtherOwner,
    KindChanged,
    StorageFull,
    LinksFull,
    RequestReused,
    NoneKept,
    Malformed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failed {
    Refused(ArtifactRule),
    Lost,
}

#[async_trait]
pub trait Artifacts: Send + Sync {
    async fn library(
        &self,
        reader: ConversationCaller,
        ask: LibraryAsk,
    ) -> Result<LibraryPage, Failed>;

    async fn opened(
        &self,
        reader: ConversationCaller,
        reach: ArtifactReach,
        artifact: ArtifactId,
    ) -> Result<bool, Failed>;

    async fn chats(
        &self,
        reader: ConversationCaller,
        artifact: ArtifactId,
        after: Option<ConversationId>,
    ) -> Result<ArtifactChatsPage, Failed>;

    async fn create(
        &self,
        by: ConversationCaller,
        name: ArtifactName,
        place: Place,
    ) -> Result<Artifact, Failed>;

    async fn arrange(
        &self,
        by: ConversationCaller,
        change: LibraryChange,
    ) -> Result<Arranged, Failed>;

    async fn delete(&self, by: ConversationCaller, artifact: ArtifactId) -> Result<(), Failed>;

    async fn link(
        &self,
        by: ConversationCaller,
        artifact: ArtifactId,
        chat: ConversationId,
    ) -> Result<bool, Failed>;

    async fn unlink(
        &self,
        by: ConversationCaller,
        artifact: ArtifactId,
        chat: ConversationId,
    ) -> Result<bool, Failed>;
}

pub struct ArtifactsArea {
    pub door: Arc<dyn LibraryDoor>,
    pub artifacts: Option<Arc<dyn Artifacts>>,
}

impl ArtifactsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<ArtifactsList, _>(&area)
            .on::<ArtifactsMarkOpened, _>(&area)
            .on::<ArtifactsListSessions, _>(&area)
            .on::<ArtifactsCreateBlank, _>(&area)
            .on::<ArtifactsRename, _>(&area)
            .on::<ArtifactsMove, _>(&area)
            .on::<ArtifactsDelete, _>(&area)
            .on::<ArtifactsLinkSession, _>(&area)
            .on::<ArtifactsUnlinkSession, _>(&area)
    }

    async fn acting<E>(
        &self,
        caller: &Caller,
        request_id: &str,
    ) -> Result<(ConversationCaller, &dyn Artifacts), Refused<E>> {
        self.door.open(caller).await.map_err(Refused::Shared)?;
        let artifacts = self
            .artifacts
            .as_deref()
            .ok_or(Refused::Shared(SharedRefusal::NotSupported))?;
        let caller = ConversationCaller::signed_in(caller.session(), request_id.to_owned());
        Ok((caller, artifacts))
    }
}

fn malformed<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn artifact<E>(id: &str) -> Result<ArtifactId, Refused<E>> {
    ArtifactId::parse(id).map_err(|_| malformed())
}

fn chat<E>(id: &str) -> Result<ConversationId, Refused<E>> {
    ConversationId::new(id).map_err(|_| malformed())
}
